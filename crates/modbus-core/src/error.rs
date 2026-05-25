use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ModbusError {
    #[error("unsupported function code {0:#04x}")]
    UnsupportedFunction(u8),
    #[error("illegal data address")]
    IllegalDataAddress,
    #[error("illegal data value")]
    IllegalDataValue,
    #[error("malformed frame: {0}")]
    MalformedFrame(String),
    #[error("crc mismatch")]
    CrcMismatch,
}
