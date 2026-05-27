use crate::state::{AppState, RunningRuleSet, TrafficLogStore};
use chrono::Utc;
use modbus_core::{
    functions::read_holding_registers as read_holding_register_values, registers::RegisterStore,
    types::DataArea,
};
use project_format::{
    package::{read_project, write_project},
    schema::ProjectFile,
};
use serde::Serialize;
use simulation_engine::events::{TrafficEvent, TrafficStatus};
use simulation_engine::model::{
    BitValue, InitialValues, RegisterValue, SlaveConfig, TransportConfig,
};
use simulation_engine::rule_engine::{
    FaultDecision, FaultRuleDecision, RuleContext, RuleRequestContext, apply_rule,
    decide_fault_with_rule, matches_request,
};
use simulation_engine::rules::{
    AreaRange, RequestMatcher, RuleKind, RuleTrigger, SimulationRule, validate_rule,
};
use simulation_engine::runtime::SimulationRuntime;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::State;
use transport_serial::server::{
    RtuBehaviorHooks, RtuRequestContext, RtuRequestDecision, RtuSerialSettings,
    SerialTrafficCallback, SerialTrafficStatus, open_rtu_port,
    run_rtu_slave_with_port_traffic_and_behavior,
};
use transport_tcp::server::{
    TcpBehaviorHooks, TcpRequestContext, TcpRequestDecision, TcpTrafficCallback, TcpTrafficStatus,
    run_tcp_slave_with_listener_traffic_and_behavior,
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SlaveSummary {
    pub id: String,
    pub name: String,
    pub unit_id: u8,
    pub transport: String,
    pub endpoint: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortSummary {
    pub port_name: String,
    pub port_type: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SlaveControlResult {
    pub id: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegisterValueSummary {
    pub address: u16,
    pub value: u16,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DataValueSummary {
    pub address: u16,
    pub value: u16,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrafficEventSummary {
    pub id: String,
    pub at: String,
    pub slave_id: String,
    pub slave_name: String,
    pub unit_id: u8,
    pub function_code: String,
    pub request_hex: String,
    pub response_hex: String,
    pub status: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrafficLogInfo {
    pub enabled: bool,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectIoResult {
    pub path: String,
    pub name: String,
    pub slave_count: usize,
}

pub type SimulationRuleInput = SimulationRule;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimulationRuleSummary {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub kind: String,
    pub trigger: String,
    pub target: Option<String>,
    pub source: Option<String>,
    pub rule: SimulationRule,
}

fn add_tcp_slave_to_runtime(
    runtime: &mut SimulationRuntime,
    name: String,
    unit_id: u8,
    port: u16,
) -> String {
    runtime
        .add_slave(SlaveConfig::tcp(name, unit_id, port))
        .to_string()
}

#[allow(clippy::too_many_arguments)]
fn add_rtu_slave_to_runtime(
    runtime: &mut SimulationRuntime,
    name: String,
    unit_id: u8,
    port_name: String,
    baud_rate: u32,
    parity: String,
    data_bits: u8,
    stop_bits: u8,
) -> String {
    runtime
        .add_slave(SlaveConfig::rtu(
            name, unit_id, port_name, baud_rate, parity, data_bits, stop_bits,
        ))
        .to_string()
}

fn summarize_slaves(runtime: &SimulationRuntime, running_ids: &HashSet<Uuid>) -> Vec<SlaveSummary> {
    runtime
        .slaves()
        .iter()
        .map(|slave| {
            let (transport, endpoint) = match &slave.config.transport {
                TransportConfig::Tcp { bind, port } => ("tcp".into(), format!("{bind}:{port}")),
                TransportConfig::Rtu {
                    port_name,
                    baud_rate,
                    ..
                } => ("rtu".into(), format!("{port_name} @ {baud_rate}")),
            };

            SlaveSummary {
                id: slave.config.id.to_string(),
                name: slave.config.name.clone(),
                unit_id: slave.config.unit_id,
                transport,
                endpoint,
                status: if running_ids.contains(&slave.config.id) {
                    "Running".into()
                } else {
                    "Stopped".into()
                },
            }
        })
        .collect()
}

fn parse_slave_id(id: &str) -> Result<Uuid, String> {
    Uuid::parse_str(id).map_err(|_| format!("invalid slave id {id}"))
}

fn running_ids(state: &AppState) -> Result<HashSet<Uuid>, String> {
    let running = state
        .running_slaves
        .lock()
        .map_err(|_| "running slave lock poisoned".to_string())?;
    Ok(running.keys().copied().collect())
}

fn summarize_rule(rule: &SimulationRule) -> SimulationRuleSummary {
    let (kind, source, target) = match &rule.kind {
        RuleKind::Value { target } => ("value", None, Some(format_area_range(target))),
        RuleKind::Mapping { source, target } => (
            "mapping",
            Some(format_area_range(source)),
            Some(format_area_range(target)),
        ),
        RuleKind::Fault => ("fault", None, None),
    };

    SimulationRuleSummary {
        id: rule.id.to_string(),
        name: rule.name.clone(),
        enabled: rule.enabled,
        kind: kind.into(),
        trigger: format_rule_trigger(&rule.trigger),
        target,
        source,
        rule: rule.clone(),
    }
}

fn format_area_range(range: &AreaRange) -> String {
    format!(
        "{}[{}..{}]",
        data_area_label(range.area),
        range.start,
        range.start.saturating_add(range.quantity.saturating_sub(1))
    )
}

fn data_area_label(area: DataArea) -> &'static str {
    match area {
        DataArea::Coils => "CO",
        DataArea::DiscreteInputs => "DI",
        DataArea::InputRegisters => "IR",
        DataArea::HoldingRegisters => "HR",
    }
}

fn format_rule_trigger(trigger: &RuleTrigger) -> String {
    match trigger {
        RuleTrigger::OnSlaveStart => "onSlaveStart".into(),
        RuleTrigger::IntervalMs { interval_ms } => format!("intervalMs:{interval_ms}"),
        RuleTrigger::OnRead => "onRead".into(),
        RuleTrigger::OnWrite => "onWrite".into(),
        RuleTrigger::OnRequest => "onRequest".into(),
    }
}

fn upsert_rule_in_runtime(
    runtime: &mut SimulationRuntime,
    id: Uuid,
    rule: SimulationRule,
) -> Result<SimulationRuleSummary, String> {
    runtime
        .upsert_rule(id, rule)
        .map(|rule| summarize_rule(&rule))
}

fn import_rules_into_runtime(
    runtime: &mut SimulationRuntime,
    id: Uuid,
    rules: Vec<SimulationRule>,
) -> Result<Vec<SimulationRuleSummary>, String> {
    validate_imported_rules(&rules)?;
    if runtime.get_slave(id).is_none() {
        return Err(format!("slave {id} not found"));
    }

    let mut summaries = Vec::with_capacity(rules.len());
    for rule in rules {
        summaries.push(upsert_rule_in_runtime(runtime, id, rule)?);
    }

    Ok(summaries)
}

fn validate_imported_rules(rules: &[SimulationRule]) -> Result<(), String> {
    let mut ids = HashSet::with_capacity(rules.len());
    let mut errors = Vec::new();
    for rule in rules {
        if !ids.insert(rule.id) {
            errors.push(format!(
                "duplicate rule id {} in imported rules ({})",
                rule.id, rule.name
            ));
        }
        if let Err(error) = validate_rule(rule) {
            errors.push(format!(
                "invalid imported rule {} ({}): {error}",
                rule.name, rule.id
            ));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn enabled_rules_for_slave(
    runtime: &SimulationRuntime,
    slave_id: Uuid,
) -> Result<Vec<SimulationRule>, String> {
    let slave = runtime
        .get_slave(slave_id)
        .ok_or_else(|| format!("slave {slave_id} not found"))?;
    Ok(slave
        .config
        .rules
        .iter()
        .filter(|rule| rule.enabled)
        .cloned()
        .collect())
}

fn running_rule_set(rules: Vec<SimulationRule>) -> RunningRuleSet {
    Arc::new(RwLock::new(rules))
}

fn read_running_rule_set(rules: &RunningRuleSet) -> Vec<SimulationRule> {
    rules
        .read()
        .map(|rules| rules.clone())
        .unwrap_or_else(|_| Vec::new())
}

fn sync_running_slave_rules(
    running_slaves: &Mutex<HashMap<Uuid, crate::state::RunningSlave>>,
    slave_id: Uuid,
    rules: Vec<SimulationRule>,
) -> Result<(), String> {
    let running = running_slaves
        .lock()
        .map_err(|_| "running slave lock poisoned".to_string())?;
    if let Some(slave) = running.get(&slave_id) {
        slave.update_rules(rules)?;
    }
    Ok(())
}

fn snapshot_rules_from_runtime(
    runtime: &SimulationRuntime,
    id: Uuid,
) -> Result<(String, Vec<SimulationRule>), String> {
    let slave = runtime
        .get_slave(id)
        .ok_or_else(|| format!("slave {id} not found"))?;
    Ok((slave.config.name.clone(), slave.config.rules.clone()))
}

fn export_rules_to_path(
    slave_name: String,
    rules: Vec<SimulationRule>,
    path: impl AsRef<Path>,
) -> Result<ProjectIoResult, String> {
    let path = path.as_ref().to_path_buf();
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let rule_count = rules.len();
    let json = serde_json::to_string_pretty(&rules).map_err(|error| error.to_string())?;
    fs::write(&path, json).map_err(|error| error.to_string())?;

    Ok(ProjectIoResult {
        path: path.display().to_string(),
        name: slave_name,
        slave_count: rule_count,
    })
}

fn import_rules_from_path(path: impl AsRef<Path>) -> Result<Vec<SimulationRule>, String> {
    let json = fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&json).map_err(|error| error.to_string())
}

#[cfg(test)]
fn apply_interval_rules_for_slave(runtime: &SimulationRuntime, id: Uuid) -> Result<(), String> {
    let slave = runtime
        .get_slave(id)
        .ok_or_else(|| format!("slave {id} not found"))?;
    let rules = slave.config.rules.clone();
    let store = Arc::clone(&slave.store);
    apply_interval_rules_to_store(id, &rules, store)
}

#[cfg(test)]
fn apply_interval_rules_to_store(
    slave_id: Uuid,
    rules: &[SimulationRule],
    store: Arc<std::sync::Mutex<RegisterStore>>,
) -> Result<(), String> {
    let mut store = store
        .lock()
        .map_err(|_| "register store lock poisoned".to_string())?;
    for rule in rules
        .iter()
        .filter(|rule| rule.enabled && matches!(rule.trigger, RuleTrigger::IntervalMs { .. }))
    {
        if let Err(error) = apply_rule(&mut store, rule, scheduler_rule_context()) {
            eprintln!(
                "interval rule {} ({}) failed for slave {slave_id}: {error}",
                rule.name, rule.id
            );
        }
    }

    Ok(())
}

fn apply_slave_start_rules_to_store(
    slave_id: Uuid,
    rules: &[SimulationRule],
    store: Arc<std::sync::Mutex<RegisterStore>>,
) -> Result<(), String> {
    let mut store = store
        .lock()
        .map_err(|_| "register store lock poisoned".to_string())?;
    for rule in rules.iter().filter(|rule| {
        rule.enabled
            && rule.trigger == RuleTrigger::OnSlaveStart
            && !matches!(rule.kind, RuleKind::Fault)
    }) {
        if let Err(error) = apply_rule(&mut store, rule, scheduler_rule_context()) {
            eprintln!(
                "slave start rule {} ({}) failed for slave {slave_id}: {error}",
                rule.name, rule.id
            );
        }
    }

    Ok(())
}

fn apply_request_data_rules(
    rules: &[SimulationRule],
    request: &RuleRequestContext,
    store: &mut RegisterStore,
) {
    apply_data_rules_for_request(rules, RuleTrigger::OnRequest, request, store);
}

fn apply_read_data_rules(
    rules: &[SimulationRule],
    request: &RuleRequestContext,
    store: &mut RegisterStore,
) {
    if !matches!(request.function_code, 0x01..=0x04 | 0x17) {
        return;
    }

    apply_data_rules_for_request(rules, RuleTrigger::OnRead, request, store);
}

fn apply_write_data_rules(
    rules: &[SimulationRule],
    request: &RuleRequestContext,
    response_pdu: &[u8],
    store: &mut RegisterStore,
) {
    if !matches!(
        request.function_code,
        0x05 | 0x06 | 0x0F | 0x10 | 0x16 | 0x17
    ) || response_pdu
        .first()
        .is_some_and(|function| function & 0x80 != 0)
    {
        return;
    }

    let write_request = write_mapping_request_context(request);
    apply_data_rules_for_request(rules, RuleTrigger::OnWrite, &write_request, store);
}

fn apply_data_rules_for_request(
    rules: &[SimulationRule],
    trigger: RuleTrigger,
    request: &RuleRequestContext,
    store: &mut RegisterStore,
) {
    for rule in rules.iter().filter(|rule| {
        rule.enabled
            && rule.trigger == trigger
            && !matches!(rule.kind, RuleKind::Fault)
            && data_rule_matches_request(rule, &trigger, request)
    }) {
        if let Err(error) = apply_rule(store, rule, request_rule_context(request)) {
            eprintln!(
                "request data rule {} ({}) failed for unit {} function 0x{:02X}: {error}",
                rule.name, rule.id, request.unit_id, request.function_code
            );
        }
    }
}

fn data_rule_matches_request(
    rule: &SimulationRule,
    trigger: &RuleTrigger,
    request: &RuleRequestContext,
) -> bool {
    if has_explicit_matcher(&rule.matcher) {
        return matches_request(rule, request);
    }

    match &rule.kind {
        RuleKind::Value { target } => data_range_matches_trigger(target, trigger, request),
        RuleKind::Mapping { source, target } => {
            let relevant_range = match trigger {
                RuleTrigger::OnRead => target,
                RuleTrigger::OnWrite => source,
                RuleTrigger::OnRequest => return true,
                _ => return false,
            };
            request_range_overlaps(relevant_range, request)
        }
        RuleKind::Fault => false,
    }
}

fn data_range_matches_trigger(
    range: &AreaRange,
    trigger: &RuleTrigger,
    request: &RuleRequestContext,
) -> bool {
    match trigger {
        RuleTrigger::OnRead | RuleTrigger::OnWrite => request_range_overlaps(range, request),
        RuleTrigger::OnRequest => true,
        _ => false,
    }
}

fn has_explicit_matcher(matcher: &RequestMatcher) -> bool {
    matcher.unit_id.is_some()
        || matcher.function_code.is_some()
        || matcher.area.is_some()
        || matcher.start.is_some()
        || matcher.quantity.is_some()
}

fn request_range_overlaps(range: &AreaRange, request: &RuleRequestContext) -> bool {
    if request.area != Some(range.area) {
        return false;
    }
    let Some(request_start) = request.start else {
        return false;
    };
    let request_quantity = request.quantity.unwrap_or(1);
    ranges_overlap(range.start, range.quantity, request_start, request_quantity)
}

fn ranges_overlap(
    left_start: u16,
    left_quantity: u16,
    right_start: u16,
    right_quantity: u16,
) -> bool {
    let left_end = u32::from(left_start) + u32::from(left_quantity.max(1));
    let right_end = u32::from(right_start) + u32::from(right_quantity.max(1));
    u32::from(left_start) < right_end && u32::from(right_start) < left_end
}

fn request_rule_context(request: &RuleRequestContext) -> RuleContext {
    RuleContext {
        time_ms: current_time_ms(),
        write_value: write_value_from_request(request),
        random_seed: None,
    }
}

fn write_mapping_request_context(request: &RuleRequestContext) -> RuleRequestContext {
    if request.function_code != 0x17 || request.pdu.len() < 9 {
        return request.clone();
    }

    let mut write_request = request.clone();
    write_request.area = Some(DataArea::HoldingRegisters);
    write_request.start = Some(u16::from_be_bytes([request.pdu[5], request.pdu[6]]));
    write_request.quantity = Some(u16::from_be_bytes([request.pdu[7], request.pdu[8]]));
    write_request
}

fn write_value_from_request(request: &RuleRequestContext) -> Option<i64> {
    match request.function_code {
        0x05 if request.pdu.len() >= 5 => Some(i64::from(
            u16::from_be_bytes([request.pdu[3], request.pdu[4]]) != 0,
        )),
        0x06 if request.pdu.len() >= 5 => Some(i64::from(u16::from_be_bytes([
            request.pdu[3],
            request.pdu[4],
        ]))),
        _ => None,
    }
}

fn tcp_behavior_hooks(rules: RunningRuleSet) -> TcpBehaviorHooks {
    let request_rules = Arc::clone(&rules);
    let response_rules = rules;
    TcpBehaviorHooks {
        request: Some(Arc::new(move |request, store| {
            let Some(rule_request) = tcp_rule_request_context(request) else {
                return TcpRequestDecision::Continue;
            };
            let request_rules = read_running_rule_set(&request_rules);
            apply_request_data_rules(&request_rules, &rule_request, store);
            apply_read_data_rules(&request_rules, &rule_request, store);
            tcp_request_decision(decide_fault_with_rule(&request_rules, &rule_request))
        })),
        response: Some(Arc::new(move |request, store, response_pdu| {
            if let Some(rule_request) = tcp_rule_request_context(request) {
                let response_rules = read_running_rule_set(&response_rules);
                apply_write_data_rules(&response_rules, &rule_request, response_pdu, store);
            }
        })),
    }
}

fn rtu_behavior_hooks(rules: RunningRuleSet) -> RtuBehaviorHooks {
    let request_rules = Arc::clone(&rules);
    let response_rules = rules;
    RtuBehaviorHooks {
        request: Some(Arc::new(move |request, store| {
            let Some(rule_request) = rtu_rule_request_context(request) else {
                return RtuRequestDecision::Continue;
            };
            let request_rules = read_running_rule_set(&request_rules);
            apply_request_data_rules(&request_rules, &rule_request, store);
            apply_read_data_rules(&request_rules, &rule_request, store);
            rtu_request_decision(decide_fault_with_rule(&request_rules, &rule_request))
        })),
        response: Some(Arc::new(move |request, store, response_pdu| {
            if let Some(rule_request) = rtu_rule_request_context(request) {
                let response_rules = read_running_rule_set(&response_rules);
                apply_write_data_rules(&response_rules, &rule_request, response_pdu, store);
            }
        })),
    }
}

fn tcp_rule_request_context(request: &TcpRequestContext) -> Option<RuleRequestContext> {
    RuleRequestContext::from_pdu(request.unit_id, &request.pdu).ok()
}

fn rtu_rule_request_context(request: &RtuRequestContext) -> Option<RuleRequestContext> {
    RuleRequestContext::from_pdu(request.unit_id, &request.pdu).ok()
}

fn tcp_request_decision(decision: Option<FaultRuleDecision>) -> TcpRequestDecision {
    let Some(decision) = decision else {
        return TcpRequestDecision::Continue;
    };
    match decision.decision {
        FaultDecision::Delay { delay_ms } => TcpRequestDecision::Delay { delay_ms },
        FaultDecision::NoResponse => TcpRequestDecision::NoResponse {
            message: format!("no response by rule {}", decision.rule_name),
        },
        FaultDecision::ForceException { code } => TcpRequestDecision::ForceException { code },
        FaultDecision::Disconnect => TcpRequestDecision::Disconnect {
            message: format!("tcp disconnect by rule {}", decision.rule_name),
        },
        FaultDecision::CorruptCrc => TcpRequestDecision::Continue,
    }
}

fn rtu_request_decision(decision: Option<FaultRuleDecision>) -> RtuRequestDecision {
    let Some(decision) = decision else {
        return RtuRequestDecision::Continue;
    };
    match decision.decision {
        FaultDecision::Delay { delay_ms } => RtuRequestDecision::Delay { delay_ms },
        FaultDecision::NoResponse | FaultDecision::Disconnect => RtuRequestDecision::NoResponse {
            message: format!("no response by rule {}", decision.rule_name),
        },
        FaultDecision::ForceException { code } => RtuRequestDecision::ForceException { code },
        FaultDecision::CorruptCrc => RtuRequestDecision::CorruptCrc {
            message: format!("corrupt CRC by rule {}", decision.rule_name),
        },
    }
}

fn scheduler_rule_context() -> RuleContext {
    let time_ms = current_time_ms();
    RuleContext {
        time_ms,
        write_value: None,
        random_seed: None,
    }
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

fn smallest_interval(rules: &[SimulationRule]) -> Option<Duration> {
    rules
        .iter()
        .filter(|rule| rule.enabled)
        .filter_map(|rule| match rule.trigger {
            RuleTrigger::IntervalMs { interval_ms } => Some(interval_ms),
            _ => None,
        })
        .min()
        .map(Duration::from_millis)
}

fn spawn_interval_scheduler(
    runtime: Arc<std::sync::Mutex<SimulationRuntime>>,
    slave_id: Uuid,
    stop: Arc<AtomicBool>,
) -> Result<thread::JoinHandle<()>, String> {
    thread::Builder::new()
        .name(format!("rule-scheduler-{slave_id}"))
        .spawn(move || run_interval_scheduler(runtime, slave_id, stop))
        .map_err(|error| error.to_string())
}

fn insert_running_slave_or_stop(
    running_slaves: &Mutex<HashMap<Uuid, crate::state::RunningSlave>>,
    slave_id: Uuid,
    running_slave: crate::state::RunningSlave,
) -> Result<bool, String> {
    let mut running = match running_slaves.lock() {
        Ok(running) => running,
        Err(_) => {
            running_slave.stop();
            return Err("running slave lock poisoned".to_string());
        }
    };

    if running.contains_key(&slave_id) {
        drop(running);
        running_slave.stop();
        return Ok(false);
    }

    running.insert(slave_id, running_slave);
    Ok(true)
}

fn run_interval_scheduler(
    runtime: Arc<std::sync::Mutex<SimulationRuntime>>,
    slave_id: Uuid,
    stop: Arc<AtomicBool>,
) {
    const IDLE_SLEEP: Duration = Duration::from_millis(250);
    const MIN_SLEEP: Duration = Duration::from_millis(50);
    let mut last_run: HashMap<Uuid, Instant> = HashMap::new();

    while !stop.load(Ordering::Relaxed) {
        let snapshot = {
            let runtime = match runtime.lock() {
                Ok(runtime) => runtime,
                Err(_) => {
                    eprintln!("rule scheduler for slave {slave_id} stopped: runtime lock poisoned");
                    return;
                }
            };
            let Some(slave) = runtime.get_slave(slave_id) else {
                return;
            };
            (slave.config.rules.clone(), Arc::clone(&slave.store))
        };
        let (rules, store) = snapshot;
        let now = Instant::now();
        let mut due_rules = Vec::new();

        for rule in rules.iter().filter(|rule| rule.enabled) {
            let RuleTrigger::IntervalMs { interval_ms } = rule.trigger else {
                continue;
            };
            let interval = Duration::from_millis(interval_ms).max(MIN_SLEEP);
            let is_due = last_run
                .get(&rule.id)
                .is_none_or(|last| now.duration_since(*last) >= interval);
            if is_due {
                last_run.insert(rule.id, now);
                due_rules.push(rule.clone());
            }
        }

        if !due_rules.is_empty() {
            let mut store = match store.lock() {
                Ok(store) => store,
                Err(_) => {
                    eprintln!(
                        "rule scheduler for slave {slave_id} skipped tick: register store lock poisoned"
                    );
                    sleep_with_stop(&stop, MIN_SLEEP);
                    continue;
                }
            };
            for rule in due_rules {
                if let Err(error) = apply_rule(&mut store, &rule, scheduler_rule_context()) {
                    eprintln!(
                        "interval rule {} ({}) failed for slave {slave_id}: {error}",
                        rule.name, rule.id
                    );
                }
            }
        }

        let sleep_for = smallest_interval(&rules)
            .map(|duration| duration.max(MIN_SLEEP))
            .unwrap_or(IDLE_SLEEP);
        sleep_with_stop(&stop, sleep_for);
    }
}

fn sleep_with_stop(stop: &AtomicBool, duration: Duration) {
    const STOP_POLL: Duration = Duration::from_millis(50);
    let deadline = Instant::now() + duration;
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        thread::sleep((deadline - now).min(STOP_POLL));
    }
}

fn parse_rule_id(rule_id: &str) -> Result<Uuid, String> {
    Uuid::parse_str(rule_id).map_err(|_| format!("invalid rule id {rule_id}"))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn function_label(function_code: u8) -> String {
    let name = match function_code {
        0x01 => "Read Coils",
        0x02 => "Read Discrete Inputs",
        0x03 => "Read Holding Registers",
        0x04 => "Read Input Registers",
        0x05 => "Write Single Coil",
        0x06 => "Write Single Register",
        0x08 => "Diagnostics",
        0x0B => "Get Comm Event Counter",
        0x0F => "Write Multiple Coils",
        0x10 => "Write Multiple Registers",
        0x11 => "Report Server ID",
        0x16 => "Mask Write Register",
        0x17 => "Read/Write Multiple Registers",
        _ => "Unknown",
    };
    format!("0x{function_code:02X} {name}")
}

fn traffic_status_label(status: &TrafficStatus) -> String {
    match status {
        TrafficStatus::Ok => "OK".into(),
        TrafficStatus::Exception { code } => format!("Exception {code}"),
        TrafficStatus::TransportError { message } if message.is_empty() => "Transport".into(),
        TrafficStatus::TransportError { message } => format!("Transport: {message}"),
    }
}

fn serial_traffic_status(status: SerialTrafficStatus) -> TrafficStatus {
    match status {
        SerialTrafficStatus::Ok => TrafficStatus::Ok,
        SerialTrafficStatus::Exception { code } => TrafficStatus::Exception { code },
        SerialTrafficStatus::Transport { message } => TrafficStatus::TransportError { message },
    }
}

fn tcp_traffic_status(status: TcpTrafficStatus) -> TrafficStatus {
    match status {
        TcpTrafficStatus::Ok => TrafficStatus::Ok,
        TcpTrafficStatus::Exception { code } => TrafficStatus::Exception { code },
        TcpTrafficStatus::Transport { message } => TrafficStatus::TransportError { message },
    }
}

fn record_traffic_event(
    traffic_events: &Arc<std::sync::Mutex<Vec<TrafficEvent>>>,
    traffic_log: &Arc<TrafficLogStore>,
    traffic_event: TrafficEvent,
) {
    if let Err(error) = traffic_log.append(&traffic_event) {
        eprintln!("failed to append traffic log: {error}");
    }

    if let Ok(mut events) = traffic_events.lock() {
        events.push(traffic_event);
        let overflow = events.len().saturating_sub(1_000);
        if overflow > 0 {
            events.drain(0..overflow);
        }
    }
}

fn normalize_project_path(path: impl Into<PathBuf>) -> PathBuf {
    let mut path = path.into();
    if path.extension().is_none() {
        path.set_extension("mbsim");
    }
    path
}

fn project_from_runtime(runtime: &SimulationRuntime, name: String) -> ProjectFile {
    let mut project = ProjectFile::new(name);
    project.slaves.extend(runtime.slaves().iter().map(|slave| {
        let mut config = slave.config.clone();
        if let Ok(store) = slave.store.lock() {
            config.initial_values = initial_values_from_store(&store);
        }
        config
    }));
    project
}

fn initial_values_from_store(store: &RegisterStore) -> InitialValues {
    InitialValues {
        coils: store
            .non_default_bits(DataArea::Coils)
            .into_iter()
            .map(|(address, value)| BitValue { address, value })
            .collect(),
        discrete_inputs: store
            .non_default_bits(DataArea::DiscreteInputs)
            .into_iter()
            .map(|(address, value)| BitValue { address, value })
            .collect(),
        input_registers: store
            .non_default_registers(DataArea::InputRegisters)
            .into_iter()
            .map(|(address, value)| RegisterValue { address, value })
            .collect(),
        holding_registers: store
            .non_default_registers(DataArea::HoldingRegisters)
            .into_iter()
            .map(|(address, value)| RegisterValue { address, value })
            .collect(),
    }
}

fn parse_data_area(area: &str) -> Result<DataArea, String> {
    match area {
        "coils" => Ok(DataArea::Coils),
        "discreteInputs" => Ok(DataArea::DiscreteInputs),
        "inputRegisters" => Ok(DataArea::InputRegisters),
        "holdingRegisters" => Ok(DataArea::HoldingRegisters),
        _ => Err(format!("unsupported data area {area}")),
    }
}

fn read_area_values(
    store: &RegisterStore,
    area: DataArea,
    start: u16,
    quantity: u16,
) -> Vec<DataValueSummary> {
    (0..quantity)
        .map(|offset| {
            let address = start + offset;
            let value = match area {
                DataArea::Coils | DataArea::DiscreteInputs => {
                    u16::from(store.read_bit(area, address).unwrap_or(false))
                }
                DataArea::InputRegisters | DataArea::HoldingRegisters => {
                    store.read_register(area, address).unwrap_or(0)
                }
            };
            DataValueSummary { address, value }
        })
        .collect()
}

fn save_runtime_project(
    runtime: &SimulationRuntime,
    path: impl Into<PathBuf>,
    name: String,
) -> Result<ProjectIoResult, String> {
    let path = normalize_project_path(path);
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let project = project_from_runtime(runtime, name);
    let file = File::create(&path).map_err(|error| error.to_string())?;
    write_project(file, &project).map_err(|error| error.to_string())?;

    Ok(ProjectIoResult {
        path: path.display().to_string(),
        name: project.name,
        slave_count: project.slaves.len(),
    })
}

fn load_runtime_project(
    runtime: &mut SimulationRuntime,
    path: impl AsRef<Path>,
) -> Result<ProjectIoResult, String> {
    let path = path.as_ref();
    let file = File::open(path).map_err(|error| error.to_string())?;
    let project = read_project(file).map_err(|error| error.to_string())?;
    let result = ProjectIoResult {
        path: path.display().to_string(),
        name: project.name,
        slave_count: project.slaves.len(),
    };
    runtime.replace_slaves(project.slaves);
    Ok(result)
}

#[tauri::command]
pub fn create_tcp_slave(
    state: State<'_, AppState>,
    name: String,
    unit_id: u8,
    port: u16,
) -> Result<String, String> {
    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    Ok(add_tcp_slave_to_runtime(&mut runtime, name, unit_id, port))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn create_rtu_slave(
    state: State<'_, AppState>,
    name: String,
    unit_id: u8,
    port_name: String,
    baud_rate: u32,
    parity: String,
    data_bits: u8,
    stop_bits: u8,
) -> Result<String, String> {
    if port_name.trim().is_empty() {
        return Err("serial port name is required".into());
    }

    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    Ok(add_rtu_slave_to_runtime(
        &mut runtime,
        name,
        unit_id,
        port_name,
        baud_rate,
        parity,
        data_bits,
        stop_bits,
    ))
}

#[tauri::command]
pub fn get_slave_count(state: State<'_, AppState>) -> Result<usize, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    Ok(runtime.slave_count())
}

#[tauri::command]
pub fn list_slaves(state: State<'_, AppState>) -> Result<Vec<SlaveSummary>, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    let running_ids = running_ids(&state)?;
    Ok(summarize_slaves(&runtime, &running_ids))
}

#[tauri::command]
pub fn get_traffic_log_info(state: State<'_, AppState>) -> Result<TrafficLogInfo, String> {
    Ok(TrafficLogInfo {
        enabled: true,
        path: state.traffic_log.current_path().display().to_string(),
    })
}

#[tauri::command]
pub fn save_project(
    state: State<'_, AppState>,
    path: String,
    name: String,
) -> Result<ProjectIoResult, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    save_runtime_project(&runtime, path, name)
}

#[tauri::command]
pub fn list_rules(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<SimulationRuleSummary>, String> {
    let slave_id = parse_slave_id(&id)?;
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    let slave = runtime
        .get_slave(slave_id)
        .ok_or_else(|| format!("slave {id} not found"))?;
    Ok(slave.config.rules.iter().map(summarize_rule).collect())
}

#[tauri::command]
pub fn upsert_rule(
    state: State<'_, AppState>,
    id: String,
    rule: SimulationRuleInput,
) -> Result<SimulationRuleSummary, String> {
    let slave_id = parse_slave_id(&id)?;
    let (summary, enabled_rules) = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        let summary = upsert_rule_in_runtime(&mut runtime, slave_id, rule)?;
        let enabled_rules = enabled_rules_for_slave(&runtime, slave_id)?;
        (summary, enabled_rules)
    };
    sync_running_slave_rules(&state.running_slaves, slave_id, enabled_rules)?;
    Ok(summary)
}

#[tauri::command]
pub fn delete_rule(state: State<'_, AppState>, id: String, rule_id: String) -> Result<(), String> {
    let slave_id = parse_slave_id(&id)?;
    let rule_id = parse_rule_id(&rule_id)?;
    let enabled_rules = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        runtime.delete_rule(slave_id, rule_id)?;
        enabled_rules_for_slave(&runtime, slave_id)?
    };
    sync_running_slave_rules(&state.running_slaves, slave_id, enabled_rules)
}

#[tauri::command]
pub fn set_rule_enabled(
    state: State<'_, AppState>,
    id: String,
    rule_id: String,
    enabled: bool,
) -> Result<SimulationRuleSummary, String> {
    let slave_id = parse_slave_id(&id)?;
    let rule_id = parse_rule_id(&rule_id)?;
    let (summary, enabled_rules) = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        let summary = runtime
            .set_rule_enabled(slave_id, rule_id, enabled)
            .map(|rule| summarize_rule(&rule))?;
        let enabled_rules = enabled_rules_for_slave(&runtime, slave_id)?;
        (summary, enabled_rules)
    };
    sync_running_slave_rules(&state.running_slaves, slave_id, enabled_rules)?;
    Ok(summary)
}

#[tauri::command]
pub fn export_rules(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<ProjectIoResult, String> {
    let slave_id = parse_slave_id(&id)?;
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    let (slave_name, rules) = snapshot_rules_from_runtime(&runtime, slave_id)?;
    drop(runtime);
    export_rules_to_path(slave_name, rules, path)
}

#[tauri::command]
pub fn import_rules(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<Vec<SimulationRuleSummary>, String> {
    let slave_id = parse_slave_id(&id)?;
    let rules = import_rules_from_path(path)?;
    let (summaries, enabled_rules) = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        let summaries = import_rules_into_runtime(&mut runtime, slave_id, rules)?;
        let enabled_rules = enabled_rules_for_slave(&runtime, slave_id)?;
        (summaries, enabled_rules)
    };
    sync_running_slave_rules(&state.running_slaves, slave_id, enabled_rules)?;
    Ok(summaries)
}

#[tauri::command]
pub fn open_project(state: State<'_, AppState>, path: String) -> Result<ProjectIoResult, String> {
    let running = {
        let mut running = state
            .running_slaves
            .lock()
            .map_err(|_| "running slave lock poisoned".to_string())?;
        running
            .drain()
            .map(|(_, running)| running)
            .collect::<Vec<_>>()
    };
    for running in running {
        running.stop();
    }

    let result = {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        load_runtime_project(&mut runtime, path)
    }?;

    if let Ok(mut traffic) = state.traffic_events.lock() {
        traffic.clear();
    }

    Ok(result)
}

#[tauri::command]
pub fn start_slave(state: State<'_, AppState>, id: String) -> Result<SlaveControlResult, String> {
    start_slave_inner(state.inner(), id)
}

fn start_slave_inner(state: &AppState, id: String) -> Result<SlaveControlResult, String> {
    let slave_id = parse_slave_id(&id)?;
    let slave = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        runtime
            .slaves()
            .iter()
            .find(|slave| slave.config.id == slave_id)
            .cloned()
            .ok_or_else(|| format!("slave {id} not found"))?
    };

    {
        let running = state
            .running_slaves
            .lock()
            .map_err(|_| "running slave lock poisoned".to_string())?;
        if running.contains_key(&slave_id) {
            return Ok(SlaveControlResult {
                id,
                status: "Running".into(),
                message: format!("{} is already running.", slave.config.name),
            });
        }
    }

    let stop = Arc::new(AtomicBool::new(false));
    let unit_id = slave.config.unit_id;
    let enabled_rules = slave
        .config
        .rules
        .iter()
        .filter(|rule| rule.enabled)
        .cloned()
        .collect::<Vec<_>>();
    let live_rules = running_rule_set(enabled_rules.clone());

    type SpawnTransport =
        Box<dyn FnOnce(Arc<AtomicBool>) -> Result<thread::JoinHandle<()>, String>>;
    let (spawn_transport, message): (SpawnTransport, String) = match &slave.config.transport {
        TransportConfig::Rtu {
            port_name,
            baud_rate,
            parity,
            data_bits,
            stop_bits,
        } => {
            let settings =
                RtuSerialSettings::new(port_name, *baud_rate, parity, *data_bits, *stop_bits)
                    .map_err(|error| error.to_string())?;
            let port = open_rtu_port(&settings).map_err(|error| {
                format!(
                    "failed to open {} at {} baud: {error}",
                    settings.port_name, settings.baud_rate
                )
            })?;
            let traffic_events = Arc::clone(&state.traffic_events);
            let traffic_log = Arc::clone(&state.traffic_log);
            let store = Arc::clone(&slave.store);
            let behavior_hooks = rtu_behavior_hooks(Arc::clone(&live_rules));
            let display_name = slave.config.name.clone();
            let slave_name = slave.config.name.clone();
            let traffic_callback: SerialTrafficCallback = Arc::new(move |event| {
                let traffic_event = TrafficEvent {
                    id: Uuid::new_v4(),
                    at: Utc::now(),
                    slave_id,
                    unit_id: event.unit_id,
                    function_code: event.function_code,
                    request_hex: bytes_to_hex(&event.request),
                    response_hex: bytes_to_hex(&event.response),
                    elapsed_ms: event.elapsed_ms,
                    status: serial_traffic_status(event.status),
                };
                record_traffic_event(&traffic_events, &traffic_log, traffic_event);
            });
            let thread_name = format!("rtu-slave-{slave_id}");
            let spawn_transport: SpawnTransport = Box::new(move |stop_for_thread| {
                thread::Builder::new()
                    .name(thread_name)
                    .spawn(move || {
                        if let Err(error) = run_rtu_slave_with_port_traffic_and_behavior(
                            port,
                            unit_id,
                            store,
                            stop_for_thread,
                            Some(traffic_callback),
                            behavior_hooks,
                        ) {
                            eprintln!("RTU slave {slave_name} stopped with error: {error}");
                        }
                    })
                    .map_err(|error| error.to_string())
            });
            (
                spawn_transport,
                format!("{display_name} running on {}.", settings.port_name),
            )
        }
        TransportConfig::Tcp { bind, port } => {
            let endpoint = format!("{bind}:{port}");
            let listener = std::net::TcpListener::bind(&endpoint)
                .map_err(|error| format!("failed to bind {endpoint}: {error}"))?;
            let store = Arc::clone(&slave.store);
            let display_name = slave.config.name.clone();
            let behavior_hooks = tcp_behavior_hooks(Arc::clone(&live_rules));
            let traffic_events = Arc::clone(&state.traffic_events);
            let traffic_log = Arc::clone(&state.traffic_log);
            let slave_name = slave.config.name.clone();
            let traffic_callback: TcpTrafficCallback = Arc::new(move |event| {
                let traffic_event = TrafficEvent {
                    id: Uuid::new_v4(),
                    at: Utc::now(),
                    slave_id,
                    unit_id: event.unit_id,
                    function_code: event.function_code,
                    request_hex: bytes_to_hex(&event.request),
                    response_hex: bytes_to_hex(&event.response),
                    elapsed_ms: event.elapsed_ms,
                    status: tcp_traffic_status(event.status),
                };
                record_traffic_event(&traffic_events, &traffic_log, traffic_event);
            });
            let thread_name = format!("tcp-slave-{slave_id}");
            let spawn_transport: SpawnTransport = Box::new(move |stop_for_thread| {
                thread::Builder::new()
                    .name(thread_name)
                    .spawn(move || {
                        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                        else {
                            eprintln!("TCP slave {slave_name} failed to create tokio runtime");
                            return;
                        };
                        if let Err(error) =
                            runtime.block_on(run_tcp_slave_with_listener_traffic_and_behavior(
                                listener,
                                unit_id,
                                store,
                                stop_for_thread,
                                Some(traffic_callback),
                                behavior_hooks,
                            ))
                        {
                            eprintln!("TCP slave {slave_name} stopped with error: {error}");
                        }
                    })
                    .map_err(|error| error.to_string())
            });
            (
                spawn_transport,
                format!("{display_name} running on {endpoint}."),
            )
        }
    };

    apply_slave_start_rules_to_store(slave_id, &enabled_rules, Arc::clone(&slave.store))?;

    let stop_for_scheduler = Arc::clone(&stop);
    let handle = spawn_transport(Arc::clone(&stop))?;
    let mut running_slave = crate::state::RunningSlave::with_rules(stop, handle, live_rules);
    let scheduler =
        match spawn_interval_scheduler(Arc::clone(&state.runtime), slave_id, stop_for_scheduler) {
            Ok(scheduler) => scheduler,
            Err(error) => {
                running_slave.stop();
                return Err(error);
            }
        };
    running_slave.add_handle(scheduler);
    if !insert_running_slave_or_stop(&state.running_slaves, slave_id, running_slave)? {
        return Ok(SlaveControlResult {
            id,
            status: "Running".into(),
            message: format!("{} is already running.", slave.config.name),
        });
    }

    Ok(SlaveControlResult {
        id,
        status: "Running".into(),
        message,
    })
}

#[tauri::command]
pub fn stop_slave(state: State<'_, AppState>, id: String) -> Result<SlaveControlResult, String> {
    let slave_id = parse_slave_id(&id)?;
    let running = {
        let mut running = state
            .running_slaves
            .lock()
            .map_err(|_| "running slave lock poisoned".to_string())?;
        running.remove(&slave_id)
    };

    if let Some(running) = running {
        running.stop();
    }

    Ok(SlaveControlResult {
        id,
        status: "Stopped".into(),
        message: "Slave stopped.".into(),
    })
}

#[tauri::command]
pub fn read_holding_registers(
    state: State<'_, AppState>,
    id: String,
    start: u16,
    quantity: u16,
) -> Result<Vec<RegisterValueSummary>, String> {
    let slave_id = parse_slave_id(&id)?;
    let store = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        runtime
            .slaves()
            .iter()
            .find(|slave| slave.config.id == slave_id)
            .map(|slave| Arc::clone(&slave.store))
            .ok_or_else(|| format!("slave {id} not found"))?
    };
    let store = store
        .lock()
        .map_err(|_| "register store lock poisoned".to_string())?;
    read_holding_register_values(&store, start, quantity)
        .map_err(|error| error.to_string())
        .map(|values| {
            values
                .into_iter()
                .enumerate()
                .map(|(offset, value)| RegisterValueSummary {
                    address: start + offset as u16,
                    value,
                })
                .collect()
        })
}

#[tauri::command]
pub fn read_data_area(
    state: State<'_, AppState>,
    id: String,
    area: String,
    start: u16,
    quantity: u16,
) -> Result<Vec<DataValueSummary>, String> {
    if quantity == 0 || quantity > 200 {
        return Err("quantity must be between 1 and 200".into());
    }
    let area = parse_data_area(&area)?;
    let slave_id = parse_slave_id(&id)?;
    let store = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        runtime
            .slaves()
            .iter()
            .find(|slave| slave.config.id == slave_id)
            .map(|slave| Arc::clone(&slave.store))
            .ok_or_else(|| format!("slave {id} not found"))?
    };
    let store = store
        .lock()
        .map_err(|_| "register store lock poisoned".to_string())?;
    Ok(read_area_values(&store, area, start, quantity))
}

#[tauri::command]
pub fn write_data_value(
    state: State<'_, AppState>,
    id: String,
    area: String,
    address: u16,
    value: u16,
) -> Result<DataValueSummary, String> {
    let area = parse_data_area(&area)?;
    let slave_id = parse_slave_id(&id)?;
    let store = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        runtime
            .slaves()
            .iter()
            .find(|slave| slave.config.id == slave_id)
            .map(|slave| Arc::clone(&slave.store))
            .ok_or_else(|| format!("slave {id} not found"))?
    };
    let mut store = store
        .lock()
        .map_err(|_| "register store lock poisoned".to_string())?;
    let ok = match area {
        DataArea::Coils | DataArea::DiscreteInputs => store.set_bit(area, address, value != 0),
        DataArea::InputRegisters | DataArea::HoldingRegisters => {
            store.set_register(area, address, value)
        }
    };
    if !ok {
        return Err("data area write failed".into());
    }

    Ok(DataValueSummary { address, value })
}

#[tauri::command]
pub fn list_traffic_events(
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<Vec<TrafficEventSummary>, String> {
    let filter_id = id.as_deref().map(parse_slave_id).transpose()?;
    let slave_names: HashMap<Uuid, String> = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "runtime lock poisoned".to_string())?;
        runtime
            .slaves()
            .iter()
            .map(|slave| (slave.config.id, slave.config.name.clone()))
            .collect()
    };
    let events = state
        .traffic_events
        .lock()
        .map_err(|_| "traffic event lock poisoned".to_string())?;

    Ok(events
        .iter()
        .rev()
        .filter(|event| filter_id.is_none_or(|id| id == event.slave_id))
        .take(200)
        .map(|event| TrafficEventSummary {
            id: event.id.to_string(),
            at: event.at.format("%H:%M:%S").to_string(),
            slave_id: event.slave_id.to_string(),
            slave_name: slave_names
                .get(&event.slave_id)
                .cloned()
                .unwrap_or_else(|| "RTU Slave".into()),
            unit_id: event.unit_id,
            function_code: function_label(event.function_code),
            request_hex: event.request_hex.clone(),
            response_hex: event.response_hex.clone(),
            status: traffic_status_label(&event.status),
            elapsed_ms: event.elapsed_ms,
        })
        .collect())
}

#[tauri::command]
pub fn list_serial_ports() -> Result<Vec<SerialPortSummary>, String> {
    serialport::available_ports()
        .map(|ports| {
            ports
                .into_iter()
                .map(|port| SerialPortSummary {
                    port_name: port.port_name,
                    port_type: format!("{:?}", port.port_type),
                })
                .collect()
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn test_rtu_port(port_name: String, baud_rate: u32) -> Result<String, String> {
    if port_name.trim().is_empty() {
        return Err("serial port name is required".into());
    }

    serialport::new(port_name.trim(), baud_rate)
        .timeout(Duration::from_millis(250))
        .open()
        .map(|_| format!("Opened {} at {} baud", port_name.trim(), baud_rate))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        RegisterValueSummary, add_rtu_slave_to_runtime, add_tcp_slave_to_runtime,
        apply_interval_rules_for_slave, apply_read_data_rules, apply_slave_start_rules_to_store,
        apply_write_data_rules, export_rules_to_path, import_rules_from_path,
        import_rules_into_runtime, initial_values_from_store, insert_running_slave_or_stop,
        load_runtime_project, read_area_values, read_holding_register_values, running_rule_set,
        save_runtime_project, snapshot_rules_from_runtime, start_slave_inner, summarize_rule,
        summarize_slaves, tcp_behavior_hooks, upsert_rule_in_runtime,
    };
    use crate::state::AppState;
    use modbus_core::registers::RegisterStore;
    use modbus_core::types::DataArea;
    use simulation_engine::rule_engine::RuleRequestContext;
    use simulation_engine::rules::{
        AreaRange, RequestMatcher, RuleAction, RuleKind, RuleTrigger, SimulationRule,
    };
    use simulation_engine::runtime::SimulationRuntime;
    use std::{
        collections::{HashMap, HashSet},
        fs,
        path::PathBuf,
        sync::{
            Arc, Mutex, RwLock,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::Duration,
    };
    use uuid::Uuid;

    #[test]
    fn add_tcp_slave_to_runtime_returns_id_and_increments_count() {
        let mut runtime = SimulationRuntime::new();

        let id = add_tcp_slave_to_runtime(&mut runtime, "PLC simulator".into(), 1, 1502);

        assert!(!id.is_empty());
        assert_eq!(runtime.slave_count(), 1);
    }

    #[test]
    fn add_rtu_slave_to_runtime_returns_id_and_summary() {
        let mut runtime = SimulationRuntime::new();

        let id = add_rtu_slave_to_runtime(
            &mut runtime,
            "Meter simulator".into(),
            2,
            "COM4".into(),
            19200,
            "None".into(),
            8,
            1,
        );
        let summaries = summarize_slaves(&runtime, &HashSet::new());

        assert!(!id.is_empty());
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].transport, "rtu");
        assert_eq!(summaries[0].endpoint, "COM4 @ 19200");
        assert_eq!(summaries[0].status, "Stopped");
    }

    #[test]
    fn summarize_slaves_marks_running_ids() {
        let mut runtime = SimulationRuntime::new();
        let id = add_tcp_slave_to_runtime(&mut runtime, "PLC simulator".into(), 1, 1502);
        let running_ids = HashSet::from([Uuid::parse_str(&id).unwrap()]);

        let summaries = summarize_slaves(&runtime, &running_ids);

        assert_eq!(summaries[0].status, "Running");
    }

    #[test]
    fn reads_register_values_from_shared_slave_store() {
        let mut runtime = SimulationRuntime::new();
        let id = add_rtu_slave_to_runtime(
            &mut runtime,
            "RTU Slave".into(),
            1,
            "COM5".into(),
            115200,
            "None".into(),
            8,
            1,
        );
        let slave = runtime.slaves().first().unwrap();
        slave
            .store
            .lock()
            .unwrap()
            .write_register(DataArea::HoldingRegisters, 0, 3);

        let store = slave.store.lock().unwrap();
        let values = read_holding_register_values(&store, 0, 2).unwrap();

        assert_eq!(Uuid::parse_str(&id).unwrap(), slave.config.id);
        assert_eq!(
            values
                .into_iter()
                .enumerate()
                .map(|(offset, value)| RegisterValueSummary {
                    address: offset as u16,
                    value,
                })
                .collect::<Vec<_>>(),
            vec![
                RegisterValueSummary {
                    address: 0,
                    value: 3
                },
                RegisterValueSummary {
                    address: 1,
                    value: 0
                },
            ],
        );
    }

    fn temp_project_path(stem: &str) -> PathBuf {
        std::env::temp_dir().join(format!("modbus-{stem}-{}.mbsim", Uuid::new_v4()))
    }

    fn temp_rules_path(stem: &str) -> PathBuf {
        std::env::temp_dir().join(format!("modbus-{stem}-{}.json", Uuid::new_v4()))
    }

    #[test]
    fn saves_and_loads_runtime_project_package() {
        let path = temp_project_path("project-roundtrip");
        let mut runtime = SimulationRuntime::new();
        add_rtu_slave_to_runtime(
            &mut runtime,
            "Pump RTU".into(),
            1,
            "COM5".into(),
            115200,
            "None".into(),
            8,
            1,
        );

        let saved = save_runtime_project(&runtime, &path, "Pump bench".into()).unwrap();
        let mut loaded_runtime = SimulationRuntime::new();
        let loaded = load_runtime_project(&mut loaded_runtime, &path).unwrap();

        assert_eq!(saved.name, "Pump bench");
        assert_eq!(saved.slave_count, 1);
        assert_eq!(loaded.name, "Pump bench");
        assert_eq!(loaded_runtime.slave_count(), 1);
        assert_eq!(loaded_runtime.slaves()[0].config.name, "Pump RTU");

        let _ = fs::remove_file(path);
    }

    #[test]
    fn saves_and_loads_runtime_project_rules() {
        let path = temp_project_path("project-rules-roundtrip");
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let rule = sample_increment_rule();
        upsert_rule_in_runtime(&mut runtime, id, rule.clone()).unwrap();

        save_runtime_project(&runtime, &path, "Rules bench".into()).unwrap();
        let mut loaded_runtime = SimulationRuntime::new();
        load_runtime_project(&mut loaded_runtime, &path).unwrap();

        assert_eq!(loaded_runtime.slaves()[0].config.rules, vec![rule]);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn snapshots_all_data_areas_from_store() {
        let mut runtime = SimulationRuntime::new();
        add_rtu_slave_to_runtime(
            &mut runtime,
            "Pump RTU".into(),
            1,
            "COM5".into(),
            115200,
            "None".into(),
            8,
            1,
        );
        let mut store = runtime.slaves()[0].store.lock().unwrap();
        store.set_bit(DataArea::Coils, 1, true);
        store.set_bit(DataArea::DiscreteInputs, 2, true);
        store.set_register(DataArea::InputRegisters, 3, 30);
        store.set_register(DataArea::HoldingRegisters, 4, 40);

        let initial_values = initial_values_from_store(&store);

        assert_eq!(initial_values.coils[0].address, 1);
        assert_eq!(initial_values.discrete_inputs[0].address, 2);
        assert_eq!(initial_values.input_registers[0].value, 30);
        assert_eq!(initial_values.holding_registers[0].value, 40);
    }

    #[test]
    fn reads_area_values_from_store() {
        let mut runtime = SimulationRuntime::new();
        add_rtu_slave_to_runtime(
            &mut runtime,
            "Pump RTU".into(),
            1,
            "COM5".into(),
            115200,
            "None".into(),
            8,
            1,
        );
        let mut store = runtime.slaves()[0].store.lock().unwrap();
        store.set_bit(DataArea::Coils, 0, true);
        store.set_register(DataArea::InputRegisters, 1, 22);

        assert_eq!(
            read_area_values(&store, DataArea::Coils, 0, 2),
            vec![
                super::DataValueSummary {
                    address: 0,
                    value: 1
                },
                super::DataValueSummary {
                    address: 1,
                    value: 0
                }
            ]
        );
        assert_eq!(
            read_area_values(&store, DataArea::InputRegisters, 1, 1),
            vec![super::DataValueSummary {
                address: 1,
                value: 22
            }]
        );
    }

    #[test]
    fn adds_rule_to_selected_slave() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let rule = sample_increment_rule();

        upsert_rule_in_runtime(&mut runtime, id, rule.clone()).unwrap();

        assert_eq!(runtime.slaves()[0].config.rules, vec![rule]);
    }

    #[test]
    fn summarize_rule_includes_full_rule_data_for_lossless_editing() {
        let rule = SimulationRule {
            name: "Formula mirror".into(),
            matcher: RequestMatcher {
                unit_id: Some(7),
                function_code: Some(4),
                area: Some(DataArea::InputRegisters),
                start: Some(20),
                quantity: Some(2),
            },
            action: RuleAction::Formula {
                expression: "source * 2 + timeMs".into(),
            },
            ..sample_increment_rule()
        };

        let summary = summarize_rule(&rule);

        assert_eq!(summary.rule, rule);
        assert_eq!(summary.kind, "value");
        assert_eq!(summary.trigger, "intervalMs:100");
    }

    #[test]
    fn interval_rule_updates_store_when_tick_runs() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        upsert_rule_in_runtime(&mut runtime, id, sample_increment_rule()).unwrap();

        apply_interval_rules_for_slave(&runtime, id).unwrap();

        let value = runtime.slaves()[0]
            .store
            .lock()
            .unwrap()
            .read_register(DataArea::HoldingRegisters, 0);
        assert_eq!(value, Some(1));
    }

    #[test]
    fn slave_start_value_rule_runs_when_starting_transport() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let mut rule = sample_increment_rule();
        rule.trigger = RuleTrigger::OnSlaveStart;
        upsert_rule_in_runtime(&mut runtime, id, rule).unwrap();
        let store = Arc::clone(&runtime.slaves()[0].store);

        apply_slave_start_rules_to_store(id, &runtime.slaves()[0].config.rules, store).unwrap();

        assert_eq!(
            runtime.slaves()[0]
                .store
                .lock()
                .unwrap()
                .read_register(DataArea::HoldingRegisters, 0),
            Some(1)
        );
    }

    #[test]
    fn tcp_start_probe_fails_before_slave_start_rules_mutate_store() {
        let state = AppState::default();
        let (_port_guard, occupied_port) = occupied_tcp_port();
        let id = {
            let mut runtime = state.runtime.lock().unwrap();
            let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp(
                "TCP",
                1,
                occupied_port,
            ));
            let mut rule = sample_increment_rule();
            rule.trigger = RuleTrigger::OnSlaveStart;
            upsert_rule_in_runtime(&mut runtime, id, rule).unwrap();
            id
        };
        let app_state = &state;
        let err = start_slave_inner(app_state, id.to_string()).unwrap_err();
        let value = {
            let runtime = app_state.runtime.lock().unwrap();
            runtime.slaves()[0]
                .store
                .lock()
                .unwrap()
                .read_register(DataArea::HoldingRegisters, 0)
        };

        assert!(err.contains("failed to bind"));
        assert_eq!(value, Some(0));
    }

    #[test]
    fn read_value_rule_runs_before_transport_read_response() {
        let mut store = modbus_core::registers::RegisterStore::new_full_range();
        let mut rule = SimulationRule {
            name: "set before read".into(),
            trigger: RuleTrigger::OnRead,
            action: RuleAction::Fixed { value: 77 },
            matcher: RequestMatcher {
                function_code: Some(0x03),
                area: Some(DataArea::HoldingRegisters),
                start: Some(0),
                quantity: Some(1),
                ..RequestMatcher::default()
            },
            ..sample_increment_rule()
        };
        rule.kind = RuleKind::Value {
            target: AreaRange::new(DataArea::HoldingRegisters, 0, 1),
        };
        let request = RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]).unwrap();

        apply_read_data_rules(&[rule], &request, &mut store);

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 0), Some(77));
    }

    #[test]
    fn tcp_behavior_hooks_read_updated_running_rules() {
        let running_rules = running_rule_set(Vec::new());
        let hooks = tcp_behavior_hooks(Arc::clone(&running_rules));
        let request = super::TcpRequestContext {
            unit_id: 1,
            function_code: 0x03,
            pdu: vec![0x03, 0x00, 0x00, 0x00, 0x01],
            area: Some(DataArea::HoldingRegisters),
            start: Some(0),
            quantity: Some(1),
        };
        let mut store = RegisterStore::new_full_range();
        let hook = hooks.request.as_ref().unwrap();

        hook(&request, &mut store);
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 0), Some(0));

        let mut rule = SimulationRule {
            name: "set before read".into(),
            trigger: RuleTrigger::OnRead,
            action: RuleAction::Fixed { value: 77 },
            matcher: RequestMatcher {
                function_code: Some(0x03),
                area: Some(DataArea::HoldingRegisters),
                start: Some(0),
                quantity: Some(1),
                ..RequestMatcher::default()
            },
            ..sample_increment_rule()
        };
        rule.kind = RuleKind::Value {
            target: AreaRange::new(DataArea::HoldingRegisters, 0, 1),
        };
        *running_rules.write().unwrap() = vec![rule];

        hook(&request, &mut store);

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 0), Some(77));
    }

    #[test]
    fn read_mapping_rule_runs_before_transport_read_response() {
        let mut store = modbus_core::registers::RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 123);
        let mut rule = SimulationRule::mapping(
            "mirror before read",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Copy,
        );
        rule.trigger = RuleTrigger::OnRead;
        let request = RuleRequestContext::from_pdu(1, &[0x04, 0x00, 0x14, 0x00, 0x01]).unwrap();

        apply_read_data_rules(&[rule], &request, &mut store);

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(123));
    }

    #[test]
    fn read_write_multiple_registers_read_range_runs_read_rules() {
        let mut store = modbus_core::registers::RegisterStore::new_full_range();
        let mut rule = SimulationRule {
            name: "prepare read half".into(),
            trigger: RuleTrigger::OnRead,
            action: RuleAction::Fixed { value: 90 },
            matcher: RequestMatcher {
                function_code: Some(0x17),
                area: Some(DataArea::HoldingRegisters),
                start: Some(0),
                quantity: Some(1),
                ..RequestMatcher::default()
            },
            ..sample_increment_rule()
        };
        rule.kind = RuleKind::Value {
            target: AreaRange::new(DataArea::HoldingRegisters, 0, 1),
        };
        let request = RuleRequestContext::from_pdu(
            1,
            &[
                0x17, 0x00, 0x00, 0x00, 0x01, 0x00, 0x0A, 0x00, 0x01, 0x02, 0x00, 0x4D,
            ],
        )
        .unwrap();

        apply_read_data_rules(&[rule], &request, &mut store);

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 0), Some(90));
    }

    #[test]
    fn write_value_rule_runs_after_successful_transport_write() {
        let mut store = modbus_core::registers::RegisterStore::new_full_range();
        let mut rule = SimulationRule {
            name: "set after write".into(),
            trigger: RuleTrigger::OnWrite,
            action: RuleAction::Fixed { value: 88 },
            matcher: RequestMatcher {
                function_code: Some(0x06),
                area: Some(DataArea::HoldingRegisters),
                start: Some(0),
                quantity: Some(1),
                ..RequestMatcher::default()
            },
            ..sample_increment_rule()
        };
        rule.kind = RuleKind::Value {
            target: AreaRange::new(DataArea::HoldingRegisters, 0, 1),
        };
        let request = RuleRequestContext::from_pdu(1, &[0x06, 0x00, 0x00, 0x00, 0x01]).unwrap();

        apply_write_data_rules(
            &[rule],
            &request,
            &[0x06, 0x00, 0x00, 0x00, 0x01],
            &mut store,
        );

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 0), Some(88));
    }

    #[test]
    fn write_mapping_rule_runs_after_successful_transport_write() {
        let mut store = modbus_core::registers::RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 321);
        let mut rule = SimulationRule::mapping(
            "mirror after write",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Copy,
        );
        rule.trigger = RuleTrigger::OnWrite;
        let request = RuleRequestContext::from_pdu(1, &[0x06, 0x00, 0x0A, 0x01, 0x41]).unwrap();

        apply_write_data_rules(
            &[rule],
            &request,
            &[0x06, 0x00, 0x0A, 0x01, 0x41],
            &mut store,
        );

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(321));
    }

    #[test]
    fn read_write_multiple_registers_uses_write_range_for_mapping_rules() {
        let mut store = modbus_core::registers::RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 77);
        let mut rule = SimulationRule::mapping(
            "mirror after read write",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Copy,
        );
        rule.trigger = RuleTrigger::OnWrite;
        let request = RuleRequestContext::from_pdu(
            1,
            &[
                0x17, 0x00, 0x00, 0x00, 0x01, 0x00, 0x0A, 0x00, 0x01, 0x02, 0x00, 0x4D,
            ],
        )
        .unwrap();

        apply_write_data_rules(&[rule], &request, &[0x17, 0x02, 0x00, 0x00], &mut store);

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(77));
    }

    #[test]
    fn traffic_status_label_includes_transport_error_message() {
        assert_eq!(
            super::traffic_status_label(
                &simulation_engine::events::TrafficStatus::TransportError {
                    message: "no response by rule Drop read".into(),
                }
            ),
            "Transport: no response by rule Drop read"
        );
    }

    #[test]
    fn exported_rules_json_imports_into_another_slave() {
        let export_path = temp_rules_path("rules-roundtrip");
        let mut runtime = SimulationRuntime::new();
        let source_id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp(
            "Source", 1, 1502,
        ));
        let target_id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp(
            "Target", 1, 1503,
        ));
        let rule = sample_increment_rule();
        upsert_rule_in_runtime(&mut runtime, source_id, rule.clone()).unwrap();
        let (source_name, source_rules) = snapshot_rules_from_runtime(&runtime, source_id).unwrap();
        export_rules_to_path(source_name, source_rules, &export_path).unwrap();
        let imported_rules = import_rules_from_path(&export_path).unwrap();

        let summaries = import_rules_into_runtime(&mut runtime, target_id, imported_rules).unwrap();

        assert_eq!(summaries.len(), 1);
        assert_eq!(runtime.slaves()[1].config.rules, vec![rule]);
        let _ = fs::remove_file(export_path);
    }

    #[test]
    fn invalid_rules_json_reports_validation_errors() {
        let path = temp_rules_path("invalid-rules");
        let invalid = SimulationRule {
            name: "Bad import rule".into(),
            action: RuleAction::Increment { step: -2 },
            ..sample_increment_rule()
        };
        fs::write(&path, serde_json::to_string_pretty(&vec![invalid]).unwrap()).unwrap();
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let rules = import_rules_from_path(&path).unwrap();

        let err = import_rules_into_runtime(&mut runtime, id, rules).unwrap_err();

        assert!(err.contains("Bad import rule"));
        assert!(err.contains("increment and decrement steps must be non-negative"));
        assert!(runtime.slaves()[0].config.rules.is_empty());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn import_rejects_duplicate_rule_ids_before_mutating_runtime() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let existing = sample_increment_rule();
        upsert_rule_in_runtime(&mut runtime, id, existing.clone()).unwrap();
        let mut duplicate = sample_increment_rule();
        duplicate.id = existing.id;
        duplicate.name = "Duplicate increment".into();

        let err = import_rules_into_runtime(&mut runtime, id, vec![existing.clone(), duplicate])
            .unwrap_err();

        assert!(err.contains(&existing.id.to_string()));
        assert!(err.contains("Duplicate increment"));
        assert_eq!(runtime.slaves()[0].config.rules, vec![existing]);
    }

    #[test]
    fn import_rejects_invalid_rules_before_mutating_runtime() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let existing = sample_increment_rule();
        upsert_rule_in_runtime(&mut runtime, id, existing.clone()).unwrap();
        let invalid = SimulationRule {
            name: "Bad increment".into(),
            action: RuleAction::Increment { step: -1 },
            ..sample_increment_rule()
        };

        let err = import_rules_into_runtime(&mut runtime, id, vec![invalid]).unwrap_err();

        assert!(err.contains("Bad increment"));
        assert!(err.contains("increment and decrement steps must be non-negative"));
        assert_eq!(runtime.slaves()[0].config.rules, vec![existing]);
    }

    #[test]
    fn import_reports_all_validation_errors_before_mutating_runtime() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(simulation_engine::model::SlaveConfig::tcp("TCP", 1, 1502));
        let existing = sample_increment_rule();
        upsert_rule_in_runtime(&mut runtime, id, existing.clone()).unwrap();
        let negative_increment = SimulationRule {
            name: "Bad increment".into(),
            action: RuleAction::Increment { step: -1 },
            ..sample_increment_rule()
        };
        let invalid_random = SimulationRule {
            name: "Bad random".into(),
            action: RuleAction::RandomInteger { min: 10, max: 1 },
            ..sample_increment_rule()
        };

        let err =
            import_rules_into_runtime(&mut runtime, id, vec![negative_increment, invalid_random])
                .unwrap_err();

        assert!(err.contains("Bad increment"));
        assert!(err.contains("increment and decrement steps must be non-negative"));
        assert!(err.contains("Bad random"));
        assert!(err.contains("random integer min must be less than or equal to max"));
        assert_eq!(runtime.slaves()[0].config.rules, vec![existing]);
    }

    #[test]
    fn insert_running_slave_stops_new_resources_when_slave_already_running() {
        let slave_id = Uuid::new_v4();
        let running = Mutex::new(HashMap::new());
        let existing_stop = Arc::new(AtomicBool::new(false));
        let existing_handle =
            spawn_stop_observer(Arc::clone(&existing_stop), Arc::new(AtomicBool::new(false)));
        running.lock().unwrap().insert(
            slave_id,
            crate::state::RunningSlave::with_rules(
                existing_stop,
                existing_handle,
                empty_running_rules(),
            ),
        );
        let new_stop = Arc::new(AtomicBool::new(false));
        let new_joined = Arc::new(AtomicBool::new(false));
        let new_handle = spawn_stop_observer(Arc::clone(&new_stop), Arc::clone(&new_joined));
        let new_running =
            crate::state::RunningSlave::with_rules(new_stop, new_handle, empty_running_rules());

        let inserted = insert_running_slave_or_stop(&running, slave_id, new_running).unwrap();

        assert!(!inserted);
        assert!(new_joined.load(Ordering::Relaxed));
        let existing = running.lock().unwrap().remove(&slave_id).unwrap();
        existing.stop();
    }

    fn spawn_stop_observer(
        stop: Arc<AtomicBool>,
        joined: Arc<AtomicBool>,
    ) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
            joined.store(true, Ordering::Relaxed);
        })
    }

    fn empty_running_rules() -> crate::state::RunningRuleSet {
        Arc::new(RwLock::new(Vec::new()))
    }

    fn occupied_tcp_port() -> (std::net::TcpListener, u16) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    fn sample_increment_rule() -> SimulationRule {
        SimulationRule {
            name: "Increment HR0".into(),
            kind: RuleKind::Value {
                target: AreaRange::new(DataArea::HoldingRegisters, 0, 1),
            },
            trigger: RuleTrigger::IntervalMs { interval_ms: 100 },
            action: RuleAction::Increment { step: 1 },
            ..SimulationRule::mapping(
                "base",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Copy,
            )
        }
    }
}
