use super::*;
use crate::strategy::{CombinedExitSpec, ExitQuantityRequest};

impl From<StrategyExitQuantityArg> for ExitQuantityRequest {
    fn from(quantity: StrategyExitQuantityArg) -> Self {
        match quantity {
            StrategyExitQuantityArg::Full => Self::Full,
            StrategyExitQuantityArg::Fixed(qty) => Self::Fixed(qty),
            StrategyExitQuantityArg::Percent(qty) => Self::Percent(qty),
        }
    }
}

impl HistoricalRuntime<'_> {
    pub(super) fn eval_combined_exit(
        &mut self,
        levels: StrategyExitLevels,
        id: String,
        from_entry: String,
        quantity: StrategyExitQuantityArg,
        metadata: StrategyExitMetadata,
    ) -> Result<PineValue, RuntimeError> {
        let finite = |value: Option<f64>| value.filter(|value| value.is_finite());
        let spec = CombinedExitSpec {
            stop: finite(levels.stop),
            limit: finite(levels.limit),
            profit: finite(levels.profit),
            loss: finite(levels.loss),
            trail_price: finite(levels.trail_price),
            trail_points: finite(levels.trail_points),
            trail_offset: finite(levels.trail_offset),
            mintick: self.request_environment.chart().min_tick(),
            compare_relative: self.program.language_version.is_some_and(|v| v >= 6),
        };
        // An incomplete trailing pair alone cannot activate a deferred exit.
        let has_fixed_trigger = [spec.stop, spec.limit, spec.profit, spec.loss]
            .iter()
            .any(Option::is_some);
        let has_trailing_trigger = spec.trail_offset.is_some()
            && (spec.trail_price.is_some() || spec.trail_points.is_some());
        if !has_fixed_trigger && !has_trailing_trigger {
            return Ok(PineValue::Void);
        }
        self.strategy_broker.place_combined_exit(
            id,
            from_entry,
            spec,
            quantity.into(),
            self.bars,
            metadata,
        );
        Ok(PineValue::Void)
    }
}
