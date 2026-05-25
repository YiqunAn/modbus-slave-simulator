use crate::{registers::RegisterStore, types::DataArea};

pub fn read_holding_registers(store: &RegisterStore, start: u16, quantity: u16) -> Vec<u16> {
    (0..quantity)
        .filter_map(|offset| store.read_register(DataArea::HoldingRegisters, start + offset))
        .collect()
}

pub fn write_single_register(store: &mut RegisterStore, address: u16, value: u16) -> bool {
    store.write_register(DataArea::HoldingRegisters, address, value)
}

#[cfg(test)]
mod tests {
    use super::{read_holding_registers, write_single_register};
    use crate::{registers::RegisterStore, types::DataArea};

    #[test]
    fn reads_multiple_holding_registers() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 1, 11));
        assert!(store.write_register(DataArea::HoldingRegisters, 2, 22));
        assert_eq!(read_holding_registers(&store, 1, 2), vec![11, 22]);
    }

    #[test]
    fn writes_single_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert!(write_single_register(&mut store, 9, 900));
        assert_eq!(
            store.read_register(DataArea::HoldingRegisters, 9),
            Some(900)
        );
    }
}
