use anyhow::{Result, anyhow};
use modbus_core::{
    frame::rtu::{build_rtu, parse_rtu},
    functions::handle_pdu,
    registers::RegisterStore,
    types::DataArea,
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
    Transport { message: String },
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
pub type RtuRequestHook = Arc<
    dyn Fn(&RtuRequestContext, &mut RegisterStore) -> RtuRequestDecision + Send + Sync + 'static,
>;
pub type RtuResponseHook =
    Arc<dyn Fn(&RtuRequestContext, &mut RegisterStore, &[u8]) + Send + Sync + 'static>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtuRequestContext {
    pub unit_id: u8,
    pub function_code: u8,
    pub pdu: Vec<u8>,
    pub area: Option<DataArea>,
    pub start: Option<u16>,
    pub quantity: Option<u16>,
}

impl RtuRequestContext {
    fn from_pdu(unit_id: u8, pdu: &[u8]) -> Option<Self> {
        let function_code = *pdu.first()?;
        let (area, start, quantity) = request_range(function_code, pdu);
        Some(Self {
            unit_id,
            function_code,
            pdu: pdu.to_vec(),
            area,
            start,
            quantity,
        })
    }
}

#[derive(Clone, Default)]
pub struct RtuBehaviorHooks {
    pub request: Option<RtuRequestHook>,
    pub response: Option<RtuResponseHook>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtuRequestDecision {
    Continue,
    Delay { delay_ms: u64 },
    NoResponse { message: String },
    ForceException { code: u8 },
    CorruptCrc { message: String },
}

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
    handle_rtu_request_for_unit_with_behavior(store, request, unit_id, &RtuBehaviorHooks::default())
}

pub fn handle_rtu_request_for_unit_with_behavior(
    store: &mut RegisterStore,
    request: &[u8],
    unit_id: u8,
    behavior_hooks: &RtuBehaviorHooks,
) -> Result<Option<Vec<u8>>> {
    Ok(rtu_response_plan(store, request, unit_id, behavior_hooks)?.into_response())
}

fn rtu_response_plan(
    store: &mut RegisterStore,
    request: &[u8],
    unit_id: u8,
    behavior_hooks: &RtuBehaviorHooks,
) -> Result<RtuResponsePlan> {
    let frame = parse_rtu(request)?;
    if frame.unit_id != unit_id {
        return Ok(RtuResponsePlan::Ignore);
    }
    let request_context = RtuRequestContext::from_pdu(frame.unit_id, &frame.pdu)
        .ok_or_else(|| anyhow!("empty PDU"))?;
    let function_code = request_context.function_code;
    let decision = behavior_hooks
        .request
        .as_ref()
        .map(|hook| hook(&request_context, store))
        .unwrap_or(RtuRequestDecision::Continue);

    match decision {
        RtuRequestDecision::Continue
        | RtuRequestDecision::Delay { .. }
        | RtuRequestDecision::CorruptCrc { .. } => {
            let response_pdu = handle_pdu(store, &frame.pdu);
            if !is_exception_pdu(&response_pdu)
                && let Some(hook) = &behavior_hooks.response
            {
                hook(&request_context, store, &response_pdu);
            }
            let mut response = build_rtu(frame.unit_id, &response_pdu);
            let status_override = if let RtuRequestDecision::CorruptCrc { message } = &decision {
                corrupt_crc(&mut response);
                Some(SerialTrafficStatus::Transport {
                    message: message.clone(),
                })
            } else {
                None
            };
            Ok(RtuResponsePlan::Write {
                response,
                delay_ms: match decision {
                    RtuRequestDecision::Delay { delay_ms } => Some(delay_ms),
                    _ => None,
                },
                status_override,
            })
        }
        RtuRequestDecision::ForceException { code } => Ok(RtuResponsePlan::Write {
            response: build_rtu(frame.unit_id, &[function_code | 0x80, code]),
            delay_ms: None,
            status_override: None,
        }),
        RtuRequestDecision::NoResponse { message } => Ok(RtuResponsePlan::Skip(message)),
    }
}

#[cfg(test)]
fn response_for_serial_frame(
    store: &mut RegisterStore,
    request: &[u8],
    unit_id: u8,
) -> Option<Vec<u8>> {
    handle_rtu_request_for_unit(store, request, unit_id)
        .ok()
        .flatten()
}

enum RtuResponsePlan {
    Write {
        response: Vec<u8>,
        delay_ms: Option<u64>,
        status_override: Option<SerialTrafficStatus>,
    },
    Skip(String),
    Ignore,
}

impl RtuResponsePlan {
    fn into_response(self) -> Option<Vec<u8>> {
        match self {
            Self::Write { response, .. } => Some(response),
            Self::Skip(_) | Self::Ignore => None,
        }
    }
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
    port: Box<dyn SerialPort>,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<SerialTrafficCallback>,
) -> Result<()> {
    run_rtu_slave_with_port_traffic_and_behavior(
        port,
        unit_id,
        store,
        stop,
        traffic_callback,
        RtuBehaviorHooks::default(),
    )
}

