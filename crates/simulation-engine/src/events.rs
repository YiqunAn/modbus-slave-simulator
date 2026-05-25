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
    use serde_json::json;

    #[test]
    fn serializes_traffic_event_with_status_payload() {
        let event = TrafficEvent {
            id: Uuid::nil(),
            at: DateTime::<Utc>::UNIX_EPOCH,
            slave_id: Uuid::nil(),
            unit_id: 1,
            function_code: 3,
            request_hex: "010300000001".to_string(),
            response_hex: "0103021234".to_string(),
            elapsed_ms: 2,
            status: TrafficStatus::Exception { code: 2 },
        };

        let value = serde_json::to_value(event).unwrap();

        assert_eq!(value["unit_id"], json!(1));
        assert_eq!(value["function_code"], json!(3));
        assert_eq!(value["request_hex"], json!("010300000001"));
        assert_eq!(value["response_hex"], json!("0103021234"));
        assert_eq!(value["elapsed_ms"], json!(2));
        assert_eq!(value["status"], json!({ "Exception": { "code": 2 } }));
    }
}
