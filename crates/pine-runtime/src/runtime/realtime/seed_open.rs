//! Initial chart loads that already include one open bar.
use super::*;

impl RealtimeRuntime<'_> {
    /// Seed a fresh chart with confirmed history followed by a single forming
    /// observation. The open bar counts toward the initial calculation window.
    /// All rows see its index and timestamp as the chart endpoint, but only
    /// the forming execution sees its OHLCV. The returned snapshot is live.
    ///
    /// Supply one execution time per input row, or none. Set `opening_update`
    /// to false when the first observed tick arrived after the bar opened.
    /// In this case the broker settles carried orders over the initial
    /// OHLC range before the first script execution. A subsequent forming
    /// observation never reuses that range.
    /// The whole load is one revision. On failure the session is unchanged.
    pub fn seed_open(
        &mut self,
        bars: &[Bar],
        execution_times: Option<&[i64]>,
        opening_update: bool,
    ) -> Result<RuntimeResult, RuntimeError> {
        self.seed_open_without_output(bars, execution_times, opening_update)?;
        Ok(self.result())
    }

    /// Like [`Self::seed_open`], without constructing an owned result.
    pub fn seed_open_without_output(
        &mut self,
        bars: &[Bar],
        execution_times: Option<&[i64]>,
        opening_update: bool,
    ) -> Result<(), RuntimeError> {
        let Some((open, history)) = bars.split_last() else {
            return Err(RuntimeError {
                message: "open chart seed requires a forming bar".to_owned(),
            });
        };
        self.validate_seed_clocks(bars.len(), execution_times)?;
        self.seed_with_update(
            history,
            execution_times.map(|times| &times[..history.len()]),
            BarUpdate::forming(*open),
            RealtimeUpdateContext {
                execution_time: execution_times.map(|times| times[history.len()]),
                opening_update: Some(opening_update),
            },
        )
    }

    /// Load a historical prefix and the first observed realtime update in one
    /// transaction. The first observation can itself be a closing update.
    /// Prefix clocks cover only `history`. The observation uses its own clock.
    /// Read the live or confirmed result, or create a replica, after success.
    pub fn seed_with_update(
        &mut self,
        history: &[Bar],
        history_times: Option<&[i64]>,
        first: BarUpdate,
        context: RealtimeUpdateContext,
    ) -> Result<(), RuntimeError> {
        if first.kind == BarUpdateKind::Historical {
            return Err(RuntimeError {
                message: "initial realtime observation must be forming or confirmed".to_owned(),
            });
        }
        if !self.chart_bars.is_empty() || self.forming.is_some() {
            return Err(RuntimeError {
                message: "open chart seed requires an empty chart".to_owned(),
            });
        }
        self.validate_seed_clocks(history.len(), history_times)?;
        let mut candidate = Self::from_confirmed(self.confirmed.clone());
        candidate.revision = self.revision;
        candidate.output_retention = self.output_retention;
        candidate.confirmed.ensure_execution_ready()?;
        // Plan the window with the live row present. The confirmed chart
        // retains only the prefix until the usual update path commits a close.
        candidate.chart_bars.reserve(history.len() + 1);
        candidate.chart_bars.extend_from_slice(history);
        candidate.chart_bars.push(first.bar);
        Self::validate_history_times(&candidate.chart_bars, None)?;
        let skip = candidate
            .confirmed
            .prepare_open_market_windows(&candidate.chart_bars, history_times)?;
        candidate.chart_bars.pop();
        let (_, previous_historical_end) = candidate
            .confirmed
            .finish_historical_dataset_plan(history, skip)?;
        let runtime = &mut candidate.confirmed;
        runtime.last_bar_index = Some(history.len() - skip);
        runtime.last_bar_time = Some(first.bar.time);
        runtime.chart_visible_right_time = Some(first.bar.time);
        HistoricalDataset {
            runtime,
            bars: &history[skip..],
            execution_times: history_times.map(|times| &times[skip..]),
            index: 0,
            previous_historical_end,
        }
        .try_for_each(std::convert::identity)?;
        candidate.chart_execution_times = history_times.map(Vec::from);
        let prices = if first.kind == BarUpdateKind::Forming
            && context.opening_update == Some(false)
            && !candidate.request_environment().has_standard_ohlc_provider()
        {
            RealtimePrices::ElapsedAtAttach
        } else {
            RealtimePrices::Observed
        };
        candidate.update_inner(first, context, prices)?;
        candidate.finish_snapshot_update();
        *self = candidate;
        Ok(())
    }
}
