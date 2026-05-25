use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataArea {
    Coils,
    DiscreteInputs,
    InputRegisters,
    HoldingRegisters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FunctionCode {
    ReadCoils = 0x01,
    ReadDiscreteInputs = 0x02,
    ReadHoldingRegisters = 0x03,
    ReadInputRegisters = 0x04,
    WriteSingleCoil = 0x05,
    WriteSingleRegister = 0x06,
    Diagnostics = 0x08,
    GetCommEventCounter = 0x0B,
    ReportServerId = 0x11,
    WriteMultipleCoils = 0x0F,
    WriteMultipleRegisters = 0x10,
    MaskWriteRegister = 0x16,
    ReadWriteMultipleRegisters = 0x17,
}

impl TryFrom<u8> for FunctionCode {
    type Error = crate::error::ModbusError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x01 => Ok(Self::ReadCoils),
            0x02 => Ok(Self::ReadDiscreteInputs),
            0x03 => Ok(Self::ReadHoldingRegisters),
            0x04 => Ok(Self::ReadInputRegisters),
            0x05 => Ok(Self::WriteSingleCoil),
            0x06 => Ok(Self::WriteSingleRegister),
            0x08 => Ok(Self::Diagnostics),
            0x0B => Ok(Self::GetCommEventCounter),
            0x11 => Ok(Self::ReportServerId),
            0x0F => Ok(Self::WriteMultipleCoils),
            0x10 => Ok(Self::WriteMultipleRegisters),
            0x16 => Ok(Self::MaskWriteRegister),
            0x17 => Ok(Self::ReadWriteMultipleRegisters),
            other => Err(crate::error::ModbusError::UnsupportedFunction(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressRange {
    pub start: u16,
    pub quantity: u16,
}

impl AddressRange {
    pub fn end_exclusive(self) -> Option<u32> {
        u32::from(self.start).checked_add(u32::from(self.quantity))
    }
}

#[cfg(test)]
mod tests {
    use super::{AddressRange, DataArea, FunctionCode};

    #[test]
    fn data_area_serializes_to_clear_names() {
        let json = serde_json::to_string(&DataArea::HoldingRegisters).unwrap();
        assert_eq!(json, "\"HoldingRegisters\"");
    }

    #[test]
    fn parses_supported_function_code() {
        assert_eq!(
            FunctionCode::try_from(0x03).unwrap(),
            FunctionCode::ReadHoldingRegisters
        );
    }

    #[test]
    fn parses_compatibility_function_codes() {
        assert_eq!(
            FunctionCode::try_from(0x08).unwrap(),
            FunctionCode::Diagnostics
        );
        assert_eq!(
            FunctionCode::try_from(0x0B).unwrap(),
            FunctionCode::GetCommEventCounter
        );
        assert_eq!(
            FunctionCode::try_from(0x11).unwrap(),
            FunctionCode::ReportServerId
        );
    }

    #[test]
    fn rejects_unsupported_function_code() {
        assert!(FunctionCode::try_from(0x7F).is_err());
    }

    #[test]
    fn computes_address_end_exclusive() {
        let range = AddressRange {
            start: 10,
            quantity: 5,
        };
        assert_eq!(range.end_exclusive(), Some(15));
    }
}
