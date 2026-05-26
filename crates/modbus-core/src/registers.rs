use crate::types::DataArea;

const REGISTER_COUNT: usize = 65_536;

#[derive(Debug, Clone)]
pub struct RegisterStore {
    coils: Vec<bool>,
    discrete_inputs: Vec<bool>,
    input_registers: Vec<u16>,
    holding_registers: Vec<u16>,
}

impl RegisterStore {
    pub fn new_full_range() -> Self {
        Self {
            coils: vec![false; REGISTER_COUNT],
            discrete_inputs: vec![false; REGISTER_COUNT],
            input_registers: vec![0; REGISTER_COUNT],
            holding_registers: vec![0; REGISTER_COUNT],
        }
    }

    pub fn read_bit(&self, area: DataArea, address: u16) -> Option<bool> {
        match area {
            DataArea::Coils => self.coils.get(address as usize).copied(),
            DataArea::DiscreteInputs => self.discrete_inputs.get(address as usize).copied(),
            DataArea::InputRegisters | DataArea::HoldingRegisters => None,
        }
    }

    pub fn write_bit(&mut self, area: DataArea, address: u16, value: bool) -> bool {
        match area {
            DataArea::Coils => {
                self.coils[address as usize] = value;
                true
            }
            DataArea::DiscreteInputs | DataArea::InputRegisters | DataArea::HoldingRegisters => {
                false
            }
        }
    }

    pub fn set_bit(&mut self, area: DataArea, address: u16, value: bool) -> bool {
        match area {
            DataArea::Coils => {
                self.coils[address as usize] = value;
                true
            }
            DataArea::DiscreteInputs => {
                self.discrete_inputs[address as usize] = value;
                true
            }
            DataArea::InputRegisters | DataArea::HoldingRegisters => false,
        }
    }

    pub fn read_register(&self, area: DataArea, address: u16) -> Option<u16> {
        match area {
            DataArea::InputRegisters => self.input_registers.get(address as usize).copied(),
            DataArea::HoldingRegisters => self.holding_registers.get(address as usize).copied(),
            DataArea::Coils | DataArea::DiscreteInputs => None,
        }
    }

    pub fn write_register(&mut self, area: DataArea, address: u16, value: u16) -> bool {
        match area {
            DataArea::HoldingRegisters => {
                self.holding_registers[address as usize] = value;
                true
            }
            DataArea::Coils | DataArea::DiscreteInputs | DataArea::InputRegisters => false,
        }
    }

    pub fn set_register(&mut self, area: DataArea, address: u16, value: u16) -> bool {
        match area {
            DataArea::InputRegisters => {
                self.input_registers[address as usize] = value;
                true
            }
            DataArea::HoldingRegisters => {
                self.holding_registers[address as usize] = value;
                true
            }
            DataArea::Coils | DataArea::DiscreteInputs => false,
        }
    }

    pub fn non_default_bits(&self, area: DataArea) -> Vec<(u16, bool)> {
        let values = match area {
            DataArea::Coils => &self.coils,
            DataArea::DiscreteInputs => &self.discrete_inputs,
            DataArea::InputRegisters | DataArea::HoldingRegisters => return Vec::new(),
        };

        values
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(address, value)| value.then_some((address as u16, value)))
            .collect()
    }

    pub fn non_default_registers(&self, area: DataArea) -> Vec<(u16, u16)> {
        let values = match area {
            DataArea::InputRegisters => &self.input_registers,
            DataArea::HoldingRegisters => &self.holding_registers,
            DataArea::Coils | DataArea::DiscreteInputs => return Vec::new(),
        };

        values
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(address, value)| (value != 0).then_some((address as u16, value)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::RegisterStore;
    use crate::types::DataArea;

    #[test]
    fn initializes_full_range_to_zero() {
        let store = RegisterStore::new_full_range();
        assert_eq!(
            store.read_register(DataArea::HoldingRegisters, 65535),
            Some(0)
        );
        assert_eq!(store.read_bit(DataArea::Coils, 65535), Some(false));
    }

    #[test]
    fn writes_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 7, 1234));
        assert_eq!(
            store.read_register(DataArea::HoldingRegisters, 7),
            Some(1234)
        );
    }

    #[test]
    fn presets_read_only_simulation_areas() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.set_bit(DataArea::DiscreteInputs, 4, true));
        assert!(store.set_register(DataArea::InputRegisters, 8, 4321));

        assert_eq!(store.read_bit(DataArea::DiscreteInputs, 4), Some(true));
        assert_eq!(store.read_register(DataArea::InputRegisters, 8), Some(4321));
        assert_eq!(
            store.non_default_bits(DataArea::DiscreteInputs),
            vec![(4, true)]
        );
        assert_eq!(
            store.non_default_registers(DataArea::InputRegisters),
            vec![(8, 4321)]
        );
    }
}
