use crate::{behavior::BehaviorConfig, model::SlaveConfig};
use modbus_core::registers::RegisterStore;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SlaveRuntime {
    pub config: SlaveConfig,
    pub behavior: BehaviorConfig,
    pub store: RegisterStore,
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
        self.slaves.push(SlaveRuntime {
            config,
            behavior: BehaviorConfig::default(),
            store: RegisterStore::new_full_range(),
        });
        id
    }

    pub fn get_slave_mut(&mut self, id: Uuid) -> Option<&mut SlaveRuntime> {
        self.slaves.iter_mut().find(|slave| slave.config.id == id)
    }

    pub fn slave_count(&self) -> usize {
        self.slaves.len()
    }
}

#[cfg(test)]
mod tests {
    use super::SimulationRuntime;
    use crate::model::SlaveConfig;

    #[test]
    fn adds_slave_runtime() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(SlaveConfig::tcp("PLC simulator", 1, 1502));
        assert!(!id.is_nil());
        assert_eq!(runtime.slave_count(), 1);
    }
}
