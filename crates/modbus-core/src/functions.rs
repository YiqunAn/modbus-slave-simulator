use crate::{error::ModbusError, registers::RegisterStore, types::DataArea};

const REGISTER_COUNT: u32 = 65_536;
const MAX_READ_BITS: u16 = 2_000;
const MAX_READ_REGISTERS: u16 = 125;
const MAX_WRITE_MULTIPLE_COILS: u16 = 1_968;
const MAX_WRITE_MULTIPLE_REGISTERS: u16 = 123;
const MAX_READ_WRITE_MULTIPLE_WRITE_REGISTERS: u16 = 121;

pub fn read_holding_registers(
    store: &RegisterStore,
    start: u16,
    quantity: u16,
) -> Result<Vec<u16>, ModbusError> {
    read_registers(store, DataArea::HoldingRegisters, start, quantity)
}

pub fn read_input_registers(
    store: &RegisterStore,
    start: u16,
    quantity: u16,
) -> Result<Vec<u16>, ModbusError> {
    read_registers(store, DataArea::InputRegisters, start, quantity)
}

fn read_registers(
    store: &RegisterStore,
    area: DataArea,
    start: u16,
    quantity: u16,
) -> Result<Vec<u16>, ModbusError> {
    validate_range(start, quantity, MAX_READ_REGISTERS)?;

    (0..quantity)
        .map(|offset| {
            store
                .read_register(area, (u32::from(start) + u32::from(offset)) as u16)
                .ok_or(ModbusError::IllegalDataAddress)
        })
        .collect()
}

fn read_bits(
    store: &RegisterStore,
    area: DataArea,
    start: u16,
    quantity: u16,
) -> Result<Vec<bool>, ModbusError> {
    validate_range(start, quantity, MAX_READ_BITS)?;

    (0..quantity)
        .map(|offset| {
            store
                .read_bit(area, (u32::from(start) + u32::from(offset)) as u16)
                .ok_or(ModbusError::IllegalDataAddress)
        })
        .collect()
}

