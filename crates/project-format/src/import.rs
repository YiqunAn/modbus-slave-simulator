use anyhow::{Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedRegister {
    pub address: u16,
    pub value: u16,
    pub note: String,
}

/// Parses a simple comma-separated register import with a required header row.
pub fn parse_simple_csv(csv: &str) -> Result<Vec<ImportedRegister>> {
    let mut rows = Vec::new();

    for (index, line) in csv.lines().skip(1).enumerate() {
        if line.trim().is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 2 {
            anyhow::bail!(
                "CSV row {} must include address and value: {line}",
                index + 2
            );
        }

        rows.push(ImportedRegister {
            address: parts[0]
                .trim()
                .parse()
                .with_context(|| format!("invalid address on CSV row {}", index + 2))?,
            value: parts[1]
                .trim()
                .parse()
                .with_context(|| format!("invalid value on CSV row {}", index + 2))?,
            note: parts
                .get(2)
                .map(|value| value.trim().to_string())
                .unwrap_or_default(),
        });
    }

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::parse_simple_csv;

    #[test]
    fn parses_address_value_note_csv() {
        let rows = parse_simple_csv("address,value,note\n0,1234,temperature\n").unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].address, 0);
        assert_eq!(rows[0].value, 1234);
        assert_eq!(rows[0].note, "temperature");
    }

    #[test]
    fn trims_fields_and_defaults_empty_note() {
        let rows = parse_simple_csv("address,value,note\n 1 , 42 \n").unwrap();

        assert_eq!(rows[0].address, 1);
        assert_eq!(rows[0].value, 42);
        assert_eq!(rows[0].note, "");
    }

    #[test]
    fn skips_blank_data_lines() {
        let rows = parse_simple_csv("address,value,note\n\n2,99,pump\n  \n").unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].address, 2);
        assert_eq!(rows[0].value, 99);
        assert_eq!(rows[0].note, "pump");
    }

    #[test]
    fn rejects_u16_overflow() {
        let error = parse_simple_csv("address,value,note\n0,70000,too large\n").unwrap_err();

        assert!(error.to_string().contains("invalid value"));
    }

    #[test]
    fn rejects_rows_missing_value() {
        let error = parse_simple_csv("address,value,note\n7\n").unwrap_err();

        assert!(error.to_string().contains("address and value"));
    }
}
