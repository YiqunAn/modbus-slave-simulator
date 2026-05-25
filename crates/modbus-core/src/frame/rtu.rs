use crate::crc::crc16_modbus;

pub const MAX_MODBUS_PDU_LEN: usize = 253;
pub const MAX_RTU_ADU_LEN: usize = 256;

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
    if bytes.len() > MAX_RTU_ADU_LEN {
        return Err(crate::error::ModbusError::MalformedFrame(
            "RTU frame exceeds Modbus maximum".into(),
        ));
    }
    let split = bytes.len() - 2;
    let expected = u16::from_le_bytes([bytes[split], bytes[split + 1]]);
    let actual = crc16_modbus(&bytes[..split]);
    if expected != actual {
        return Err(crate::error::ModbusError::CrcMismatch);
    }
    let pdu = bytes[1..split].to_vec();
    if pdu.len() > MAX_MODBUS_PDU_LEN {
        return Err(crate::error::ModbusError::MalformedFrame(
            "RTU PDU exceeds Modbus maximum".into(),
        ));
    }
    Ok(RtuFrame {
        unit_id: bytes[0],
        pdu,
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
    use crate::error::ModbusError;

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

    #[test]
    fn parses_known_wire_bytes() {
        let frame = [0x01, 0x03, 0x00, 0x00, 0x00, 0x0A, 0xC5, 0xCD];
        let parsed = parse_rtu(&frame).unwrap();
        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x00, 0x00, 0x00, 0x0A]);
    }

    #[test]
    fn build_rtu_emits_known_crc_wire_order() {
        let frame = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x0A]);
        assert_eq!(&frame[6..], &[0xC5, 0xCD]);
    }

    #[test]
    fn rejects_oversized_rtu_frame() {
        let mut frame = build_rtu(1, &[0x00; 254]);
        frame.push(0x00);
        assert!(matches!(
            parse_rtu(&frame),
            Err(ModbusError::MalformedFrame(_))
        ));
    }
}
