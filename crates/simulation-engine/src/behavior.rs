use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BehaviorConfig {
    pub response_delay_ms: u64,
    pub force_timeout: bool,
    pub force_disconnect: bool,
    pub forced_exception_code: Option<u8>,
}

impl BehaviorConfig {
    pub fn response_delay(&self) -> Duration {
        Duration::from_millis(self.response_delay_ms)
    }
}
