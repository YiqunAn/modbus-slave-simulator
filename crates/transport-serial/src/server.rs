use anyhow::{Result, anyhow};
use modbus_core::{
    frame::rtu::{build_rtu, parse_rtu},
    functions::handle_pdu,
    registers::RegisterStore,
};
use serialport::{DataBits, Parity, SerialPort, StopBits};
use std::{
    io::{Read, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerialTrafficStatus {
    Ok,
    Exception { code: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialTrafficEvent {
    pub unit_id: u8,
    pub function_code: u8,
    pub request: Vec<u8>,
    pub response: Vec<u8>,
    pub elapsed_ms: u64,
    pub status: SerialTrafficStatus,
}

pub type SerialTrafficCallback = Arc<dyn Fn(SerialTrafficEvent) + Send + Sync + 'static>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtuSerialSettings {
    pub port_name: String,
    pub baud_rate: u32,
    pub parity: Parity,
    pub data_bits: DataBits,
    pub stop_bits: StopBits,
}

impl RtuSerialSettings {
    pub fn new(
        port_name: impl Into<String>,
        baud_rate: u32,
        parity: impl AsRef<str>,
        data_bits: u8,
        stop_bits: u8,
    ) -> Result<Self> {
        Ok(Self {
            port_name: port_name.into(),
            baud_rate,
            parity: parse_parity(parity.as_ref())?,
            data_bits: parse_data_bits(data_bits)?,
            stop_bits: parse_stop_bits(stop_bits)?,
        })
    }
}

fn parse_parity(parity: &str) -> Result<Parity> {
    match parity.to_ascii_lowercase().as_str() {
        "none" => Ok(Parity::None),
        "odd" => Ok(Parity::Odd),
        "even" => Ok(Parity::Even),
        value => anyhow::bail!("unsupported parity {value}"),
    }
}

fn parse_data_bits(data_bits: u8) -> Result<DataBits> {
    match data_bits {
        7 => Ok(DataBits::Seven),
        8 => Ok(DataBits::Eight),
        value => anyhow::bail!("unsupported data bits {value}"),
    }
}

fn parse_stop_bits(stop_bits: u8) -> Result<StopBits> {
    match stop_bits {
        1 => Ok(StopBits::One),
        2 => Ok(StopBits::Two),
        value => anyhow::bail!("unsupported stop bits {value}"),
    }
}

pub fn handle_rtu_request(store: &mut RegisterStore, request: &[u8]) -> Result<Vec<u8>> {
    let frame = parse_rtu(request)?;
    let response_pdu = handle_pdu(store, &frame.pdu);
    Ok(build_rtu(frame.unit_id, &response_pdu))
}

pub fn handle_rtu_request_for_unit(
    store: &mut RegisterStore,
    request: &[u8],
    unit_id: u8,
) -> Result<Option<Vec<u8>>> {
    let frame = parse_rtu(request)?;
    if frame.unit_id != unit_id {
        return Ok(None);
    }
    let response_pdu = handle_pdu(store, &frame.pdu);
    Ok(Some(build_rtu(frame.unit_id, &response_pdu)))
}

fn response_for_serial_frame(
    store: &mut RegisterStore,
    request: &[u8],
    unit_id: u8,
) -> Option<Vec<u8>> {
    handle_rtu_request_for_unit(store, request, unit_id)
        .ok()
        .flatten()
}

pub fn open_rtu_port(settings: &RtuSerialSettings) -> Result<Box<dyn SerialPort>> {
    serialport::new(&settings.port_name, settings.baud_rate)
        .parity(settings.parity)
        .data_bits(settings.data_bits)
        .stop_bits(settings.stop_bits)
        .timeout(Duration::from_millis(100))
        .open()
        .map_err(Into::into)
}

pub fn run_rtu_slave(
    settings: RtuSerialSettings,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
) -> Result<()> {
    let port = open_rtu_port(&settings)?;
    run_rtu_slave_with_port(port, unit_id, store, stop)
}

pub fn run_rtu_slave_with_port(
    port: Box<dyn SerialPort>,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
) -> Result<()> {
    run_rtu_slave_with_port_and_traffic(port, unit_id, store, stop, None)
}

pub fn run_rtu_slave_with_port_and_traffic(
    mut port: Box<dyn SerialPort>,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<SerialTrafficCallback>,
) -> Result<()> {
    let mut buf = [0u8; 256];
    let mut frame_buf = Vec::with_capacity(256);

    while !stop.load(Ordering::Relaxed) {
        let n = match port.read(&mut buf) {
            Ok(0) => continue,
            Ok(n) => n,
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(error) => return Err(error.into()),
        };

        frame_buf.extend_from_slice(&buf[..n]);
        let started = Instant::now();
        let response = {
            let mut store = store
                .lock()
                .map_err(|_| anyhow!("register store lock poisoned"))?;
            response_for_serial_frame(&mut store, &frame_buf, unit_id)
        };
        if let Some(response) = response {
            if let Some(callback) = &traffic_callback {
                callback(serial_traffic_event(
                    frame_buf.clone(),
                    response.clone(),
                    started.elapsed(),
                ));
            }
            port.write_all(&response)?;
            frame_buf.clear();
        } else if frame_buf.len() > 256 {
            frame_buf.clear();
        }
    }

    Ok(())
}

fn serial_traffic_event(
    request: Vec<u8>,
    response: Vec<u8>,
    elapsed: Duration,
) -> SerialTrafficEvent {
    let status = if response
        .get(1)
        .copied()
        .is_some_and(|function| function & 0x80 != 0)
    {
        SerialTrafficStatus::Exception {
            code: response.get(2).copied().unwrap_or(0),
        }
    } else {
        SerialTrafficStatus::Ok
    };

    SerialTrafficEvent {
        unit_id: request.first().copied().unwrap_or(0),
        function_code: request.get(1).copied().unwrap_or(0),
        request,
        response,
        elapsed_ms: elapsed.as_millis().min(u128::from(u64::MAX)) as u64,
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RtuSerialSettings, SerialTrafficStatus, handle_rtu_request, handle_rtu_request_for_unit,
        response_for_serial_frame, serial_traffic_event,
    };
    use modbus_core::{
        frame::rtu::{build_rtu, parse_rtu},
        registers::RegisterStore,
        types::DataArea,
    };
    use serialport::{DataBits, Parity, StopBits};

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
    fn responds_to_pump_manual_read_query_with_complete_rtu_frame() {
        let mut store = RegisterStore::new_full_range();
        let request = [0x01, 0x03, 0x00, 0x00, 0x00, 0x02, 0xC4, 0x0B];

        let response = handle_rtu_request(&mut store, &request).unwrap();
        let parsed = parse_rtu(&response).unwrap();

        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x04, 0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn ignores_malformed_serial_frame_without_response() {
        let mut store = RegisterStore::new_full_range();

        let response = response_for_serial_frame(&mut store, &[0x01, 0x03, 0x00], 1);

        assert!(response.is_none());
    }

    #[test]
    fn ignores_rtu_frames_for_other_unit_ids() {
        let mut store = RegisterStore::new_full_range();
        let request = build_rtu(2, &[0x03, 0x00, 0x00, 0x00, 0x01]);

        let response = handle_rtu_request_for_unit(&mut store, &request, 1).unwrap();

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

    #[test]
    fn serial_traffic_event_marks_exception_responses() {
        let event = serial_traffic_event(
            vec![0x01, 0x10, 0x00, 0x00],
            vec![0x01, 0x90, 0x02, 0xCD, 0xC1],
            std::time::Duration::from_millis(7),
        );

        assert_eq!(event.unit_id, 1);
        assert_eq!(event.function_code, 0x10);
        assert_eq!(event.status, SerialTrafficStatus::Exception { code: 2 });
        assert_eq!(event.elapsed_ms, 7);
    }

    #[test]
    fn maps_serial_settings_to_serialport_types() {
        let settings = RtuSerialSettings::new("COM5", 115200, "Even", 7, 2).unwrap();

        assert_eq!(settings.port_name, "COM5");
        assert_eq!(settings.baud_rate, 115200);
        assert_eq!(settings.parity, Parity::Even);
        assert_eq!(settings.data_bits, DataBits::Seven);
        assert_eq!(settings.stop_bits, StopBits::Two);
    }
}
