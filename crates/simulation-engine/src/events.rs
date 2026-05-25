use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrafficEvent {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub slave_id: Uuid,
    pub unit_id: u8,
    pub function_code: u8,
    pub request_hex: String,
    pub response_hex: String,
    pub elapsed_ms: u64,
    pub status: TrafficStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TrafficStatus {
    Ok,
    Exception { code: u8 },
    TransportError { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_status_equality_includes_payloads() {
        assert_eq!(TrafficStatus::Ok, TrafficStatus::Ok);
        assert_eq!(
            TrafficStatus::Exception { code: 2 },
            TrafficStatus::Exception { code: 2 }
        );
        assert_ne!(
            TrafficStatus::Exception { code: 2 },
            TrafficStatus::Exception { code: 3 }
        );
        assert_ne!(
            TrafficStatus::TransportError {
                message: "timeout".to_string()
            },
            TrafficStatus::TransportError {
                message: "closed".to_string()
            }
        );
    }
}
