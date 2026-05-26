use anyhow::{Result, anyhow};
use modbus_core::{frame::mbap::parse_mbap, functions::handle_pdu, registers::RegisterStore};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpTrafficStatus {
    Ok,
    Exception { code: u8 },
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
    serve_listener(listener, unit_id, store, stop, traffic_callback).await
}

async fn serve_listener(
    listener: TcpListener,
    unit_id: u8,
    store: Arc<Mutex<RegisterStore>>,
    stop: Arc<AtomicBool>,
    traffic_callback: Option<TcpTrafficCallback>,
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
        tokio::spawn(async move {
            let mut buf = [0u8; 260];
            // Skeleton framing: this assumes each read yields exactly one complete MBAP frame.
            while let Ok(n) = socket.read(&mut buf).await {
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
                let response_pdu = {
                    let Ok(mut store) = store.lock() else {
                        break;
                    };
                    handle_pdu(&mut store, &frame.pdu)
                };
                let length = (response_pdu.len() + 1) as u16;
                let mut response = Vec::with_capacity(7 + response_pdu.len());
                response.extend_from_slice(&frame.transaction_id.to_be_bytes());
                response.extend_from_slice(&0u16.to_be_bytes());
                response.extend_from_slice(&length.to_be_bytes());
                response.push(frame.unit_id);
                response.extend_from_slice(&response_pdu);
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

fn tcp_traffic_status(response_pdu: &[u8]) -> TcpTrafficStatus {
    if response_pdu
        .first()
        .is_some_and(|function| function & 0x80 != 0)
    {
        return TcpTrafficStatus::Exception {
            code: response_pdu.get(1).copied().unwrap_or(0),
        };
    }

    TcpTrafficStatus::Ok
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
    use super::{TcpTrafficCallback, TcpTrafficStatus, serve_listener};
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

    #[tokio::test]
    async fn shares_register_store_across_connections() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(serve_listener(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            None,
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
        let server = tokio::spawn(serve_listener(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            None,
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
        let server = tokio::spawn(serve_listener(
            listener,
            1,
            Arc::new(Mutex::new(RegisterStore::new_full_range())),
            Arc::new(AtomicBool::new(false)),
            Some(callback),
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
}
