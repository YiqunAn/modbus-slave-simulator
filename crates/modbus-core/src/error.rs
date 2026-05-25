use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ModbusError {
    #[error("unsupported function code {0:#04x}")]
    UnsupportedFunction(u8),
}
