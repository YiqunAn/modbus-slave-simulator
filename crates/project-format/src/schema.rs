use serde::{Deserialize, Serialize};
use simulation_engine::model::SlaveConfig;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    pub schema_version: u32,
    pub name: String,
    pub slaves: Vec<SlaveConfig>,
}

impl ProjectFile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            name: name.into(),
            slaves: Vec::new(),
        }
    }
}
