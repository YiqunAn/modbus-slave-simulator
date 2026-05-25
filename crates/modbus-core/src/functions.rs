use crate::{error::ModbusError, registers::RegisterStore, types::DataArea};

const REGISTER_COUNT: u32 = 65_536;
const MAX_READ_HOLDING_REGISTERS: u16 = 125;

pub fn read_holding_registers(
    store: &RegisterStore,
    start: u16,
    quantity: u16,
) -> Result<Vec<u16>, ModbusError> {
    if quantity == 0 || quantity > MAX_READ_HOLDING_REGISTERS {
        return Err(ModbusError::IllegalDataValue);
    }

    let end_exclusive = u32::from(start)
        .checked_add(u32::from(quantity))
        .ok_or(ModbusError::IllegalDataAddress)?;
    if end_exclusive > REGISTER_COUNT {
        return Err(ModbusError::IllegalDataAddress);
    }

    (0..quantity)
        .map(|offset| {
            store
                .read_register(
                    DataArea::HoldingRegisters,
                    (u32::from(start) + u32::from(offset)) as u16,
                )
                .ok_or(ModbusError::IllegalDataAddress)
        })
        .collect()
}

pub fn write_single_register(
    store: &mut RegisterStore,
    address: u16,
    value: u16,
) -> Result<(), ModbusError> {
    if store.write_register(DataArea::HoldingRegisters, address, value) {
        Ok(())
    } else {
        Err(ModbusError::IllegalDataAddress)
    }
}

#[cfg(test)]
mod tests {
    use super::{read_holding_registers, write_single_register};
    use crate::{error::ModbusError, registers::RegisterStore, types::DataArea};

    #[test]
    fn reads_multiple_holding_registers() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 1, 11));
        assert!(store.write_register(DataArea::HoldingRegisters, 2, 22));
        assert_eq!(read_holding_registers(&store, 1, 2).unwrap(), vec![11, 22]);
    }

    #[test]
    fn reads_last_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 65535, 99));
        assert_eq!(read_holding_registers(&store, 65535, 1).unwrap(), vec![99]);
    }

    #[test]
    fn rejects_holding_register_range_past_end() {
        let store = RegisterStore::new_full_range();
        assert_eq!(
            read_holding_registers(&store, 65535, 2),
            Err(ModbusError::IllegalDataAddress)
        );
    }

    #[test]
    fn rejects_zero_holding_register_quantity() {
        let store = RegisterStore::new_full_range();
        assert_eq!(
            read_holding_registers(&store, 1, 0),
            Err(ModbusError::IllegalDataValue)
        );
    }

    #[test]
    fn rejects_holding_register_quantity_above_modbus_limit() {
        let store = RegisterStore::new_full_range();
        assert_eq!(
            read_holding_registers(&store, 0, 126),
            Err(ModbusError::IllegalDataValue)
        );
    }

    #[test]
    fn writes_single_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert_eq!(write_single_register(&mut store, 9, 900), Ok(()));
        assert_eq!(
            store.read_register(DataArea::HoldingRegisters, 9),
            Some(900)
        );
    }
}
