use crate::rules::{
    AreaRange, FaultEffect, RequestMatcher, RuleAction, RuleKind, RuleTrigger, SimulationRule,
};
use automation::rules::{FormulaContext, FormulaError, evaluate_formula};
use modbus_core::{registers::RegisterStore, types::DataArea};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRequestContext {
    pub unit_id: u8,
    pub function_code: u8,
    pub pdu: Vec<u8>,
    pub area: Option<DataArea>,
    pub start: Option<u16>,
    pub quantity: Option<u16>,
    pub ranges: Vec<RuleRequestRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleRequestRange {
    pub area: DataArea,
    pub start: u16,
    pub quantity: u16,
}

impl RuleRequestContext {
    pub fn from_pdu(unit_id: u8, pdu: &[u8]) -> Result<Self, RuleRequestError> {
        let function_code = *pdu.first().ok_or(RuleRequestError::EmptyPdu)?;
        let parsed = parse_request_ranges(function_code, pdu);
        Ok(Self {
            unit_id,
            function_code,
            pdu: pdu.to_vec(),
            area: parsed.primary.map(|range| range.area),
            start: parsed.primary.map(|range| range.start),
            quantity: parsed.primary.map(|range| range.quantity),
            ranges: parsed.ranges,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedRequestRanges {
    primary: Option<RuleRequestRange>,
    ranges: Vec<RuleRequestRange>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RuleRequestError {
    #[error("empty PDU")]
    EmptyPdu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultDecision {
    Delay { delay_ms: u64 },
    NoResponse,
    ForceException { code: u8 },
    Disconnect,
    CorruptCrc,
}

pub fn decide_fault(
    rules: &[SimulationRule],
    request: &RuleRequestContext,
) -> Option<FaultDecision> {
    decide_fault_with_rule(rules, request).map(|decision| decision.decision)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultRuleDecision {
    pub rule_id: uuid::Uuid,
    pub rule_name: String,
    pub decision: FaultDecision,
}

pub fn decide_fault_with_rule(
    rules: &[SimulationRule],
    request: &RuleRequestContext,
) -> Option<FaultRuleDecision> {
    rules
        .iter()
        .filter(|rule| rule.enabled)
        .filter(|rule| matches!(rule.kind, RuleKind::Fault))
        .filter(|rule| fault_trigger_matches_request(&rule.trigger, request))
        .filter(|rule| matches_request(rule, request))
        .find_map(|rule| match &rule.action {
            RuleAction::Fault { effect } => Some(FaultRuleDecision {
                rule_id: rule.id,
                rule_name: rule.name.clone(),
                decision: fault_decision(effect),
            }),
            _ => None,
        })
}

fn fault_trigger_matches_request(trigger: &RuleTrigger, request: &RuleRequestContext) -> bool {
    match trigger {
        RuleTrigger::OnRequest => true,
        RuleTrigger::OnRead => is_read_function(request.function_code),
        RuleTrigger::OnWrite => is_write_function(request.function_code),
        RuleTrigger::OnSlaveStart | RuleTrigger::IntervalMs { .. } => false,
    }
}

fn is_read_function(function_code: u8) -> bool {
    matches!(function_code, 0x01 | 0x02 | 0x03 | 0x04 | 0x17)
}

fn is_write_function(function_code: u8) -> bool {
    matches!(function_code, 0x05 | 0x06 | 0x0F | 0x10 | 0x16 | 0x17)
}

pub fn matches_request(rule: &SimulationRule, request: &RuleRequestContext) -> bool {
    matcher_matches_request(&rule.matcher, request)
}

fn fault_decision(effect: &FaultEffect) -> FaultDecision {
    match effect {
        FaultEffect::Delay { delay_ms } => FaultDecision::Delay {
            delay_ms: *delay_ms,
        },
        FaultEffect::NoResponse => FaultDecision::NoResponse,
        FaultEffect::ForceException { exception_code } => FaultDecision::ForceException {
            code: *exception_code,
        },
        FaultEffect::Disconnect => FaultDecision::Disconnect,
        FaultEffect::CorruptCrc => FaultDecision::CorruptCrc,
    }
}

fn matcher_matches_request(matcher: &RequestMatcher, request: &RuleRequestContext) -> bool {
    if matcher
        .unit_id
        .is_some_and(|unit_id| unit_id != request.unit_id)
    {
        return false;
    }
    if matcher
        .function_code
        .is_some_and(|function_code| function_code != request.function_code)
    {
        return false;
    }
    if matcher.area.is_some() || matcher.start.is_some() || matcher.quantity.is_some() {
        return request
            .ranges
            .iter()
            .any(|range| matcher_matches_range(matcher, range));
    }

    true
}

fn matcher_matches_range(matcher: &RequestMatcher, range: &RuleRequestRange) -> bool {
    if matcher.area.is_some_and(|area| area != range.area) {
        return false;
    }
    if let Some(start) = matcher.start {
        return ranges_overlap(
            start,
            matcher.quantity.unwrap_or(1),
            range.start,
            range.quantity,
        );
    }

    true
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

fn parse_request_ranges(function_code: u8, pdu: &[u8]) -> ParsedRequestRanges {
    let ranges = match function_code {
        0x01 | 0x02 | 0x03 | 0x04 | 0x0F | 0x10 if pdu.len() >= 5 => {
            vec![RuleRequestRange {
                area: function_area(function_code).expect("function has data area"),
                start: u16::from_be_bytes([pdu[1], pdu[2]]),
                quantity: u16::from_be_bytes([pdu[3], pdu[4]]),
            }]
        }
        0x05 | 0x06 | 0x16 if pdu.len() >= 3 => {
            vec![RuleRequestRange {
                area: function_area(function_code).expect("function has data area"),
                start: u16::from_be_bytes([pdu[1], pdu[2]]),
                quantity: 1,
            }]
        }
        0x17 if pdu.len() >= 9 => vec![
            RuleRequestRange {
                area: DataArea::HoldingRegisters,
                start: u16::from_be_bytes([pdu[1], pdu[2]]),
                quantity: u16::from_be_bytes([pdu[3], pdu[4]]),
            },
            RuleRequestRange {
                area: DataArea::HoldingRegisters,
                start: u16::from_be_bytes([pdu[5], pdu[6]]),
                quantity: u16::from_be_bytes([pdu[7], pdu[8]]),
            },
        ],
        _ => Vec::new(),
    };

    ParsedRequestRanges {
        primary: ranges.first().copied(),
        ranges,
    }
}

fn function_area(function_code: u8) -> Option<DataArea> {
    match function_code {
        0x01 | 0x05 | 0x0F => Some(DataArea::Coils),
        0x02 => Some(DataArea::DiscreteInputs),
        0x03 | 0x06 | 0x10 | 0x16 | 0x17 => Some(DataArea::HoldingRegisters),
        0x04 => Some(DataArea::InputRegisters),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleContext {
    pub time_ms: u64,
    pub write_value: Option<i64>,
    pub random_seed: Option<u64>,
}

impl RuleContext {
    pub fn manual() -> Self {
        Self {
            random_seed: Some(0),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleExecution {
    pub writes: Vec<RuleWrite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleWrite {
    pub area: DataArea,
    pub address: u16,
    pub value: i64,
}

#[derive(Debug, Error, PartialEq)]
pub enum RuleExecutionError {
    #[error("fault actions are not supported by value rule evaluation")]
    FaultActionUnsupported,
    #[error("random integer min must be less than or equal to max")]
    InvalidRandomRange,
    #[error("increment and decrement steps must be non-negative")]
    NegativeStep,
    #[error("mapping source and target quantities must match")]
    MappingQuantityMismatch,
    #[error("address range exceeds data area bounds")]
    AddressRangeOutOfBounds,
    #[error(transparent)]
    Formula(#[from] FormulaError),
}

pub fn apply_rule(
    store: &mut RegisterStore,
    rule: &SimulationRule,
    context: RuleContext,
) -> Result<RuleExecution, RuleExecutionError> {
    let mut execution = RuleExecution::default();
    if !rule.enabled {
        return Ok(execution);
    }

    match &rule.kind {
        RuleKind::Value { target } => {
            ensure_range_in_bounds(target)?;
            apply_value_range(store, target, None, &rule.action, context, &mut execution)?;
        }
        RuleKind::Mapping { source, target } => {
            ensure_range_in_bounds(source)?;
            ensure_range_in_bounds(target)?;
            if source.quantity != target.quantity {
                return Err(RuleExecutionError::MappingQuantityMismatch);
            }
            apply_value_range(
                store,
                target,
                Some(*source),
                &rule.action,
                context,
                &mut execution,
            )?;
        }
        RuleKind::Fault => return Err(RuleExecutionError::FaultActionUnsupported),
    }

    Ok(execution)
}

fn apply_value_range(
    store: &mut RegisterStore,
    target: &AreaRange,
    source: Option<AreaRange>,
    action: &RuleAction,
    context: RuleContext,
    execution: &mut RuleExecution,
) -> Result<(), RuleExecutionError> {
    if matches!(action, RuleAction::Fault { .. }) {
        return Err(RuleExecutionError::FaultActionUnsupported);
    }

    for index in 0..target.quantity {
        let target_address = target.start + index;
        let source_value = source
            .map(|source| read_value(store, source.area, source.start + index))
            .unwrap_or_else(|| read_value(store, target.area, target_address));
        let target_value = read_value(store, target.area, target_address);
        let next = evaluate_action(action, source_value, target_value, index, context)?;
        let written = write_value(store, target.area, target_address, next);
        execution.writes.push(RuleWrite {
            area: target.area,
            address: target_address,
            value: written,
        });
    }

    Ok(())
}

fn evaluate_action(
    action: &RuleAction,
    source: i64,
    target: i64,
    index: u16,
    context: RuleContext,
) -> Result<i64, RuleExecutionError> {
    match action {
        RuleAction::Fixed { value } => Ok(*value),
        RuleAction::RandomInteger { min, max } => random_integer(*min, *max, index, context),
        RuleAction::Increment { step } => {
            if *step < 0 {
                return Err(RuleExecutionError::NegativeStep);
            }
            Ok(target.saturating_add(*step))
        }
        RuleAction::Decrement { step } => {
            if *step < 0 {
                return Err(RuleExecutionError::NegativeStep);
            }
            Ok(target.saturating_sub(*step))
        }
        RuleAction::Toggle => Ok(if target == 0 { 1 } else { 0 }),
        RuleAction::Copy => Ok(source),
        RuleAction::ScaleOffset { scale, offset } => {
            Ok((source as f64 * scale + offset).round() as i64)
        }
        RuleAction::Formula { expression } => {
            let formula_context = FormulaContext {
                source: source as f64,
                target: target as f64,
                index: f64::from(index),
                time_ms: context.time_ms as f64,
                write_value: context.write_value.unwrap_or(0) as f64,
                random_seed: context
                    .random_seed
                    .map(|seed| seed.wrapping_add(u64::from(index))),
            };
            Ok(evaluate_formula(expression, &formula_context)?.round() as i64)
        }
        RuleAction::Fault { .. } => Err(RuleExecutionError::FaultActionUnsupported),
    }
}

fn read_value(store: &RegisterStore, area: DataArea, address: u16) -> i64 {
    match area {
        DataArea::Coils | DataArea::DiscreteInputs => {
            i64::from(store.read_bit(area, address).unwrap_or(false))
        }
        DataArea::InputRegisters | DataArea::HoldingRegisters => {
            i64::from(store.read_register(area, address).unwrap_or(0))
        }
    }
}

fn write_value(store: &mut RegisterStore, area: DataArea, address: u16, value: i64) -> i64 {
    match area {
        DataArea::Coils | DataArea::DiscreteInputs => {
            let normalized = value != 0;
            store.set_bit(area, address, normalized);
            i64::from(normalized)
        }
        DataArea::InputRegisters | DataArea::HoldingRegisters => {
            let clamped = value.clamp(0, i64::from(u16::MAX)) as u16;
            store.set_register(area, address, clamped);
            i64::from(clamped)
        }
    }
}

fn random_integer(
    min: i64,
    max: i64,
    index: u16,
    context: RuleContext,
) -> Result<i64, RuleExecutionError> {
    if min > max {
        return Err(RuleExecutionError::InvalidRandomRange);
    }
    let span = (max as i128 - min as i128 + 1) as u128;
    let seed = context
        .random_seed
        .unwrap_or(context.time_ms)
        .wrapping_add(u64::from(index));
    let offset = (splitmix64(seed) as u128) % span;
    Ok((min as i128 + offset as i128) as i64)
}

fn splitmix64(seed: u64) -> u64 {
    let mut value = seed ^ 0x9E37_79B9_7F4A_7C15;
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn ensure_range_in_bounds(range: &AreaRange) -> Result<(), RuleExecutionError> {
    if range.quantity == 0 {
        return Ok(());
    }
    let end = u32::from(range.start) + u32::from(range.quantity);
    if end > 65_536 {
        Err(RuleExecutionError::AddressRangeOutOfBounds)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{FaultDecision, RuleContext, RuleRequestContext, apply_rule, decide_fault};
    use crate::rules::{
        AreaRange, FaultEffect, RequestMatcher, RuleAction, RuleKind, RuleTrigger, SimulationRule,
    };
    use modbus_core::{registers::RegisterStore, types::DataArea};

    #[test]
    fn copy_mapping_updates_input_register_from_holding_register() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 123);
        let rule = SimulationRule::mapping(
            "mirror",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Copy,
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(123));
    }

    #[test]
    fn forced_exception_matches_function_and_address() {
        let rule = forced_exception_rule(0x03, 10, 2, 2);
        let request = RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x0A, 0x00, 0x01]).unwrap();

        assert_eq!(
            decide_fault(&[rule], &request),
            Some(FaultDecision::ForceException { code: 2 })
        );
    }

    #[test]
    fn non_matching_fault_rule_does_not_apply() {
        let rule = forced_exception_rule(0x04, 10, 2, 2);
        let request = RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x0A, 0x00, 0x01]).unwrap();

        assert_eq!(decide_fault(&[rule], &request), None);
    }

    #[test]
    fn fault_rules_respect_request_trigger_kind() {
        let read_request =
            RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]).unwrap();
        let write_request =
            RuleRequestContext::from_pdu(1, &[0x06, 0x00, 0x00, 0x00, 0x01]).unwrap();

        let mut read_fault = forced_exception_rule(0x03, 0, 1, 2);
        read_fault.matcher = RequestMatcher::default();
        read_fault.trigger = RuleTrigger::OnRead;
        assert_eq!(
            decide_fault(&[read_fault.clone()], &read_request),
            Some(FaultDecision::ForceException { code: 2 })
        );
        assert_eq!(decide_fault(&[read_fault], &write_request), None);

        let mut write_fault = forced_exception_rule(0x06, 0, 1, 2);
        write_fault.matcher = RequestMatcher::default();
        write_fault.trigger = RuleTrigger::OnWrite;
        assert_eq!(
            decide_fault(&[write_fault.clone()], &write_request),
            Some(FaultDecision::ForceException { code: 2 })
        );
        assert_eq!(decide_fault(&[write_fault], &read_request), None);
    }

    #[test]
    fn slave_start_fault_rule_does_not_apply_to_requests() {
        let mut rule = forced_exception_rule(0x03, 0, 1, 2);
        rule.matcher = RequestMatcher::default();
        rule.trigger = RuleTrigger::OnSlaveStart;
        let request = RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]).unwrap();

        assert_eq!(decide_fault(&[rule], &request), None);
    }

    #[test]
    fn read_write_multiple_registers_fault_matches_write_range() {
        let rule = forced_exception_rule(0x17, 10, 1, 2);
        let request = RuleRequestContext::from_pdu(
            1,
            &[
                0x17, 0x00, 0x64, 0x00, 0x01, 0x00, 0x0A, 0x00, 0x01, 0x02, 0x12, 0x34,
            ],
        )
        .unwrap();

        assert_eq!(
            decide_fault(&[rule], &request),
            Some(FaultDecision::ForceException { code: 2 })
        );
    }

    #[test]
    fn formula_mapping_can_scale_source_value() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 12);
        let rule = SimulationRule::mapping(
            "scale",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::Formula {
                expression: "clamp(source * 10 + 5, 0, 65535)".into(),
            },
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(125));
    }

    #[test]
    fn mapping_from_register_to_bit_normalizes_nonzero_to_true() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 2, 7);
        let rule = SimulationRule::mapping(
            "nonzero to bit",
            AreaRange::new(DataArea::HoldingRegisters, 2, 1),
            AreaRange::new(DataArea::DiscreteInputs, 3, 1),
            RuleAction::Copy,
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(store.read_bit(DataArea::DiscreteInputs, 3), Some(true));
    }

    #[test]
    fn value_increment_clamps_register_to_u16_range() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::InputRegisters, 4, u16::MAX);
        let rule = SimulationRule {
            kind: crate::rules::RuleKind::Value {
                target: AreaRange::new(DataArea::InputRegisters, 4, 1),
            },
            action: RuleAction::Increment { step: 10 },
            ..SimulationRule::mapping(
                "increment",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                AreaRange::new(DataArea::InputRegisters, 4, 1),
                RuleAction::Copy,
            )
        };

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(
            store.read_register(DataArea::InputRegisters, 4),
            Some(u16::MAX)
        );
    }

    #[test]
    fn value_actions_support_fixed_decrement_toggle_and_random_integer() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 5, 3);

        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::DiscreteInputs, 1, 1),
                RuleAction::Fixed { value: 9 },
            ),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::HoldingRegisters, 5, 1),
                RuleAction::Decrement { step: 10 },
            ),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(AreaRange::new(DataArea::Coils, 2, 1), RuleAction::Toggle),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::InputRegisters, 6, 1),
                RuleAction::RandomInteger { min: 10, max: 20 },
            ),
            RuleContext {
                random_seed: Some(42),
                ..RuleContext::manual()
            },
        )
        .unwrap();

        assert_eq!(store.read_bit(DataArea::DiscreteInputs, 1), Some(true));
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 5), Some(0));
        assert_eq!(store.read_bit(DataArea::Coils, 2), Some(true));
        assert!((10..=20).contains(&store.read_register(DataArea::InputRegisters, 6).unwrap()));
    }

    #[test]
    fn scale_offset_mapping_clamps_register_output() {
        let mut store = RegisterStore::new_full_range();
        store.set_register(DataArea::HoldingRegisters, 10, 40_000);
        let rule = SimulationRule::mapping(
            "scale",
            AreaRange::new(DataArea::HoldingRegisters, 10, 1),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::ScaleOffset {
                scale: 2.0,
                offset: 10.0,
            },
        );

        apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert_eq!(
            store.read_register(DataArea::InputRegisters, 20),
            Some(u16::MAX)
        );
    }

    fn value_rule(target: AreaRange, action: RuleAction) -> SimulationRule {
        SimulationRule {
            kind: crate::rules::RuleKind::Value { target },
            action,
            ..SimulationRule::mapping(
                "value",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                target,
                RuleAction::Copy,
            )
        }
    }

    fn forced_exception_rule(
        function_code: u8,
        start: u16,
        quantity: u16,
        exception_code: u8,
    ) -> SimulationRule {
        SimulationRule {
            name: "fault".into(),
            kind: RuleKind::Fault,
            trigger: RuleTrigger::OnRequest,
            matcher: RequestMatcher {
                unit_id: Some(1),
                function_code: Some(function_code),
                area: Some(DataArea::HoldingRegisters),
                start: Some(start),
                quantity: Some(quantity),
            },
            action: RuleAction::Fault {
                effect: FaultEffect::ForceException { exception_code },
            },
            ..SimulationRule::mapping(
                "base",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Copy,
            )
        }
    }

    #[test]
    fn disabled_rule_does_not_write() {
        let mut store = RegisterStore::new_full_range();
        let mut rule = value_rule(
            AreaRange::new(DataArea::HoldingRegisters, 1, 1),
            RuleAction::Fixed { value: 99 },
        );
        rule.enabled = false;

        let execution = apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

        assert!(execution.writes.is_empty());
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 1), Some(0));
    }

    #[test]
    fn rejects_fault_unsupported_out_of_bounds_and_mapping_quantity_mismatch() {
        let mut store = RegisterStore::new_full_range();
        let fault = SimulationRule {
            kind: crate::rules::RuleKind::Fault,
            action: RuleAction::Copy,
            ..value_rule(
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Copy,
            )
        };
        let out_of_bounds = value_rule(
            AreaRange::new(DataArea::HoldingRegisters, u16::MAX, 2),
            RuleAction::Copy,
        );
        let mismatch = SimulationRule::mapping(
            "mismatch",
            AreaRange::new(DataArea::HoldingRegisters, 0, 2),
            AreaRange::new(DataArea::InputRegisters, 0, 1),
            RuleAction::Copy,
        );

        assert_eq!(
            apply_rule(&mut store, &fault, RuleContext::manual()).unwrap_err(),
            super::RuleExecutionError::FaultActionUnsupported
        );
        assert_eq!(
            apply_rule(&mut store, &out_of_bounds, RuleContext::manual()).unwrap_err(),
            super::RuleExecutionError::AddressRangeOutOfBounds
        );
        assert_eq!(
            apply_rule(&mut store, &mismatch, RuleContext::manual()).unwrap_err(),
            super::RuleExecutionError::MappingQuantityMismatch
        );
    }

    #[test]
    fn rejects_negative_increment_and_decrement_steps() {
        let mut store = RegisterStore::new_full_range();

        assert_eq!(
            apply_rule(
                &mut store,
                &value_rule(
                    AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                    RuleAction::Increment { step: -1 }
                ),
                RuleContext::manual()
            )
            .unwrap_err(),
            super::RuleExecutionError::NegativeStep
        );
        assert_eq!(
            apply_rule(
                &mut store,
                &value_rule(
                    AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                    RuleAction::Decrement { step: -1 }
                ),
                RuleContext::manual()
            )
            .unwrap_err(),
            super::RuleExecutionError::NegativeStep
        );
    }

    #[test]
    fn clamps_negative_register_values_and_false_bits() {
        let mut store = RegisterStore::new_full_range();
        store.set_bit(DataArea::Coils, 2, true);

        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::HoldingRegisters, 1, 1),
                RuleAction::Fixed { value: -50 },
            ),
            RuleContext::manual(),
        )
        .unwrap();
        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::Coils, 2, 1),
                RuleAction::Fixed { value: 0 },
            ),
            RuleContext::manual(),
        )
        .unwrap();

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 1), Some(0));
        assert_eq!(store.read_bit(DataArea::Coils, 2), Some(false));
    }

    #[test]
    fn rejects_invalid_and_wide_random_integer_ranges() {
        let mut store = RegisterStore::new_full_range();

        assert_eq!(
            apply_rule(
                &mut store,
                &value_rule(
                    AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                    RuleAction::RandomInteger { min: 20, max: 10 }
                ),
                RuleContext::manual()
            )
            .unwrap_err(),
            super::RuleExecutionError::InvalidRandomRange
        );

        apply_rule(
            &mut store,
            &value_rule(
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::RandomInteger {
                    min: i64::MIN,
                    max: i64::MAX,
                },
            ),
            RuleContext::manual(),
        )
        .unwrap();
    }
}
