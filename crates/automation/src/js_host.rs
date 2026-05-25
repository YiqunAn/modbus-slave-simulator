use anyhow::Result;
use quick_js::Context;

pub fn run_expression(script: &str) -> Result<String> {
    let context = Context::new()?;
    let value = context.eval(script)?;
    Ok(format!("{value:?}"))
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
