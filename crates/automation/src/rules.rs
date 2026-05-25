use modbus_core::{registers::RegisterStore, types::DataArea};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Rule {
    IncrementHoldingRegister { address: u16, step: u16 },
}

pub fn apply_rule(store: &mut RegisterStore, rule: &Rule) {
    match rule {
        Rule::IncrementHoldingRegister { address, step } => {
            let current = store
                .read_register(DataArea::HoldingRegisters, *address)
                .unwrap_or(0);
            let next = current.wrapping_add(*step);
            store.write_register(DataArea::HoldingRegisters, *address, next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Rule, apply_rule};
    use modbus_core::{registers::RegisterStore, types::DataArea};

    #[test]
    fn increments_holding_register() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 3, 10);

        apply_rule(
            &mut store,
            &Rule::IncrementHoldingRegister {
                address: 3,
                step: 2,
            },
        );

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 3), Some(12));
    }

    #[test]
    fn wraps_holding_register_increment() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 4, u16::MAX);

        apply_rule(
            &mut store,
            &Rule::IncrementHoldingRegister {
                address: 4,
                step: 1,
            },
        );

        assert_eq!(store.read_register(DataArea::HoldingRegisters, 4), Some(0));
    }
}
