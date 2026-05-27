pub use modbus_core::types::DataArea;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimulationRule {
    pub id: Uuid,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub kind: RuleKind,
    pub trigger: RuleTrigger,
    #[serde(default)]
    pub matcher: RequestMatcher,
    pub action: RuleAction,
}

impl SimulationRule {
    pub fn mapping(
        name: impl Into<String>,
        source: AreaRange,
        target: AreaRange,
        action: RuleAction,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            enabled: true,
            kind: RuleKind::Mapping { source, target },
            trigger: RuleTrigger::OnRequest,
            matcher: RequestMatcher::default(),
            action,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum RuleKind {
    Value {
        target: AreaRange,
    },
    Mapping {
        source: AreaRange,
        target: AreaRange,
    },
    Fault,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum RuleTrigger {
    OnSlaveStart,
    IntervalMs { interval_ms: u64 },
    OnRead,
    OnWrite,
    OnRequest,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AreaRange {
    #[serde(with = "data_area_key")]
    pub area: DataArea,
    pub start: u16,
    pub quantity: u16,
}

impl AreaRange {
    pub fn new(area: DataArea, start: u16, quantity: u16) -> Self {
        Self {
            area,
            start,
            quantity,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RequestMatcher {
    #[serde(default)]
    pub unit_id: Option<u8>,
    #[serde(default)]
    pub function_code: Option<u8>,
    #[serde(
        default,
        serialize_with = "data_area_key::serialize_option",
        deserialize_with = "data_area_key::deserialize_option"
    )]
    pub area: Option<DataArea>,
    #[serde(default)]
    pub start: Option<u16>,
    #[serde(default)]
    pub quantity: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum RuleAction {
    Fixed { value: i64 },
    RandomInteger { min: i64, max: i64 },
    Increment { step: i64 },
    Decrement { step: i64 },
    Toggle,
    Copy,
    ScaleOffset { scale: f64, offset: f64 },
    Formula { expression: String },
    Fault { effect: FaultEffect },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum FaultEffect {
    Delay { delay_ms: u64 },
    NoResponse,
    ForceException { exception_code: u8 },
    Disconnect,
    CorruptCrc,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RuleValidationError {
    #[error("source and target quantities must match for mapping rules")]
    MappingQuantityMismatch,
    #[error("random integer min must be less than or equal to max")]
    InvalidRandomRange,
    #[error("increment and decrement steps must be non-negative")]
    NegativeStep,
    #[error("address range exceeds data area bounds")]
    AddressRangeOutOfBounds,
    #[error("fault rules must use fault actions")]
    FaultRuleRequiresFaultAction,
    #[error("fault actions can only be used by fault rules")]
    FaultActionRequiresFaultRule,
    #[error("fault rules cannot use interval triggers")]
    IntervalFaultUnsupported,
    #[error("fault rules cannot use slave start triggers")]
    SlaveStartFaultUnsupported,
}

pub fn validate_rule(rule: &SimulationRule) -> Result<(), RuleValidationError> {
    match &rule.kind {
        RuleKind::Value { target } => validate_range(target)?,
        RuleKind::Mapping { source, target } => {
            validate_range(source)?;
            validate_range(target)?;
        }
        RuleKind::Fault => {}
    }

    if let (RuleKind::Mapping { source, target }, _) = (&rule.kind, &rule.action)
        && source.quantity != target.quantity
    {
        return Err(RuleValidationError::MappingQuantityMismatch);
    }

    match (&rule.kind, &rule.action) {
        (RuleKind::Fault, RuleAction::Fault { .. }) => {}
        (RuleKind::Fault, _) => return Err(RuleValidationError::FaultRuleRequiresFaultAction),
        (_, RuleAction::Fault { .. }) => {
            return Err(RuleValidationError::FaultActionRequiresFaultRule);
        }
        _ => {}
    }

    match rule.action {
        RuleAction::RandomInteger { min, max } if min > max => {
            return Err(RuleValidationError::InvalidRandomRange);
        }
        RuleAction::Increment { step } | RuleAction::Decrement { step } if step < 0 => {
            return Err(RuleValidationError::NegativeStep);
        }
        _ => {}
    }

    if matches!(rule.trigger, RuleTrigger::IntervalMs { .. })
        && (matches!(rule.kind, RuleKind::Fault) || matches!(rule.action, RuleAction::Fault { .. }))
    {
        return Err(RuleValidationError::IntervalFaultUnsupported);
    }

    if matches!(rule.trigger, RuleTrigger::OnSlaveStart)
        && (matches!(rule.kind, RuleKind::Fault) || matches!(rule.action, RuleAction::Fault { .. }))
    {
        return Err(RuleValidationError::SlaveStartFaultUnsupported);
    }

    Ok(())
}

fn validate_range(range: &AreaRange) -> Result<(), RuleValidationError> {
    if range.quantity == 0 {
        return Ok(());
    }
    let end = u32::from(range.start) + u32::from(range.quantity);
    if end > 65_536 {
        Err(RuleValidationError::AddressRangeOutOfBounds)
    } else {
        Ok(())
    }
}

fn default_true() -> bool {
    true
}

mod data_area_key {
    use super::DataArea;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S>(area: &DataArea, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(to_key(*area))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<DataArea, D::Error>
    where
        D: Deserializer<'de>,
    {
        let key = String::deserialize(deserializer)?;
        from_key(&key).map_err(D::Error::custom)
    }

    pub fn serialize_option<S>(area: &Option<DataArea>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match area {
            Some(area) => serializer.serialize_some(to_key(*area)),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize_option<'de, D>(deserializer: D) -> Result<Option<DataArea>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let key = Option::<String>::deserialize(deserializer)?;
        key.as_deref()
            .map(from_key)
            .transpose()
            .map_err(D::Error::custom)
    }

    fn to_key(area: DataArea) -> &'static str {
        match area {
            DataArea::Coils => "coils",
            DataArea::DiscreteInputs => "discreteInputs",
            DataArea::InputRegisters => "inputRegisters",
            DataArea::HoldingRegisters => "holdingRegisters",
        }
    }

    fn from_key(key: &str) -> Result<DataArea, String> {
        match key {
            "coils" => Ok(DataArea::Coils),
            "discreteInputs" => Ok(DataArea::DiscreteInputs),
            "inputRegisters" => Ok(DataArea::InputRegisters),
            "holdingRegisters" => Ok(DataArea::HoldingRegisters),
            other => Err(format!("unknown data area key {other}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AreaRange, FaultEffect, RequestMatcher, RuleAction, RuleKind, RuleTrigger, SimulationRule,
        validate_rule,
    };
    use crate::model::SlaveConfig;
    use modbus_core::types::DataArea;
    use serde_json::json;

    #[test]
    fn validates_mapping_range_lengths() {
        let rule = SimulationRule::mapping(
            "Mirror HR to IR",
            AreaRange::new(DataArea::HoldingRegisters, 10, 2),
            AreaRange::new(DataArea::InputRegisters, 20, 1),
            RuleAction::ScaleOffset {
                scale: 1.0,
                offset: 0.0,
            },
        );

        assert_eq!(
            validate_rule(&rule).unwrap_err().to_string(),
            "source and target quantities must match for mapping rules"
        );
    }

    #[test]
    fn rejects_invalid_rule_kind_action_pairings() {
        let fault_kind_with_data_action = SimulationRule {
            kind: RuleKind::Fault,
            trigger: RuleTrigger::OnRequest,
            action: RuleAction::Fixed { value: 1 },
            ..value_rule(
                RuleTrigger::OnRequest,
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Fixed { value: 1 },
            )
        };
        let value_kind_with_fault_action = value_rule(
            RuleTrigger::OnRequest,
            AreaRange::new(DataArea::HoldingRegisters, 0, 1),
            RuleAction::Fault {
                effect: FaultEffect::NoResponse,
            },
        );

        assert_eq!(
            validate_rule(&fault_kind_with_data_action)
                .unwrap_err()
                .to_string(),
            "fault rules must use fault actions"
        );
        assert_eq!(
            validate_rule(&value_kind_with_fault_action)
                .unwrap_err()
                .to_string(),
            "fault actions can only be used by fault rules"
        );
    }

    #[test]
    fn validates_rules_that_would_fail_every_interval_tick() {
        let invalid_random = value_rule(
            RuleTrigger::IntervalMs { interval_ms: 100 },
            AreaRange::new(DataArea::HoldingRegisters, 0, 1),
            RuleAction::RandomInteger { min: 20, max: 10 },
        );
        let negative_increment = value_rule(
            RuleTrigger::IntervalMs { interval_ms: 100 },
            AreaRange::new(DataArea::HoldingRegisters, 0, 1),
            RuleAction::Increment { step: -1 },
        );
        let out_of_bounds = value_rule(
            RuleTrigger::IntervalMs { interval_ms: 100 },
            AreaRange::new(DataArea::HoldingRegisters, u16::MAX, 2),
            RuleAction::Fixed { value: 1 },
        );
        let interval_fault = SimulationRule {
            kind: RuleKind::Fault,
            trigger: RuleTrigger::IntervalMs { interval_ms: 100 },
            action: RuleAction::Fault {
                effect: FaultEffect::NoResponse,
            },
            ..value_rule(
                RuleTrigger::OnRequest,
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Fixed { value: 1 },
            )
        };

        assert_eq!(
            validate_rule(&invalid_random).unwrap_err().to_string(),
            "random integer min must be less than or equal to max"
        );
        assert_eq!(
            validate_rule(&negative_increment).unwrap_err().to_string(),
            "increment and decrement steps must be non-negative"
        );
        assert_eq!(
            validate_rule(&out_of_bounds).unwrap_err().to_string(),
            "address range exceeds data area bounds"
        );
        assert_eq!(
            validate_rule(&interval_fault).unwrap_err().to_string(),
            "fault rules cannot use interval triggers"
        );
    }

    #[test]
    fn allows_non_interval_fault_rules_for_transport_hooks() {
        let rule = SimulationRule {
            kind: RuleKind::Fault,
            trigger: RuleTrigger::OnRequest,
            action: RuleAction::Fault {
                effect: FaultEffect::ForceException { exception_code: 2 },
            },
            ..value_rule(
                RuleTrigger::OnRequest,
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Fixed { value: 1 },
            )
        };

        validate_rule(&rule).unwrap();
    }

    #[test]
    fn rejects_slave_start_fault_rules() {
        let rule = SimulationRule {
            kind: RuleKind::Fault,
            trigger: RuleTrigger::OnSlaveStart,
            action: RuleAction::Fault {
                effect: FaultEffect::NoResponse,
            },
            ..value_rule(
                RuleTrigger::OnRequest,
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                RuleAction::Fixed { value: 1 },
            )
        };

        assert_eq!(
            validate_rule(&rule).unwrap_err().to_string(),
            "fault rules cannot use slave start triggers"
        );
    }

    #[test]
    fn default_slave_has_no_rules() {
        let config = SlaveConfig::tcp("TCP Slave", 1, 1502);

        assert!(config.rules.is_empty());
    }

    #[test]
    fn serializes_rule_schema_with_camel_case_json_shape() {
        let rule = SimulationRule {
            id: "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa".parse().unwrap(),
            name: "Delayed holding register fault".into(),
            enabled: true,
            kind: RuleKind::Value {
                target: AreaRange::new(DataArea::HoldingRegisters, 10, 2),
            },
            trigger: RuleTrigger::IntervalMs { interval_ms: 250 },
            matcher: RequestMatcher {
                area: Some(DataArea::HoldingRegisters),
                ..RequestMatcher::default()
            },
            action: RuleAction::Fault {
                effect: FaultEffect::Delay { delay_ms: 75 },
            },
        };

        let json = serde_json::to_value(&rule).unwrap();

        assert_eq!(json["kind"]["type"], "value");
        assert_eq!(json["kind"]["target"]["area"], "holdingRegisters");
        assert_eq!(
            json["trigger"],
            json!({ "type": "intervalMs", "intervalMs": 250 })
        );
        assert_eq!(json["matcher"]["area"], "holdingRegisters");
        assert_eq!(
            json["action"]["effect"],
            json!({ "type": "delay", "delayMs": 75 })
        );

        let forced_exception = FaultEffect::ForceException { exception_code: 2 };
        assert_eq!(
            serde_json::to_value(forced_exception).unwrap(),
            json!({ "type": "forceException", "exceptionCode": 2 })
        );
    }

    #[test]
    fn deserializes_rule_area_from_camel_case_data_area_keys() {
        let range: AreaRange = serde_json::from_value(json!({
            "area": "discreteInputs",
            "start": 1,
            "quantity": 3
        }))
        .unwrap();
        let matcher: RequestMatcher = serde_json::from_value(json!({
            "area": "inputRegisters"
        }))
        .unwrap();

        assert_eq!(range.area, DataArea::DiscreteInputs);
        assert_eq!(matcher.area, Some(DataArea::InputRegisters));
    }

    fn value_rule(trigger: RuleTrigger, target: AreaRange, action: RuleAction) -> SimulationRule {
        SimulationRule {
            kind: RuleKind::Value { target },
            trigger,
            action,
            ..SimulationRule::mapping(
                "value",
                AreaRange::new(DataArea::HoldingRegisters, 0, 1),
                target,
                RuleAction::Copy,
            )
        }
    }
}
