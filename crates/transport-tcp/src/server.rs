use anyhow::Result;
use modbus_core::{frame::mbap::parse_mbap, functions::handle_pdu, registers::RegisterStore};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

pub async fn run_tcp_slave(bind: &str, store: RegisterStore) -> Result<()> {
    let listener = TcpListener::bind(bind).await?;
    loop {
        let (mut socket, _) = listener.accept().await?;
        let mut local_store = store.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 260];
            loop {
                let Ok(n) = socket.read(&mut buf).await else {
                    break;
                };
                if n == 0 {
                    break;
                }
                let Ok(frame) = parse_mbap(&buf[..n]) else {
                    break;
                };
                let response_pdu = handle_pdu(&mut local_store, &frame.pdu);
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
