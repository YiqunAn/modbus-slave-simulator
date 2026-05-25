use anyhow::Result;
use boa_engine::{Context, Source};

pub fn run_expression(script: &str) -> Result<String> {
    let mut context = Context::default();
    let value = context
        .eval(Source::from_bytes(script))
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    Ok(value.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::run_expression;

    #[test]
    fn runs_small_script_expression() {
        let value = run_expression("1 + 2").unwrap();

        assert!(value.contains("3"));
    }
}
