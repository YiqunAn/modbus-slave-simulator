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

pub fn handle_pdu(store: &mut RegisterStore, pdu: &[u8]) -> Vec<u8> {
    match pdu.first().copied() {
        None => malformed_response(0),
        Some(0x03) => {
            if pdu.len() != 5 {
                return malformed_response(0x03);
            }
            let start = u16::from_be_bytes([pdu[1], pdu[2]]);
            let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
            match read_holding_registers(store, start, quantity) {
                Ok(values) => {
                    let mut response = Vec::with_capacity(2 + values.len() * 2);
                    response.push(0x03);
                    response.push((values.len() * 2) as u8);
                    for value in values {
                        response.extend_from_slice(&value.to_be_bytes());
                    }
                    response
                }
                Err(error) => exception_response(0x03, error),
            }
        }
        Some(0x06) => {
            if pdu.len() != 5 {
                return malformed_response(0x06);
            }
            let address = u16::from_be_bytes([pdu[1], pdu[2]]);
            let value = u16::from_be_bytes([pdu[3], pdu[4]]);
            match write_single_register(store, address, value) {
                Ok(()) => pdu[..5].to_vec(),
                Err(error) => exception_response(0x06, error),
            }
        }
        Some(0x08) => pdu.to_vec(),
        Some(0x0B) => vec![0x0B, 0x00, 0x00, 0x00, 0x00],
        Some(0x11) => {
            let server_id = b"Open Modbus Slave";
            let mut response = Vec::with_capacity(server_id.len() + 3);
            response.push(0x11);
            response.push((server_id.len() + 1) as u8);
            response.push(0xFF);
            response.extend_from_slice(server_id);
            response
        }
        Some(function) => exception_response(function, ModbusError::UnsupportedFunction(function)),
    }
}

fn malformed_response(function: u8) -> Vec<u8> {
    exception_response(
        function,
        ModbusError::MalformedFrame("malformed PDU".into()),
    )
}

fn exception_response(function: u8, error: ModbusError) -> Vec<u8> {
    let code = match error {
        ModbusError::UnsupportedFunction(_) => 0x01,
        ModbusError::IllegalDataAddress => 0x02,
        ModbusError::IllegalDataValue => 0x03,
        ModbusError::MalformedFrame(_) | ModbusError::CrcMismatch => 0x04,
    };
    vec![function | 0x80, code]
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

#[cfg(test)]
mod pdu_tests {
    use super::handle_pdu;
    use crate::{registers::RegisterStore, types::DataArea};

    #[test]
    fn handles_read_holding_registers_pdu() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 0, 0x1234);
        let response = handle_pdu(&mut store, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(response, vec![0x03, 0x02, 0x12, 0x34]);
    }

    #[test]
    fn maps_read_holding_registers_illegal_quantity_to_exception() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x03, 0x00, 0x00, 0x00, 0x7E]);
        assert_eq!(response, vec![0x83, 0x03]);
    }

    #[test]
    fn maps_unsupported_short_function_to_illegal_function() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x10]);
        assert_eq!(response, vec![0x90, 0x01]);
    }

    #[test]
    fn returns_exception_for_unknown_function() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x7F, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(response, vec![0xFF, 0x01]);
    }

    #[test]
    fn returns_report_server_id() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x11]);
        assert_eq!(
            response,
            [&[0x11, 0x12, 0xFF], "Open Modbus Slave".as_bytes(),].concat()
        );
    }

    #[test]
    fn echoes_diagnostics_pdu() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x08, 0x00, 0x00, 0x12, 0x34]);
        assert_eq!(response, vec![0x08, 0x00, 0x00, 0x12, 0x34]);
    }

    #[test]
    fn returns_comm_event_counter() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x0B]);
        assert_eq!(response, vec![0x0B, 0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn maps_overlong_read_holding_registers_to_server_failure() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x03, 0x00, 0x00, 0x00, 0x01, 0x00]);
        assert_eq!(response, vec![0x83, 0x04]);
    }

    #[test]
    fn maps_overlong_write_single_register_to_server_failure() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[0x06, 0x00, 0x00, 0x12, 0x34, 0x00]);
        assert_eq!(response, vec![0x86, 0x04]);
    }

    #[test]
    fn maps_empty_pdu_to_server_failure() {
        let mut store = RegisterStore::new_full_range();
        let response = handle_pdu(&mut store, &[]);
        assert_eq!(response, vec![0x80, 0x04]);
    }
}
