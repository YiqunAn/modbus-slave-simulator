use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlaveConfig {
    pub id: Uuid,
    pub name: String,
    pub unit_id: u8,
    pub transport: TransportConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransportConfig {
    Tcp {
        bind: String,
        port: u16,
    },
    Rtu {
        port_name: String,
        baud_rate: u32,
        parity: String,
        data_bits: u8,
        stop_bits: u8,
    },
}

impl SlaveConfig {
    pub fn tcp(name: impl Into<String>, unit_id: u8, port: u16) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            unit_id,
            transport: TransportConfig::Tcp {
                bind: "127.0.0.1".into(),
                port,
            },
        }
    }
}
