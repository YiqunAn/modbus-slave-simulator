use anyhow::Result;
use modbus_core::{frame::mbap::parse_mbap, functions::handle_pdu, registers::RegisterStore};
use std::sync::Arc;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
};

pub async fn run_tcp_slave(bind: &str, store: RegisterStore) -> Result<()> {
    let listener = TcpListener::bind(bind).await?;
    serve_listener(listener, store).await
}

async fn serve_listener(listener: TcpListener, store: RegisterStore) -> Result<()> {
    let store = Arc::new(Mutex::new(store));
    loop {
        let (mut socket, _) = listener.accept().await?;
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            let mut buf = [0u8; 260];
            // Skeleton framing: this assumes each read yields exactly one complete MBAP frame.
            while let Ok(n) = socket.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let Ok(frame) = parse_mbap(&buf[..n]) else {
                    break;
                };
                let response_pdu = {
                    let mut store = store.lock().await;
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
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::serve_listener;
    use modbus_core::registers::RegisterStore;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    async fn send_request(addr: std::net::SocketAddr, pdu: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let mut request = Vec::with_capacity(7 + pdu.len());
        request.extend_from_slice(&1u16.to_be_bytes());
        request.extend_from_slice(&0u16.to_be_bytes());
        request.extend_from_slice(&((pdu.len() + 1) as u16).to_be_bytes());
        request.push(1);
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
        let server = tokio::spawn(serve_listener(listener, RegisterStore::new_full_range()));

        let write_response = send_request(addr, &[0x06, 0x00, 0x02, 0x12, 0x34]).await;
        assert_eq!(
            write_response,
            vec![
                0x00, 0x01, 0x00, 0x00, 0x00, 0x06, 0x01, 0x06, 0x00, 0x02, 0x12, 0x34
            ]
        );

        let read_response = send_request(addr, &[0x03, 0x00, 0x02, 0x00, 0x01]).await;
        assert_eq!(
            read_response,
            vec![
                0x00, 0x01, 0x00, 0x00, 0x00, 0x05, 0x01, 0x03, 0x02, 0x12, 0x34
            ]
        );

        server.abort();
    }
}