pub fn run_rtu_slave_with_port_traffic_and_behavior(
    mut port: Box<dyn SerialPort>,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<SerialTrafficCallback>,
    behavior_hooks: RtuBehaviorHooks,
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
        let response_plan = {
            let mut store = store
                .lock()
                .map_err(|_| anyhow!("register store lock poisoned"))?;
            rtu_response_plan(&mut store, &frame_buf, unit_id, &behavior_hooks).ok()
        };
        let Some(response_plan) = response_plan else {
            if frame_buf.len() > 256 {
                frame_buf.clear();
            }
            continue;
        };
        match response_plan {
            RtuResponsePlan::Write {
                response,
                delay_ms,
                status_override,
            } => {
                if let Some(delay_ms) = delay_ms
                    && !sleep_with_stop(Duration::from_millis(delay_ms), &stop)
                {
                    frame_buf.clear();
                    continue;
                }
                if let Some(callback) = &traffic_callback {
                    callback(serial_traffic_event_with_status(
                        frame_buf.clone(),
                        response.clone(),
                        started.elapsed(),
                        status_override,
                    ));
                }
                port.write_all(&response)?;
                frame_buf.clear();
            }
            RtuResponsePlan::Skip(message) => {
                if let Some(callback) = &traffic_callback {
                    callback(serial_transport_event(
                        frame_buf.clone(),
                        started.elapsed(),
                        message,
                    ));
                }
                frame_buf.clear();
            }
            RtuResponsePlan::Ignore => {
                if frame_buf.len() > 256 {
                    frame_buf.clear();
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
fn serial_traffic_event(
    request: Vec<u8>,
    response: Vec<u8>,
    elapsed: Duration,
) -> SerialTrafficEvent {
    serial_traffic_event_with_status(request, response, elapsed, None)
}

fn serial_traffic_event_with_status(
    request: Vec<u8>,
    response: Vec<u8>,
    elapsed: Duration,
    status_override: Option<SerialTrafficStatus>,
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
        status: status_override.unwrap_or(status),
    }
}

fn serial_transport_event(
    request: Vec<u8>,
    elapsed: Duration,
    message: String,
) -> SerialTrafficEvent {
    SerialTrafficEvent {
        unit_id: request.first().copied().unwrap_or(0),
        function_code: request.get(1).copied().unwrap_or(0),
        request,
        response: Vec::new(),
        elapsed_ms: elapsed.as_millis().min(u128::from(u64::MAX)) as u64,
        status: SerialTrafficStatus::Transport { message },
    }
}

fn is_exception_pdu(response_pdu: &[u8]) -> bool {
    response_pdu
        .first()
        .is_some_and(|function| function & 0x80 != 0)
}

fn corrupt_crc(response: &mut [u8]) {
    if let Some(byte) = response.last_mut() {
        *byte ^= 0xFF;
    }
}

fn request_range(function_code: u8, pdu: &[u8]) -> (Option<DataArea>, Option<u16>, Option<u16>) {
    let area = match function_code {
        0x01 | 0x05 | 0x0F => Some(DataArea::Coils),
        0x02 => Some(DataArea::DiscreteInputs),
        0x03 | 0x06 | 0x10 | 0x16 | 0x17 => Some(DataArea::HoldingRegisters),
        0x04 => Some(DataArea::InputRegisters),
        _ => None,
    };
    let (start, quantity) = match function_code {
        0x01 | 0x02 | 0x03 | 0x04 | 0x0F | 0x10 if pdu.len() >= 5 => (
            Some(u16::from_be_bytes([pdu[1], pdu[2]])),
            Some(u16::from_be_bytes([pdu[3], pdu[4]])),
        ),
        0x05 | 0x06 | 0x16 if pdu.len() >= 3 => {
            (Some(u16::from_be_bytes([pdu[1], pdu[2]])), Some(1))
        }
        0x17 if pdu.len() >= 5 => (
            Some(u16::from_be_bytes([pdu[1], pdu[2]])),
            Some(u16::from_be_bytes([pdu[3], pdu[4]])),
        ),
        _ => (None, None),
    };
    (area, start, quantity)
}

fn sleep_with_stop(duration: Duration, stop: &AtomicBool) -> bool {
    const CHUNK: Duration = Duration::from_millis(50);
    let started = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        let elapsed = started.elapsed();
        if elapsed >= duration {
            return true;
        }
        std::thread::sleep((duration - elapsed).min(CHUNK));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RtuBehaviorHooks, RtuRequestDecision, RtuSerialSettings, SerialTrafficStatus,
        handle_rtu_request, handle_rtu_request_for_unit, handle_rtu_request_for_unit_with_behavior,
        response_for_serial_frame, serial_traffic_event,
    };
    use modbus_core::{
        frame::rtu::{build_rtu, parse_rtu},
        registers::RegisterStore,
        types::DataArea,
    };
    use serialport::{DataBits, Parity, StopBits};
    use std::time::Duration;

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
    fn fault_hook_can_force_exception_response_over_rtu() {
        let mut store = RegisterStore::new_full_range();
        let request = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        let hooks = RtuBehaviorHooks {
            request: Some(std::sync::Arc::new(|_, _| {
                RtuRequestDecision::ForceException { code: 2 }
            })),
            response: None,
        };

        let response = handle_rtu_request_for_unit_with_behavior(&mut store, &request, 1, &hooks)
            .unwrap()
            .unwrap();
        let parsed = parse_rtu(&response).unwrap();

        assert_eq!(parsed.pdu, vec![0x83, 0x02]);
    }

    #[test]
    fn fault_hook_can_corrupt_response_crc_over_rtu() {
        let mut store = RegisterStore::new_full_range();
        let request = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        let hooks = RtuBehaviorHooks {
            request: Some(std::sync::Arc::new(|_, _| RtuRequestDecision::CorruptCrc {
                message: "corrupt crc".into(),
            })),
            response: None,
        };

        let response = handle_rtu_request_for_unit_with_behavior(&mut store, &request, 1, &hooks)
            .unwrap()
            .unwrap();

        assert!(parse_rtu(&response).is_err());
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

    #[test]
    fn delay_sleep_stops_when_stop_flag_is_set() {
        let stop = std::sync::atomic::AtomicBool::new(true);

        let completed = super::sleep_with_stop(Duration::from_secs(60), &stop);

        assert!(!completed);
    }
}
