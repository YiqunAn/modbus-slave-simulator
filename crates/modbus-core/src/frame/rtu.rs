use crate::crc::crc16_modbus;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtuFrame {
    pub unit_id: u8,
    pub pdu: Vec<u8>,
}

pub fn parse_rtu(bytes: &[u8]) -> Result<RtuFrame, crate::error::ModbusError> {
    if bytes.len() < 4 {
        return Err(crate::error::ModbusError::MalformedFrame(
            "RTU frame shorter than 4 bytes".into(),
        ));
    }
    let split = bytes.len() - 2;
    let expected = u16::from_le_bytes([bytes[split], bytes[split + 1]]);
    let actual = crc16_modbus(&bytes[..split]);
    if expected != actual {
        return Err(crate::error::ModbusError::CrcMismatch);
    }
    Ok(RtuFrame {
        unit_id: bytes[0],
        pdu: bytes[1..split].to_vec(),
    })
}

pub fn build_rtu(unit_id: u8, pdu: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(pdu.len() + 3);
    bytes.push(unit_id);
    bytes.extend_from_slice(pdu);
    let crc = crc16_modbus(&bytes);
    bytes.extend_from_slice(&crc.to_le_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::{build_rtu, parse_rtu};

    #[test]
    fn builds_and_parses_rtu_frame() {
        let frame = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        let parsed = parse_rtu(&frame).unwrap();
        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x00, 0x00, 0x00, 0x01]);
    }

    #[test]
    fn rejects_bad_crc() {
        let mut frame = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        frame[2] = 0xFF;
        assert!(parse_rtu(&frame).is_err());
    }
}
