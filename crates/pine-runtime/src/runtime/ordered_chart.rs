//! Charts whose bars are ordered by ordinal rather than strictly by time.
//!
//! Event charts (bricks, ranges and other synthetic projections) can produce
//! several bars from one source timestamp. A host supplies such a chart as one
//! immutable snapshot in ordinal order, with each row's confirmation state.
use pine_ir::ScriptMode;

use crate::{Bar, BarUpdateKind, HistoricalRuntime, RuntimeError};

/// Contract implemented by [`HistoricalRuntime::execute_ordered_chart`].
pub const ORDERED_CHART_INPUT_CONTRACT: &str = "ordered-chart-input/1";

impl HistoricalRuntime<'_> {
    /// Execute an indicator over one ordered chart snapshot on a fresh runtime.
    ///
    /// Bars are in ordinal order with nondecreasing timestamps; equal
    /// timestamps stay distinct bars. `closed` marks confirmed rows, which form
    /// a prefix. The unconfirmed suffix executes as realtime previews inside
    /// this calculation only, so a host recalculates the snapshot when the
    /// previews change. `barstate.islast` refers to the final row and
    /// `barstate.islastconfirmedhistory` to the final confirmed row.
    ///
    /// Strategies are refused here: their fills need host-owned accounts
    /// (`enable_ordered_external_chart`). Optional execution clocks match
    /// `bars` one to one. Input errors are reported before execution starts.
    pub fn execute_ordered_chart(
        &mut self,
        bars: &[Bar],
        closed: &[bool],
        execution_times: Option<&[i64]>,
    ) -> Result<(), RuntimeError> {
        if self.program.script_mode == ScriptMode::Strategy {
            return Err(error(
                "strategies on ordered charts require external account execution",
            ));
        }
        if closed.len() != bars.len()
            || execution_times.is_some_and(|times| times.len() != bars.len())
        {
            return Err(error(
                "closed flags and execution clocks must match the ordered chart bars",
            ));
        }
        if bars.windows(2).any(|pair| pair[1].time < pair[0].time) {
            return Err(error("ordered chart bar times must be nondecreasing"));
        }
        if closed.windows(2).any(|pair| !pair[0] && pair[1]) {
            return Err(error(
                "a confirmed ordered chart bar cannot follow an unconfirmed one",
            ));
        }
        if bars.is_empty() {
            return Ok(());
        }
        let skip = self.initialize_historical_dataset(bars, execution_times)?;
        self.ordered_chart_input = true;
        self.chart_confirmed_index = closed[skip..].iter().rposition(|confirmed| *confirmed);
        for (offset, (bar, confirmed)) in bars[skip..].iter().zip(&closed[skip..]).enumerate() {
            let kind = if *confirmed {
                BarUpdateKind::Historical
            } else {
                BarUpdateKind::Forming
            };
            let execution_time = execution_times.map(|times| times[skip + offset]);
            self.append_bar_with_context(*bar, kind, true, execution_time)?;
        }
        Ok(())
    }
}

fn error(message: &str) -> RuntimeError {
    RuntimeError {
        message: format!("E_ORDERED_CHART_INPUT: {message}"),
    }
}
