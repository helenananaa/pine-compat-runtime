use super::*;
use crate::strategy::{CombinedExitSpec, ExitQuantityRequest};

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
        let quantity = match quantity {
            StrategyExitQuantityArg::Full => ExitQuantityRequest::Full,
            StrategyExitQuantityArg::Fixed(qty) => ExitQuantityRequest::Fixed(qty),
            StrategyExitQuantityArg::Percent(qty) => ExitQuantityRequest::Percent(qty),
        };
        self.strategy_broker
            .place_combined_exit(id, from_entry, spec, quantity, self.bars, metadata);
        Ok(PineValue::Void)
    }
}
