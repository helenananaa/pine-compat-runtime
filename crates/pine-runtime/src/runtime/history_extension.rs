//! Extend a fully executed fixed history with bars that follow its horizon.
//!
//! A host that follows newly closed bars can keep one historical runtime and
//! execute only those bars instead of the whole prefix again. The result must
//! equal one dataset of every bar, so an extension is refused before any state
//! changes whenever an earlier bar could have observed the old horizon or a
//! host input frozen with the initial dataset cannot grow with the bars.
use std::collections::HashMap;

use pine_ir::{HirExprKind, HirProgram, SymbolId};

use crate::{Bar, HistoricalRuntime, RuntimeError};

/// Prefix of every refused extension; the rest of the message names the reason.
pub const HISTORY_EXTENSION_UNSUPPORTED: &str = "E_HISTORY_EXTENSION_UNSUPPORTED";

/// Values that, on an earlier bar, depend on where the dataset ends.
const HORIZON_BUILTINS: [&str; 7] = [
    "barstate.islast",
    "barstate.islastconfirmedhistory",
    "chart.right_visible_bar_time",
    "last_bar_index",
    "last_bar_time",
    "session.islastbar",
    "session.islastbar_regular",
];

/// Why extending a fixed history of `program` could differ from executing one
/// dataset of every bar, or `None`.
///
/// This depends only on the program: reads of the dataset's end, requested data
/// and `calc_bars_count`. A runtime additionally refuses host inputs frozen with
/// its initial dataset. The check is conservative; a read that is never reached
/// still refuses extension.
#[must_use]
pub fn history_extension_blocker(program: &HirProgram) -> Option<&'static str> {
    if program.calc_bars_count.is_some_and(|count| count > 0) {
        return Some("calc_bars_count selects the first execution window from the dataset length");
    }
    let names: HashMap<SymbolId, &str> = program
        .symbols
        .iter()
        .map(|symbol| (symbol.id, symbol.name.as_str()))
        .collect();
    let mut blocker = None;
    super::hir_walk::statements(&program.statements, &mut |expr| {
        if blocker.is_some() {
            return;
        }
        let name = match &expr.kind {
            HirExprKind::Builtin(name) => Some(name.as_str()),
            HirExprKind::Symbol(id) => names.get(id).copied(),
            HirExprKind::Call { callee, .. }
                if callee.starts_with("request.") || callee.starts_with("$legacy.security.") =>
            {
                blocker = Some("requested data is frozen with the initial dataset");
                return;
            }
            _ => None,
        };
        if name.is_some_and(|name| HORIZON_BUILTINS.contains(&name)) {
            blocker = Some("the script reads where the dataset ends");
        }
    });
    blocker
}

impl HistoricalRuntime<'_> {
    /// Extend a historical dataset that was initialized and executed to its
    /// horizon with bars that follow it, then append those bars in order to
    /// execute them. `last_bar_index`, `last_bar_time` and last-bar flags move to
    /// the new last bar, and the final result equals one dataset of every bar.
    ///
    /// Programs with a [`history_extension_blocker`] are refused with
    /// [`HISTORY_EXTENSION_UNSUPPORTED`], as are runtimes with external
    /// execution, Bar Magnifier input, session windows, a chart bar calendar,
    /// standard OHLC prices or initial context windows. Optional execution
    /// clocks must match the extension's length. Every rejection happens before
    /// state changes and leaves the runtime usable.
    pub fn extend_historical_dataset(
        &mut self,
        bars: &[Bar],
        execution_times: Option<&[i64]>,
    ) -> Result<(), RuntimeError> {
        self.ensure_execution_ready()?;
        if self.bars == 0 || self.historical_end != Some(self.bars) {
            return Err(error(
                "historical dataset extension requires a dataset executed to its horizon",
            ));
        }
        if bars.is_empty() {
            return Err(error("historical dataset extension requires new bars"));
        }
        if execution_times.is_some_and(|times| times.len() != bars.len()) {
            return Err(error(
                "execution timestamp count does not match the historical dataset extension",
            ));
        }
        let mut previous = self.last_bar_time;
        for bar in bars {
            if previous.is_some_and(|time| bar.time <= time) {
                return Err(error(
                    "historical dataset extension must follow the horizon in increasing time order",
                ));
            }
            previous = Some(bar.time);
        }
        if let Some(reason) = history_extension_blocker(&self.program)
            .or_else(|| self.history_extension_input_blocker())
        {
            return Err(error(format!("{HISTORY_EXTENSION_UNSUPPORTED}: {reason}")));
        }
        // The first execution window was selected from the initial dataset;
        // extension bars always execute.
        self.finish_historical_dataset_plan(bars, 0).map(|_| ())
    }

    fn history_extension_input_blocker(&self) -> Option<&'static str> {
        if self.external_execution.is_some() || self.external_window_feedback.is_some() {
            Some("external execution feedback covers the initial dataset only")
        } else if !self.magnifier_input.is_empty() {
            Some("Bar Magnifier input is frozen with the initial dataset")
        } else if !self.session_windows.is_empty() {
            Some("session windows are frozen with the initial dataset")
        } else if self.request_environment.chart_calendar().is_some() {
            Some("the chart bar calendar is frozen with the initial dataset")
        } else if self.request_environment.has_standard_ohlc_provider() {
            Some("standard OHLC prices are frozen with the initial dataset")
        } else if self.metadata.context_windows.has_window_demands() {
            Some("context windows were selected from the initial dataset")
        } else {
            None
        }
    }
}

fn error(message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        message: message.into(),
    }
}