fn validate_range(start: u16, quantity: u16, max_quantity: u16) -> Result<(), ModbusError> {
    if quantity == 0 || quantity > max_quantity {
        return Err(ModbusError::IllegalDataValue);
    }

    let end_exclusive = u32::from(start)
        .checked_add(u32::from(quantity))
        .ok_or(ModbusError::IllegalDataAddress)?;
    if end_exclusive > REGISTER_COUNT {
        return Err(ModbusError::IllegalDataAddress);
    }

    Ok(())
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

fn write_single_coil(
    store: &mut RegisterStore,
    address: u16,
    value: u16,
) -> Result<(), ModbusError> {
    let value = match value {
        0x0000 => false,
        0xFF00 => true,
        _ => return Err(ModbusError::IllegalDataValue),
    };

    if store.write_bit(DataArea::Coils, address, value) {
        Ok(())
    } else {
        Err(ModbusError::IllegalDataAddress)
    }
}

fn write_multiple_coils(
    store: &mut RegisterStore,
    start: u16,
    quantity: u16,
    values: &[u8],
) -> Result<(), ModbusError> {
    validate_range(start, quantity, MAX_WRITE_MULTIPLE_COILS)?;
    let expected_byte_count = usize::from(quantity.div_ceil(8));
    if values.len() != expected_byte_count {
        return Err(ModbusError::IllegalDataValue);
    }

    for offset in 0..quantity {
        let byte = values[usize::from(offset / 8)];
        let value = byte & (1 << (offset % 8)) != 0;
        if !store.write_bit(
            DataArea::Coils,
            (u32::from(start) + u32::from(offset)) as u16,
            value,
        ) {
            return Err(ModbusError::IllegalDataAddress);
        }
    }

    Ok(())
}

pub fn write_multiple_registers(
    store: &mut RegisterStore,
    start: u16,
    values: &[u16],
) -> Result<(), ModbusError> {
    write_holding_registers(store, start, values, MAX_WRITE_MULTIPLE_REGISTERS)
}

fn write_holding_registers(
    store: &mut RegisterStore,
    start: u16,
    values: &[u16],
    max_quantity: u16,
) -> Result<(), ModbusError> {
    let quantity = u16::try_from(values.len()).map_err(|_| ModbusError::IllegalDataValue)?;
    validate_range(start, quantity, max_quantity)?;

    for (offset, value) in values.iter().copied().enumerate() {
        if !store.write_register(DataArea::HoldingRegisters, start + offset as u16, value) {
            return Err(ModbusError::IllegalDataAddress);
        }
    }

    Ok(())
}

fn mask_write_register(
    store: &mut RegisterStore,
    address: u16,
    and_mask: u16,
    or_mask: u16,
) -> Result<(), ModbusError> {
    let current = store
        .read_register(DataArea::HoldingRegisters, address)
        .ok_or(ModbusError::IllegalDataAddress)?;
    let value = (current & and_mask) | (or_mask & !and_mask);
    write_single_register(store, address, value)
}

pub fn handle_pdu(store: &mut RegisterStore, pdu: &[u8]) -> Vec<u8> {
    match pdu.first().copied() {
        None => malformed_response(0),
        Some(0x01) => read_bits_pdu(store, pdu, DataArea::Coils),
        Some(0x02) => read_bits_pdu(store, pdu, DataArea::DiscreteInputs),
        Some(0x03) => {
            if pdu.len() != 5 {
                return malformed_response(0x03);
            }
            let start = u16::from_be_bytes([pdu[1], pdu[2]]);
            let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
            read_registers_response(0x03, read_holding_registers(store, start, quantity))
        }
        Some(0x04) => {
            if pdu.len() != 5 {
                return malformed_response(0x04);
            }
            let start = u16::from_be_bytes([pdu[1], pdu[2]]);
            let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
            read_registers_response(0x04, read_input_registers(store, start, quantity))
        }
        Some(0x05) => {
            if pdu.len() != 5 {
                return malformed_response(0x05);
            }
            let address = u16::from_be_bytes([pdu[1], pdu[2]]);
            let value = u16::from_be_bytes([pdu[3], pdu[4]]);
            match write_single_coil(store, address, value) {
                Ok(()) => pdu[..5].to_vec(),
                Err(error) => exception_response(0x05, error),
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
        Some(0x0F) => write_multiple_coils_pdu(store, pdu),
        Some(0x10) => write_multiple_registers_pdu(store, pdu),
        Some(0x11) => {
            let server_id = b"Open Modbus Slave";
            let mut response = Vec::with_capacity(server_id.len() + 3);
            response.push(0x11);
            response.push((server_id.len() + 1) as u8);
            response.push(0xFF);
            response.extend_from_slice(server_id);
            response
        }
        Some(0x16) => {
            if pdu.len() != 7 {
                return malformed_response(0x16);
            }
            let address = u16::from_be_bytes([pdu[1], pdu[2]]);
            let and_mask = u16::from_be_bytes([pdu[3], pdu[4]]);
            let or_mask = u16::from_be_bytes([pdu[5], pdu[6]]);
            match mask_write_register(store, address, and_mask, or_mask) {
                Ok(()) => pdu[..7].to_vec(),
                Err(error) => exception_response(0x16, error),
            }
        }
        Some(0x17) => read_write_multiple_registers_pdu(store, pdu),
        Some(function) => exception_response(function, ModbusError::UnsupportedFunction(function)),
    }
}

fn read_bits_pdu(store: &RegisterStore, pdu: &[u8], area: DataArea) -> Vec<u8> {
    let function = pdu[0];
    if pdu.len() != 5 {
        return malformed_response(function);
    }
    let start = u16::from_be_bytes([pdu[1], pdu[2]]);
    let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
    match read_bits(store, area, start, quantity) {
        Ok(values) => {
            let packed = pack_bits(&values);
            let mut response = Vec::with_capacity(2 + packed.len());
            response.push(function);
            response.push(packed.len() as u8);
            response.extend_from_slice(&packed);
            response
        }
        Err(error) => exception_response(function, error),
    }
}

fn pack_bits(values: &[bool]) -> Vec<u8> {
    let mut bytes = vec![0; values.len().div_ceil(8)];
    for (index, value) in values.iter().copied().enumerate() {
        if value {
            bytes[index / 8] |= 1 << (index % 8);
        }
    }
    bytes
}

fn read_registers_response(function: u8, values: Result<Vec<u16>, ModbusError>) -> Vec<u8> {
    match values {
        Ok(values) => {
            let mut response = Vec::with_capacity(2 + values.len() * 2);
            response.push(function);
            response.push((values.len() * 2) as u8);
            for value in values {
                response.extend_from_slice(&value.to_be_bytes());
            }
            response
        }
        Err(error) => exception_response(function, error),
    }
}

fn write_multiple_coils_pdu(store: &mut RegisterStore, pdu: &[u8]) -> Vec<u8> {
    if pdu.len() < 6 {
        return malformed_response(0x0F);
    }
    let start = u16::from_be_bytes([pdu[1], pdu[2]]);
    let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
    let byte_count = usize::from(pdu[5]);
    if pdu.len() != 6 + byte_count {
        return malformed_response(0x0F);
    }

    match write_multiple_coils(store, start, quantity, &pdu[6..]) {
        Ok(()) => vec![0x0F, pdu[1], pdu[2], pdu[3], pdu[4]],
        Err(error) => exception_response(0x0F, error),
    }
}

fn write_multiple_registers_pdu(store: &mut RegisterStore, pdu: &[u8]) -> Vec<u8> {
    if pdu.len() < 6 {
        return malformed_response(0x10);
    }
    let start = u16::from_be_bytes([pdu[1], pdu[2]]);
    let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
    let byte_count = usize::from(pdu[5]);
    if pdu.len() != 6 + byte_count || byte_count != usize::from(quantity) * 2 {
        return malformed_response(0x10);
    }

    let values = parse_register_values(&pdu[6..]);
    match write_multiple_registers(store, start, &values) {
        Ok(()) => vec![0x10, pdu[1], pdu[2], pdu[3], pdu[4]],
        Err(error) => exception_response(0x10, error),
    }
}

fn read_write_multiple_registers_pdu(store: &mut RegisterStore, pdu: &[u8]) -> Vec<u8> {
    if pdu.len() < 10 {
        return malformed_response(0x17);
    }
    let read_start = u16::from_be_bytes([pdu[1], pdu[2]]);
    let read_quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
    let write_start = u16::from_be_bytes([pdu[5], pdu[6]]);
    let write_quantity = u16::from_be_bytes([pdu[7], pdu[8]]);
    let byte_count = usize::from(pdu[9]);
    if pdu.len() != 10 + byte_count || byte_count != usize::from(write_quantity) * 2 {
        return malformed_response(0x17);
    }
    if write_quantity > MAX_READ_WRITE_MULTIPLE_WRITE_REGISTERS {
        return exception_response(0x17, ModbusError::IllegalDataValue);
    }

    let values = parse_register_values(&pdu[10..]);
    match write_holding_registers(
        store,
        write_start,
        &values,
        MAX_READ_WRITE_MULTIPLE_WRITE_REGISTERS,
    )
    .and_then(|()| read_holding_registers(store, read_start, read_quantity))
    {
        Ok(values) => read_registers_response(0x17, Ok(values)),
        Err(error) => exception_response(0x17, error),
    }
}

fn parse_register_values(bytes: &[u8]) -> Vec<u16> {
    bytes
        .chunks_exact(2)
        .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
        .collect()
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
        let response = handle_pdu(&mut store, &[0x7F]);
        assert_eq!(response, vec![0xFF, 0x01]);
    }

    #[test]
    fn handles_read_coils_pdu() {
        let mut store = RegisterStore::new_full_range();
        store.write_bit(DataArea::Coils, 0, true);
        store.write_bit(DataArea::Coils, 7, true);
        store.write_bit(DataArea::Coils, 8, true);

        let response = handle_pdu(&mut store, &[0x01, 0x00, 0x00, 0x00, 0x09]);

        assert_eq!(response, vec![0x01, 0x02, 0x81, 0x01]);
    }

    #[test]
    fn handles_read_discrete_inputs_pdu() {
        let mut store = RegisterStore::new_full_range();

        let response = handle_pdu(&mut store, &[0x02, 0x00, 0x00, 0x00, 0x08]);

        assert_eq!(response, vec![0x02, 0x01, 0x00]);
    }

    #[test]
    fn handles_write_single_coil_pdu() {
        let mut store = RegisterStore::new_full_range();

        let response = handle_pdu(&mut store, &[0x05, 0x00, 0x03, 0xFF, 0x00]);

        assert_eq!(response, vec![0x05, 0x00, 0x03, 0xFF, 0x00]);
        assert_eq!(
            handle_pdu(&mut store, &[0x01, 0x00, 0x03, 0x00, 0x01]),
            vec![0x01, 0x01, 0x01],
        );
    }

    #[test]
    fn handles_write_multiple_coils_pdu() {
        let mut store = RegisterStore::new_full_range();

        let response = handle_pdu(
            &mut store,
            &[0x0F, 0x00, 0x00, 0x00, 0x0A, 0x02, 0x55, 0x03],
        );

        assert_eq!(response, vec![0x0F, 0x00, 0x00, 0x00, 0x0A]);
        assert_eq!(
            handle_pdu(&mut store, &[0x01, 0x00, 0x00, 0x00, 0x0A]),
            vec![0x01, 0x02, 0x55, 0x03],
        );
    }

    #[test]
    fn handles_mask_write_register_pdu() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 2, 0xFFFF);

        let response = handle_pdu(&mut store, &[0x16, 0x00, 0x02, 0xFF, 0x00, 0x00, 0xAA]);

        assert_eq!(response, vec![0x16, 0x00, 0x02, 0xFF, 0x00, 0x00, 0xAA]);
        assert_eq!(
            handle_pdu(&mut store, &[0x03, 0x00, 0x02, 0x00, 0x01]),
            vec![0x03, 0x02, 0xFF, 0xAA],
        );
    }

    #[test]
    fn handles_read_write_multiple_registers_pdu() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 0, 0x1111);

        let response = handle_pdu(
            &mut store,
            &[
                0x17, 0x00, 0x00, 0x00, 0x02, 0x00, 0x04, 0x00, 0x02, 0x04, 0xAA, 0xAA, 0x55, 0x55,
            ],
        );

        assert_eq!(response, vec![0x17, 0x04, 0x11, 0x11, 0x00, 0x00]);
        assert_eq!(
            handle_pdu(&mut store, &[0x03, 0x00, 0x04, 0x00, 0x02]),
            vec![0x03, 0x04, 0xAA, 0xAA, 0x55, 0x55],
        );
    }

    #[test]
    fn handles_read_input_registers_pdu() {
        let mut store = RegisterStore::new_full_range();

        let response = handle_pdu(&mut store, &[0x04, 0x00, 0x00, 0x00, 0x02]);

        assert_eq!(response, vec![0x04, 0x04, 0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn handles_write_multiple_registers_pdu() {
        let mut store = RegisterStore::new_full_range();

        let response = handle_pdu(
            &mut store,
            &[
                0x10, 0x00, 0x00, 0x00, 0x07, 0x0E, 0x00, 0x03, 0x00, 0x01, 0x00, 0x0A, 0x00, 0x00,
                0x00, 0x2A, 0x00, 0x01, 0x00, 0x00,
            ],
        );

        assert_eq!(response, vec![0x10, 0x00, 0x00, 0x00, 0x07]);
        assert_eq!(
            handle_pdu(&mut store, &[0x03, 0x00, 0x00, 0x00, 0x07]),
            vec![
                0x03, 0x0E, 0x00, 0x03, 0x00, 0x01, 0x00, 0x0A, 0x00, 0x00, 0x00, 0x2A, 0x00, 0x01,
                0x00, 0x00,
            ],
        );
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
