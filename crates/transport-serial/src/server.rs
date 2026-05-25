use anyhow::Result;
use modbus_core::{
    frame::rtu::{build_rtu, parse_rtu},
    functions::handle_pdu,
    registers::RegisterStore,
};
use std::{
    io::{Read, Write},
    time::Duration,
};

pub fn handle_rtu_request(store: &mut RegisterStore, request: &[u8]) -> Result<Vec<u8>> {
    let frame = parse_rtu(request)?;
    let response_pdu = handle_pdu(store, &frame.pdu);
    Ok(build_rtu(frame.unit_id, &response_pdu))
}

fn response_for_serial_frame(store: &mut RegisterStore, request: &[u8]) -> Option<Vec<u8>> {
    handle_rtu_request(store, request).ok()
}

pub fn run_rtu_slave(port_name: &str, baud_rate: u32, mut store: RegisterStore) -> Result<()> {
    let mut port = serialport::new(port_name, baud_rate)
        .timeout(Duration::from_millis(100))
        .open()?;
    let mut buf = [0u8; 256];

    loop {
        let n = match port.read(&mut buf) {
            Ok(0) => continue,
            Ok(n) => n,
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(error) => return Err(error.into()),
        };

        // Skeleton framing: this assumes each read yields exactly one complete RTU frame.
        if let Some(response) = response_for_serial_frame(&mut store, &buf[..n]) {
            port.write_all(&response)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{handle_rtu_request, response_for_serial_frame};
    use modbus_core::{
        frame::rtu::{build_rtu, parse_rtu},
        registers::RegisterStore,
        types::DataArea,
    };

    #[test]
    fn handles_read_holding_registers_over_rtu() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 0, 0x1234);
        let request = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);

        let response = handle_rtu_request(&mut store, &request).unwrap();
        let parsed = parse_rtu(&response).unwrap();

        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x02, 0x12, 0x34]);
    }

    #[test]
    fn ignores_malformed_serial_frame_without_response() {
        let mut store = RegisterStore::new_full_range();

        let response = response_for_serial_frame(&mut store, &[0x01, 0x03, 0x00]);

        assert!(response.is_none());
    }

    #[test]
    fn preserves_store_across_serial_style_requests() {
        let mut store = RegisterStore::new_full_range();
        let write_request = build_rtu(1, &[0x06, 0x00, 0x02, 0x12, 0x34]);
        let read_request = build_rtu(1, &[0x03, 0x00, 0x02, 0x00, 0x01]);

        let write_response = handle_rtu_request(&mut store, &write_request).unwrap();
        let read_response = handle_rtu_request(&mut store, &read_request).unwrap();

        assert_eq!(parse_rtu(&write_response).unwrap().pdu, write_request[1..6]);
        assert_eq!(
            parse_rtu(&read_response).unwrap().pdu,
            vec![0x03, 0x02, 0x12, 0x34]
        );
    }
}
