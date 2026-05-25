#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MbapFrame {
    pub transaction_id: u16,
    pub protocol_id: u16,
    pub unit_id: u8,
    pub pdu: Vec<u8>,
}

pub fn parse_mbap(bytes: &[u8]) -> Result<MbapFrame, crate::error::ModbusError> {
    if bytes.len() < 8 {
        return Err(crate::error::ModbusError::MalformedFrame(
            "MBAP frame shorter than 8 bytes".into(),
        ));
    }
    let transaction_id = u16::from_be_bytes([bytes[0], bytes[1]]);
    let protocol_id = u16::from_be_bytes([bytes[2], bytes[3]]);
    let length = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if protocol_id != 0 {
        return Err(crate::error::ModbusError::MalformedFrame(
            "protocol id must be 0".into(),
        ));
    }
    if length == 0 || bytes.len() != 6 + length {
        return Err(crate::error::ModbusError::MalformedFrame(
            "MBAP length does not match payload".into(),
        ));
    }
    Ok(MbapFrame {
        transaction_id,
        protocol_id,
        unit_id: bytes[6],
        pdu: bytes[7..].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_mbap;

    #[test]
    fn parses_mbap_frame() {
        let raw = [
            0x00, 0x2A, 0x00, 0x00, 0x00, 0x06, 0x01, 0x03, 0x00, 0x00, 0x00, 0x01,
        ];
        let parsed = parse_mbap(&raw).unwrap();
        assert_eq!(parsed.transaction_id, 42);
        assert_eq!(parsed.protocol_id, 0);
        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x00, 0x00, 0x00, 0x01]);
    }
}
