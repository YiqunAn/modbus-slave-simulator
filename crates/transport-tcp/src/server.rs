use anyhow::{Result, anyhow};
use modbus_core::{
    frame::mbap::parse_mbap, functions::handle_pdu, registers::RegisterStore, types::DataArea,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::{Duration, timeout},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TcpTrafficStatus {
    Ok,
    Exception { code: u8 },
    Transport { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpTrafficEvent {
    pub unit_id: u8,
    pub function_code: u8,
    pub request: Vec<u8>,
    pub response: Vec<u8>,
    pub elapsed_ms: u64,
    pub status: TcpTrafficStatus,
}

pub type TcpTrafficCallback = Arc<dyn Fn(TcpTrafficEvent) + Send + Sync + 'static>;

pub type TcpRequestHook = Arc<
    dyn Fn(&TcpRequestContext, &mut RegisterStore) -> TcpRequestDecision + Send + Sync + 'static,
>;
pub type TcpResponseHook =
    Arc<dyn Fn(&TcpRequestContext, &mut RegisterStore, &[u8]) + Send + Sync + 'static>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpRequestContext {
    pub unit_id: u8,
    pub function_code: u8,
    pub pdu: Vec<u8>,
    pub area: Option<DataArea>,
    pub start: Option<u16>,
    pub quantity: Option<u16>,
}

impl TcpRequestContext {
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
pub struct TcpBehaviorHooks {
    pub request: Option<TcpRequestHook>,
    pub response: Option<TcpResponseHook>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TcpRequestDecision {
    Continue,
    Delay { delay_ms: u64 },
    NoResponse { message: String },
    ForceException { code: u8 },
    Disconnect { message: String },
}

pub async fn run_tcp_slave(
    bind: &str,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
) -> Result<()> {
    run_tcp_slave_with_traffic(bind, unit_id, store, stop, None).await
}

pub async fn run_tcp_slave_with_traffic(
    bind: &str,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<TcpTrafficCallback>,
) -> Result<()> {
    let listener = TcpListener::bind(bind).await?;
    serve_listener_with_behavior(
        listener,
        unit_id,
        store,
        stop,
        traffic_callback,
        TcpBehaviorHooks::default(),
    )
    .await
}

pub async fn run_tcp_slave_with_traffic_and_behavior(
    bind: &str,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<TcpTrafficCallback>,
    behavior_hooks: TcpBehaviorHooks,
) -> Result<()> {
    let listener = TcpListener::bind(bind).await?;
    serve_listener_with_behavior(
        listener,
        unit_id,
        store,
        stop,
        traffic_callback,
        behavior_hooks,
    )
    .await
}

pub async fn run_tcp_slave_with_listener_traffic_and_behavior(
    listener: std::net::TcpListener,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<TcpTrafficCallback>,
    behavior_hooks: TcpBehaviorHooks,
) -> Result<()> {
    listener.set_nonblocking(true)?;
    let listener = TcpListener::from_std(listener)?;
    serve_listener_with_behavior(
        listener,
        unit_id,
        store,
        stop,
        traffic_callback,
        behavior_hooks,
    )
    .await
}

async fn serve_listener_with_behavior(
    listener: TcpListener,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<TcpTrafficCallback>,
    behavior_hooks: TcpBehaviorHooks,
) -> Result<()> {
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let Ok(accepted) = timeout(Duration::from_millis(100), listener.accept()).await else {
            continue;
        };
        let (mut socket, _) = accepted?;
        let store = Arc::clone(&store);
        let traffic_callback = traffic_callback.clone();
        let behavior_hooks = behavior_hooks.clone();
        let stop_for_connection = Arc::clone(&stop);
        tokio::spawn(async move {
            let mut buf = [0u8; 260];
            // Skeleton framing: this assumes each read yields exactly one complete MBAP frame.
            while let Ok(n) = socket.read(&mut buf).await {
                if stop_for_connection.load(Ordering::Relaxed) {
                    break;
                }
                if n == 0 {
                    break;
                }
                let started = Instant::now();
                let request = buf[..n].to_vec();
                let Ok(frame) = parse_mbap(&buf[..n]) else {
                    break;
                };
                if frame.unit_id != unit_id {
                    continue;
                }
                let function_code = frame.pdu.first().copied().unwrap_or(0);
                let Some(request_context) = TcpRequestContext::from_pdu(frame.unit_id, &frame.pdu)
                else {
                    break;
                };
                let response_plan = {
                    let Ok(mut store) = store.lock() else {
                        break;
                    };
                    let decision = behavior_hooks
                        .request
                        .as_ref()
                        .map(|hook| hook(&request_context, &mut store))
                        .unwrap_or(TcpRequestDecision::Continue);
                    match decision {
                        TcpRequestDecision::Continue | TcpRequestDecision::Delay { .. } => {
                            let response_pdu = handle_pdu(&mut store, &frame.pdu);
                            if !is_exception_pdu(&response_pdu)
                                && let Some(hook) = &behavior_hooks.response
                            {
                                hook(&request_context, &mut store, &response_pdu);
                            }
                            TcpResponsePlan::Write {
                                response_pdu,
                                delay_ms: match decision {
                                    TcpRequestDecision::Delay { delay_ms } => Some(delay_ms),
                                    _ => None,
                                },
                            }
                        }
                        TcpRequestDecision::ForceException { code } => TcpResponsePlan::Write {
                            response_pdu: vec![function_code | 0x80, code],
                            delay_ms: None,
                        },
                        TcpRequestDecision::NoResponse { message } => {
                            TcpResponsePlan::Skip(message)
                        }
                        TcpRequestDecision::Disconnect { message } => {
                            TcpResponsePlan::Disconnect(message)
                        }
                    }
                };
                let TcpResponsePlan::Write {
                    response_pdu,
                    delay_ms,
                } = response_plan
                else {
                    let (message, disconnect) = match response_plan {
                        TcpResponsePlan::Skip(message) => (message, false),
                        TcpResponsePlan::Disconnect(message) => (message, true),
                        TcpResponsePlan::Write { .. } => unreachable!(),
                    };
                    if let Some(callback) = &traffic_callback {
                        callback(TcpTrafficEvent {
                            unit_id: frame.unit_id,
                            function_code,
                            request,
                            response: Vec::new(),
                            elapsed_ms: started.elapsed().as_millis() as u64,
                            status: TcpTrafficStatus::Transport { message },
                        });
                    }
                    if disconnect {
                        break;
                    }
                    continue;
                };
                let length = (response_pdu.len() + 1) as u16;
                let mut response = Vec::with_capacity(7 + response_pdu.len());
                response.extend_from_slice(&frame.transaction_id.to_be_bytes());
                response.extend_from_slice(&0u16.to_be_bytes());
                response.extend_from_slice(&length.to_be_bytes());
                response.push(frame.unit_id);
                response.extend_from_slice(&response_pdu);
                if let Some(delay_ms) = delay_ms
                    && !sleep_with_stop(Duration::from_millis(delay_ms), &stop_for_connection).await
                {
                    break;
                }
                if socket.write_all(&response).await.is_err() {
                    break;
                }
                if let Some(callback) = &traffic_callback {
                    callback(TcpTrafficEvent {
                        unit_id: frame.unit_id,
                        function_code,
                        request,
                        response,
                        elapsed_ms: started.elapsed().as_millis() as u64,
                        status: tcp_traffic_status(&response_pdu),
                    });
                }
            }
        });
    }
}

enum TcpResponsePlan {
    Write {
        response_pdu: Vec<u8>,
        delay_ms: Option<u64>,
    },
    Skip(String),
    Disconnect(String),
}

fn tcp_traffic_status(response_pdu: &[u8]) -> TcpTrafficStatus {
    if is_exception_pdu(response_pdu) {
        return TcpTrafficStatus::Exception {
            code: response_pdu.get(1).copied().unwrap_or(0),
        };
    }

    TcpTrafficStatus::Ok
}

fn is_exception_pdu(response_pdu: &[u8]) -> bool {
    response_pdu
        .first()
        .is_some_and(|function| function & 0x80 != 0)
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

async fn sleep_with_stop(duration: Duration, stop: &AtomicBool) -> bool {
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
        tokio::time::sleep((duration - elapsed).min(CHUNK)).await;
    }
}

pub async fn probe_tcp_bind(bind: &str) -> Result<()> {
    let listener = TcpListener::bind(bind)
        .await
        .map_err(|error| anyhow!("failed to bind {bind}: {error}"))?;
    drop(listener);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        TcpBehaviorHooks, TcpRequestDecision, TcpTrafficCallback, TcpTrafficStatus,
        serve_listener_with_behavior,
    };
    use modbus_core::registers::RegisterStore;
    use std::sync::{Arc, Mutex, atomic::AtomicBool};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        time::{Duration, timeout},
    };

    async fn send_request(addr: std::net::SocketAddr, unit_id: u8, pdu: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let mut request = Vec::with_capacity(7 + pdu.len());
        request.extend_from_slice(&1u16.to_be_bytes());
        request.extend_from_slice(&0u16.to_be_bytes());
        request.extend_from_slice(&((pdu.len() + 1) as u16).to_be_bytes());
        request.push(unit_id);
        request.extend_from_slice(pdu);
        stream.write_all(&request).await.unwrap();

        let mut response = [0u8; 260];
        let n = stream.read(&mut response).await.unwrap();
        response[..n].to_vec()
    }

    async fn send_request_with_timeout(
        addr: std::net::SocketAddr,
        unit_id: u8,
        pdu: &[u8],
    ) -> Option<Vec<u8>> {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let mut request = Vec::with_capacity(7 + pdu.len());
        request.extend_from_slice(&1u16.to_be_bytes());
        request.extend_from_slice(&0u16.to_be_bytes());
        request.extend_from_slice(&((pdu.len() + 1) as u16).to_be_bytes());
        request.push(unit_id);
        request.extend_from_slice(pdu);
        stream.write_all(&request).await.unwrap();

        let mut response = [0u8; 260];
        match timeout(Duration::from_millis(100), stream.read(&mut response)).await {
            Ok(Ok(n)) if n > 0 => Some(response[..n].to_vec()),
            _ => None,
        }
    }

    #[tokio::test]
    async fn shares_register_store_across_connections() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(serve_listener_with_behavior(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            None,
            TcpBehaviorHooks::default(),
        ));

        let write_response = send_request(addr, 1, &[0x06, 0x00, 0x02, 0x12, 0x34]).await;
        assert_eq!(
            write_response,
            vec![
                0x00, 0x01, 0x00, 0x00, 0x00, 0x06, 0x01, 0x06, 0x00, 0x02, 0x12, 0x34
            ]
        );

        let read_response = send_request(addr, 1, &[0x03, 0x00, 0x02, 0x00, 0x01]).await;
        assert_eq!(
            read_response,
            vec![
                0x00, 0x01, 0x00, 0x00, 0x00, 0x05, 0x01, 0x03, 0x02, 0x12, 0x34
            ]
        );

        server.abort();
    }

    #[tokio::test]
    async fn ignores_other_unit_ids() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(serve_listener_with_behavior(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            None,
            TcpBehaviorHooks::default(),
        ));

        let mut stream = TcpStream::connect(addr).await.unwrap();
        let mut request = Vec::new();
        request.extend_from_slice(&1u16.to_be_bytes());
        request.extend_from_slice(&0u16.to_be_bytes());
        request.extend_from_slice(&6u16.to_be_bytes());
        request.push(2);
        request.extend_from_slice(&[0x03, 0x00, 0x00, 0x00, 0x01]);
        stream.write_all(&request).await.unwrap();
        let mut response = [0u8; 260];
        let result = timeout(Duration::from_millis(100), stream.read(&mut response)).await;

        assert!(result.is_err());
        server.abort();
    }

    #[tokio::test]
    async fn reports_tcp_traffic_events() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_for_callback = Arc::clone(&events);
        let callback: TcpTrafficCallback = Arc::new(move |event| {
            events_for_callback.lock().unwrap().push(event);
        });
        let server = tokio::spawn(serve_listener_with_behavior(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            Some(callback),
            TcpBehaviorHooks::default(),
        ));

        let _ = send_request(addr, 1, &[0x03, 0x00, 0x00, 0x00, 0x01]).await;

        let events = events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].unit_id, 1);
        assert_eq!(events[0].function_code, 0x03);
        assert_eq!(events[0].status, TcpTrafficStatus::Ok);
        assert_eq!(&events[0].request[7..], &[0x03, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(&events[0].response[7..], &[0x03, 0x02, 0x00, 0x00]);

        server.abort();
    }

    #[tokio::test]
    async fn fault_hook_can_force_exception_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_for_callback = Arc::clone(&events);
        let callback: TcpTrafficCallback = Arc::new(move |event| {
            events_for_callback.lock().unwrap().push(event);
        });
        let server = tokio::spawn(serve_listener_with_behavior(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            Some(callback),
            TcpBehaviorHooks {
                request: Some(Arc::new(|_, _| TcpRequestDecision::ForceException {
                    code: 2,
                })),
                response: None,
            },
        ));

        let response = send_request(addr, 1, &[0x03, 0x00, 0x00, 0x00, 0x01]).await;

        assert_eq!(&response[7..], &[0x83, 0x02]);
        assert_eq!(
            events.lock().unwrap()[0].status,
            TcpTrafficStatus::Exception { code: 2 }
        );
        server.abort();
    }

    #[tokio::test]
    async fn fault_hook_can_drop_response_and_log_transport_status() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_for_callback = Arc::clone(&events);
        let callback: TcpTrafficCallback = Arc::new(move |event| {
            events_for_callback.lock().unwrap().push(event);
        });
        let server = tokio::spawn(serve_listener_with_behavior(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            Some(callback),
            TcpBehaviorHooks {
                request: Some(Arc::new(|_, _| TcpRequestDecision::NoResponse {
                    message: "no response".into(),
                })),
                response: None,
            },
        ));

        let response = send_request_with_timeout(addr, 1, &[0x03, 0x00, 0x00, 0x00, 0x01]).await;

        assert!(response.is_none());
        assert_eq!(
            events.lock().unwrap()[0].status,
            TcpTrafficStatus::Transport {
                message: "no response".into()
            }
        );
        server.abort();
    }

    #[tokio::test]
    async fn delay_sleep_stops_when_stop_flag_is_set() {
        let stop = Arc::new(AtomicBool::new(false));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);

        let completed = super::sleep_with_stop(Duration::from_secs(60), &stop).await;

        assert!(!completed);
    }
}
