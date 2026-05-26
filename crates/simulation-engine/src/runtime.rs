use crate::{
    behavior::BehaviorConfig,
    model::{InitialValues, SlaveConfig},
    rules::{SimulationRule, validate_rule},
};
use modbus_core::registers::RegisterStore;
use modbus_core::types::DataArea;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SlaveRuntime {
    pub config: SlaveConfig,
    pub behavior: BehaviorConfig,
    pub store: Arc<Mutex<RegisterStore>>,
}

#[derive(Debug, Default)]
pub struct SimulationRuntime {
    slaves: Vec<SlaveRuntime>,
}

impl SimulationRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_slave(&mut self, config: SlaveConfig) -> Uuid {
        let id = config.id;
        let store = store_from_initial_values(&config.initial_values);
        self.slaves.push(SlaveRuntime {
            config,
            behavior: BehaviorConfig::default(),
            store,
        });
        id
    }

    pub fn get_slave_mut(&mut self, id: Uuid) -> Option<&mut SlaveRuntime> {
        self.slaves.iter_mut().find(|slave| slave.config.id == id)
    }

    pub fn get_slave(&self, id: Uuid) -> Option<&SlaveRuntime> {
        self.slaves.iter().find(|slave| slave.config.id == id)
    }

    pub fn upsert_rule(
        &mut self,
        id: Uuid,
        rule: SimulationRule,
    ) -> Result<SimulationRule, String> {
        validate_rule(&rule).map_err(|error| error.to_string())?;
        let slave = self
            .get_slave_mut(id)
            .ok_or_else(|| format!("slave {id} not found"))?;

        if let Some(existing) = slave
            .config
            .rules
            .iter_mut()
            .find(|existing| existing.id == rule.id)
        {
            *existing = rule.clone();
        } else {
            slave.config.rules.push(rule.clone());
        }

        Ok(rule)
    }

    pub fn delete_rule(&mut self, id: Uuid, rule_id: Uuid) -> Result<(), String> {
        let slave = self
            .get_slave_mut(id)
            .ok_or_else(|| format!("slave {id} not found"))?;
        let original_len = slave.config.rules.len();
        slave.config.rules.retain(|rule| rule.id != rule_id);

        if slave.config.rules.len() == original_len {
            return Err(format!("rule {rule_id} not found"));
        }

        Ok(())
    }

    pub fn set_rule_enabled(
        &mut self,
        id: Uuid,
        rule_id: Uuid,
        enabled: bool,
    ) -> Result<SimulationRule, String> {
        let slave = self
            .get_slave_mut(id)
            .ok_or_else(|| format!("slave {id} not found"))?;
        let rule = slave
            .config
            .rules
            .iter_mut()
            .find(|rule| rule.id == rule_id)
            .ok_or_else(|| format!("rule {rule_id} not found"))?;
        rule.enabled = enabled;
        Ok(rule.clone())
    }

    pub fn slaves(&self) -> &[SlaveRuntime] {
        &self.slaves
    }

    pub fn replace_slaves(&mut self, configs: Vec<SlaveConfig>) {
        self.slaves = configs
            .into_iter()
            .map(|config| SlaveRuntime {
                store: store_from_initial_values(&config.initial_values),
                config,
                behavior: BehaviorConfig::default(),
            })
            .collect();
    }

    pub fn slave_count(&self) -> usize {
        self.slaves.len()
    }
}

fn store_from_initial_values(initial_values: &InitialValues) -> Arc<Mutex<RegisterStore>> {
    let mut store = RegisterStore::new_full_range();
    for value in &initial_values.coils {
        store.set_bit(DataArea::Coils, value.address, value.value);
    }
    for value in &initial_values.discrete_inputs {
        store.set_bit(DataArea::DiscreteInputs, value.address, value.value);
    }
    for value in &initial_values.input_registers {
        store.set_register(DataArea::InputRegisters, value.address, value.value);
    }
    for value in &initial_values.holding_registers {
        store.set_register(DataArea::HoldingRegisters, value.address, value.value);
    }
    Arc::new(Mutex::new(store))
}

#[cfg(test)]
mod tests {
    use super::SimulationRuntime;
    use crate::model::SlaveConfig;
    use crate::rules::{AreaRange, RuleAction, RuleKind, RuleTrigger, SimulationRule};
    use modbus_core::types::DataArea;

    #[test]
    fn adds_slave_runtime() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(SlaveConfig::tcp("PLC simulator", 1, 1502));
        assert!(!id.is_nil());
        assert_eq!(runtime.slave_count(), 1);
    }

    #[test]
    fn replaces_slaves_from_project_configs() {
        let mut runtime = SimulationRuntime::new();
        runtime.add_slave(SlaveConfig::tcp("Old", 1, 1502));
        let config = SlaveConfig::rtu("Pump bench", 1, "COM5", 115200, "None", 8, 1);
        let id = config.id;

        runtime.replace_slaves(vec![config]);

        assert_eq!(runtime.slave_count(), 1);
        assert_eq!(runtime.slaves()[0].config.id, id);
        assert_eq!(runtime.slaves()[0].config.name, "Pump bench");
    }

    #[test]
    fn applies_initial_values_to_runtime_store() {
        use crate::model::{BitValue, RegisterValue};
        use modbus_core::types::DataArea;

        let mut config = SlaveConfig::rtu("Pump bench", 1, "COM5", 115200, "None", 8, 1);
        config.initial_values.discrete_inputs.push(BitValue {
            address: 1,
            value: true,
        });
        config.initial_values.input_registers.push(RegisterValue {
            address: 3,
            value: 44,
        });

        let mut runtime = SimulationRuntime::new();
        runtime.add_slave(config);
        let store = runtime.slaves()[0].store.lock().unwrap();

        assert_eq!(store.read_bit(DataArea::DiscreteInputs, 1), Some(true));
        assert_eq!(store.read_register(DataArea::InputRegisters, 3), Some(44));
    }

    #[test]
    fn upserts_rule_by_slave_id() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(SlaveConfig::tcp("TCP", 1, 1502));
        let mut rule = sample_increment_rule();

        runtime.upsert_rule(id, rule.clone()).unwrap();
        rule.name = "Increment HR0 quickly".into();
        runtime.upsert_rule(id, rule.clone()).unwrap();

        assert_eq!(runtime.slaves()[0].config.rules, vec![rule]);
    }

    #[test]
    fn toggles_and_deletes_rule_by_slave_id() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(SlaveConfig::tcp("TCP", 1, 1502));
        let rule = sample_increment_rule();
        let rule_id = rule.id;
        runtime.upsert_rule(id, rule).unwrap();

        let disabled = runtime.set_rule_enabled(id, rule_id, false).unwrap();
        assert!(!disabled.enabled);
        runtime.delete_rule(id, rule_id).unwrap();

        assert!(runtime.slaves()[0].config.rules.is_empty());
    }

    #[test]
    fn rejects_invalid_rule_upsert() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(SlaveConfig::tcp("TCP", 1, 1502));
        let invalid = SimulationRule {
            action: RuleAction::Increment { step: -1 },
            ..sample_increment_rule()
        };

        let err = runtime.upsert_rule(id, invalid).unwrap_err();

        assert_eq!(err, "increment and decrement steps must be non-negative");
        assert!(runtime.slaves()[0].config.rules.is_empty());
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
