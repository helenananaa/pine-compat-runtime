pub(crate) mod analyze;
pub(crate) mod fmt_ast;
pub(crate) mod matrix;
pub(crate) mod run;

fn load_strategy_properties(
    current: &mut Option<pine_runtime::StrategyProperties>,
    path: &str,
) -> Result<(), String> {
    if current.is_some() || path.trim().is_empty() {
        return Err("expected one nonempty --strategy-properties path".into());
    }
    let text =
        std::fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    *current = Some(pine_runtime::StrategyProperties::from_json(&text)?);
    Ok(())
}
