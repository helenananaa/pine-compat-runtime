//! Explicit overrides for a strategy's chart settings. These are applied
//! before constructing the broker, request plan or any session state.
use crate::PreparedProgram;
use pine_ir::{HirProgram, ScriptMode};
use serde::Deserialize;

/// Omitted properties retain the current program's settings. A supplied
/// property overrides even an explicit value in the script declaration.
/// Prices and quantities still use the execution's chart and account currency.
#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StrategyProperties {
    #[serde(default, deserialize_with = "present")]
    pub initial_capital: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub calc_on_every_tick: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub calc_on_order_fills: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub process_orders_on_close: Option<bool>,
}

// Reject a JSON null or the wrong type rather than silently using the default.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

impl StrategyProperties {
    pub fn from_json(text: &str) -> Result<Self, String> {
        if !text.trim_start().starts_with('{') {
            return Err("strategy properties must be a JSON object".into());
        }
        let properties: Self = serde_json::from_str(text)
            .map_err(|err| format!("invalid strategy properties: {err}"))?;
        properties.validate()?;
        Ok(properties)
    }

    fn validate(self) -> Result<(), String> {
        if self
            .initial_capital
            .is_some_and(|v| !v.is_finite() || v <= 0.0)
        {
            return Err("strategy initial capital must be positive and finite".into());
        }
        Ok(())
    }

    /// Apply to an owned analysis result before preparing it. Failed validation
    /// leaves all settings unchanged.
    pub fn apply_to(self, program: &mut HirProgram) -> Result<(), String> {
        if program.script_mode != ScriptMode::Strategy {
            return Err("strategy properties require a strategy script".into());
        }
        self.validate()?;
        let settings = &mut program.strategy_settings;
        if let Some(value) = self.initial_capital {
            settings.initial_capital = value;
        }
        if let Some(value) = self.calc_on_every_tick {
            settings.calc_on_every_tick = value;
        }
        if let Some(value) = self.calc_on_order_fills {
            settings.calc_on_order_fills = value;
        }
        if let Some(value) = self.process_orders_on_close {
            settings.process_orders_on_close = value;
        }
        Ok(())
    }
}

impl PreparedProgram {
    /// Derive an independent strategy program. Existing sessions and the
    /// source program retain their original settings.
    pub fn with_strategy_properties(&self, properties: StrategyProperties) -> Result<Self, String> {
        let mut program = self.hir().clone();
        properties.apply_to(&mut program)?;
        Ok(Self::new(program))
    }
}
