use crate::rules::SimulationRule;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlaveConfig {
    pub id: Uuid,
    pub name: String,
    pub unit_id: u8,
    pub transport: TransportConfig,
    #[serde(default)]
    pub initial_values: InitialValues,
    #[serde(default)]
    pub rules: Vec<SimulationRule>,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct InitialValues {
    #[serde(default)]
    pub coils: Vec<BitValue>,
    #[serde(default)]
    pub discrete_inputs: Vec<BitValue>,
    #[serde(default)]
    pub input_registers: Vec<RegisterValue>,
    #[serde(default)]
    pub holding_registers: Vec<RegisterValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BitValue {
    pub address: u16,
    pub value: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegisterValue {
    pub address: u16,
    pub value: u16,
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
            initial_values: InitialValues::default(),
            rules: Vec::new(),
        }
    }

    pub fn rtu(
        name: impl Into<String>,
        unit_id: u8,
        port_name: impl Into<String>,
        baud_rate: u32,
        parity: impl Into<String>,
        data_bits: u8,
        stop_bits: u8,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            unit_id,
            transport: TransportConfig::Rtu {
                port_name: port_name.into(),
                baud_rate,
                parity: parity.into(),
                data_bits,
                stop_bits,
            },
            initial_values: InitialValues::default(),
            rules: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BitValue, RegisterValue, SlaveConfig, TransportConfig};

    #[test]
    fn builds_rtu_slave_config() {
        let config = SlaveConfig::rtu("RTU Slave", 1, "COM3", 9600, "None", 8, 1);

        assert_eq!(config.name, "RTU Slave");
        assert_eq!(config.unit_id, 1);
        assert!(matches!(
            config.transport,
            TransportConfig::Rtu {
                port_name,
                baud_rate: 9600,
                parity,
                data_bits: 8,
                stop_bits: 1,
            } if port_name == "COM3" && parity == "None"
        ));
    }

    #[test]
    fn stores_sparse_initial_values() {
        let mut config = SlaveConfig::rtu("RTU Slave", 1, "COM3", 9600, "None", 8, 1);

        config.initial_values.coils.push(BitValue {
            address: 2,
            value: true,
        });
        config.initial_values.holding_registers.push(RegisterValue {
            address: 4,
            value: 99,
        });

        assert_eq!(config.initial_values.coils.len(), 1);
        assert_eq!(config.initial_values.holding_registers[0].value, 99);
    }
}
