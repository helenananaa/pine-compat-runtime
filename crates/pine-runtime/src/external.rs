//! Host-neutral order intents with authoritative account and scheduled-pass feedback.
use crate::builtins::args::call_arg_expr;
use crate::external_schedule::{ExternalBarState, ExternalPassContext};
use crate::{HistoricalRuntime, PineValue, RuntimeError};
use pine_ir::{HirCallArg, ScriptMode};
use serde::{Deserialize, Serialize};

mod metadata;
mod request_updates;
mod sizing;
pub use metadata::ExternalOrderMetadata;
use request_updates::ExternalRequestState;
pub use request_updates::{EXTERNAL_REQUEST_UPDATE_SCHEMA_VERSION, ObservedRequestUpdate};

pub const EXTERNAL_ORDER_SCHEMA_VERSION: u32 = 2;
pub const EXTERNAL_CLOSING_TICK_SCHEMA_VERSION: u32 = 1;
pub const EXTERNAL_SIZING_SCHEMA_VERSION: u32 = 1;
pub const EXTERNAL_ORDER_METADATA_SCHEMA_VERSION: u32 = 1;
pub const EXTERNAL_WINDOW_FEEDBACK_SCHEMA_VERSION: u32 = 1;
/// Batch external runs on charts ordered by ordinal; equal timestamps allowed.
pub const EXTERNAL_ORDERED_CHART_SCHEMA_VERSION: u32 = 1;
/// Streaming external sessions on charts ordered by ordinal.
pub const EXTERNAL_CHART_EVENT_SCHEMA_VERSION: u32 = 1;

/// Control state for historical windows discovered from actual observations.
/// A required rebase invalidates the entire tentative execution, including
/// intents already emitted. It does not authorize recovery from Pine errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ExternalWindowFeedbackStatus {
    pub schema_version: u32,
    pub requires_discovery: bool,
    pub rebase_required: bool,
    pub input_skip: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ExternalExecutionOptions {
    pub closing_ticks: bool,
    pub risk_rules: bool,
    pub order_metadata: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalAccountFrame {
    pub time: i64,
    pub position_size: f64,
    pub position_avg_price: Option<f64>,
    pub equity: f64,
    pub initial_capital: f64,
    pub netprofit: f64,
    pub openprofit: f64,
}

/// One scheduled evaluation, with only the market/account state visible then.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalPass {
    pub account: ExternalAccountFrame,
    pub bar: crate::Bar,
    pub event_time_ms: i64,
    pub confirmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_data: Option<Vec<ExternalRequestStream>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_updates: Option<Vec<ObservedRequestUpdate>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalRequestStream {
    pub symbol: String,
    pub timeframe: String,
    pub bars: Vec<crate::Bar>,
}

/// Known initial requested endpoints, without future prices or account state.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalRequestWindowHistory {
    pub symbol: String,
    pub timeframe: String,
    pub times_ms: Vec<i64>,
}

pub const EXTERNAL_REQUEST_WINDOW_PLAN_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct ExternalOrderIntent {
    pub bar_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass_index: Option<usize>,
    pub action: String,
    pub id: String,
    pub direction: Option<String>,
    pub qty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qty_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_entry: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loss: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail_price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail_points: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail_offset: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oca_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oca_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<ExternalOrderMetadata>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ExternalOpenBar {
    pub canonical: crate::Bar,
    pub bar_state: ExternalBarState,
    pub started: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ExternalExecution {
    pub ordered_chart: bool,
    pub options: ExternalExecutionOptions,
    pub frames: Vec<ExternalAccountFrame>,
    pub passes: Option<Vec<Vec<ExternalPass>>>,
    pub contexts: Option<Vec<Vec<ExternalPassContext>>>,
    pub active_pass: Option<(usize, ExternalPass)>,
    pub stream: Option<ExternalOpenBar>,
    pub intents: Vec<ExternalOrderIntent>,
    pub error: Option<String>,
    pub risk_configuration: Option<crate::StrategyRiskConfiguration>,
    pub request_state: ExternalRequestState,
}

pub(crate) fn external_error(message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        message: format!("E_EXTERNAL_UNSUPPORTED: {}", message.into()),
    }
}

impl HistoricalRuntime<'_> {
    /// Treat chart bars as ordinals whose source timestamps may repeat, for
    /// event charts such as bricks or ranges. Successive bars may share a
    /// timestamp, each bar accepts up to the per-bar observation limit, and
    /// historical observations are not checked against the bar's OHLC. The
    /// host still owns observation times, accounts and matching.
    pub fn enable_ordered_external_chart(&mut self) -> Result<(), RuntimeError> {
        let state = self
            .external_execution
            .as_mut()
            .ok_or_else(|| external_error("ordered charts require external account execution"))?;
        state.ordered_chart = true;
        Ok(())
    }

    pub(crate) fn ordered_external_chart(&self) -> bool {
        self.external_execution
            .as_ref()
            .is_some_and(|state| state.ordered_chart)
    }

    pub(crate) fn prepare_external_window(&mut self, skip: usize) -> Result<(), RuntimeError> {
        if skip == 0 {
            return Ok(());
        }
        if let Some(state) = &self.external_execution
            && (state.frames.len() < skip
                || state
                    .passes
                    .as_ref()
                    .is_some_and(|groups| groups.len() < skip)
                || state
                    .contexts
                    .as_ref()
                    .is_some_and(|groups| groups.len() < skip))
        {
            return Err(external_error(
                "missing feedback for the historical execution window",
            ));
        }
        self.prepare_external_request_window(skip)?;
        if let Some(state) = &mut self.external_execution {
            state.frames.drain(..skip);
            if let Some(groups) = &mut state.passes {
                groups.drain(..skip);
            }
            if let Some(groups) = &mut state.contexts {
                groups.drain(..skip);
            }
        }
        Ok(())
    }

    pub(crate) fn bind_external_request_data(&mut self) -> Result<(), RuntimeError> {
        self.bind_external_request_updates()?;
        let Some(streams) = self
            .external_execution
            .as_ref()
            .and_then(|state| state.active_pass.as_ref())
            .and_then(|(_, pass)| pass.request_data.as_ref())
        else {
            return Ok(());
        };
        let mut provider = crate::InMemoryRequestDataProvider::new();
        for stream in streams {
            if stream.symbol.trim().is_empty() {
                return Err(external_error("empty requested symbol"));
            }
            let timeframe = crate::RequestTimeframe::parse(&stream.timeframe)
                .map_err(|err| external_error(err.to_string()))?;
            provider
                .insert(
                    crate::RequestKey::new(&stream.symbol, timeframe),
                    stream.bars.clone(),
                )
                .map_err(|err| external_error(err.to_string()))?;
        }
        self.request_environment = self
            .request_environment
            .clone()
            .with_data_provider(std::sync::Arc::new(provider));
        self.request_cache.clear();
        self.request_evaluations.clear();
        Ok(())
    }

    pub fn with_external_accounts(
        self,
        frames: Vec<ExternalAccountFrame>,
    ) -> Result<Self, RuntimeError> {
        self.with_external_accounts_and_passes(frames, None)
    }

    pub fn with_external_accounts_and_passes(
        self,
        frames: Vec<ExternalAccountFrame>,
        passes: Option<Vec<Vec<ExternalPass>>>,
    ) -> Result<Self, RuntimeError> {
        self.with_external_accounts_and_options(frames, passes, ExternalExecutionOptions::default())
    }

    pub fn with_external_accounts_and_options(
        self,
        frames: Vec<ExternalAccountFrame>,
        passes: Option<Vec<Vec<ExternalPass>>>,
        options: ExternalExecutionOptions,
    ) -> Result<Self, RuntimeError> {
        self.with_external_feedback(frames, passes, None, options)
    }

    pub(crate) fn with_external_feedback(
        mut self,
        frames: Vec<ExternalAccountFrame>,
        passes: Option<Vec<Vec<ExternalPass>>>,
        contexts: Option<Vec<Vec<ExternalPassContext>>>,
        options: ExternalExecutionOptions,
    ) -> Result<Self, RuntimeError> {
        if self.bars != 0 || self.execution_failed || self.external_execution.is_some() {
            return Err(external_error(
                "external feedback must be bound to a fresh runtime",
            ));
        }
        self.validate_external_feedback(&frames, passes.as_deref(), contexts.as_deref(), options)?;
        let configuration = crate::strategy_risk_configuration_with_environment(
            &self.program,
            &self.input_overrides,
            &self.request_environment,
        );
        if !configuration.rules.is_empty()
            && (!options.risk_rules || !configuration.unresolved_call_site_ids.is_empty())
        {
            return Err(external_error(
                "risk rules require explicit host enforcement and fully resolved configuration",
            ));
        }
        self.external_execution = Some(ExternalExecution {
            ordered_chart: false,
            options,
            frames,
            passes,
            contexts,
            active_pass: None,
            stream: None,
            intents: vec![],
            error: None,
            risk_configuration: (!configuration.rules.is_empty()).then_some(configuration),
            request_state: ExternalRequestState::default(),
        });
        Ok(self)
    }

    pub(crate) fn validate_external_feedback(
        &self,
        frames: &[ExternalAccountFrame],
        passes: Option<&[Vec<ExternalPass>]>,
        contexts: Option<&[Vec<ExternalPassContext>]>,
        options: ExternalExecutionOptions,
    ) -> Result<(), RuntimeError> {
        self.validate_external_feedback_shape(frames, passes, contexts, options)?;
        self.validate_external_request_transcript(passes, contexts)
    }

    pub(crate) fn validate_external_feedback_shape(
        &self,
        frames: &[ExternalAccountFrame],
        passes: Option<&[Vec<ExternalPass>]>,
        contexts: Option<&[Vec<ExternalPassContext>]>,
        options: ExternalExecutionOptions,
    ) -> Result<(), RuntimeError> {
        let settings = self.program.strategy_settings;
        if settings.fill_orders_on_standard_ohlc
            && self.request_environment.chart().chart_type() == crate::ChartType::HeikinAshi
        {
            return Err(external_error(
                "standard OHLC fills on Heikin-Ashi require a native dual-price broker; external dual-price execution is not supported",
            ));
        }
        if self.program.script_mode != ScriptMode::Strategy
            || (contexts.is_none()
                && (settings.calc_on_order_fills != passes.is_some()
                    || settings.calc_on_every_tick
                    || settings.calc_on_every_history_tick))
            || (settings.process_orders_on_close && !options.closing_ticks)
            || settings.use_bar_magnifier
            || settings.slippage_ticks != 0.0
            || settings.commission.is_some()
        {
            return Err(external_error(
                "external execution requires supported scheduling, no native costs, and explicit host opt-in for closing ticks",
            ));
        }
        if let Some(contexts) = contexts {
            self.validate_external_schedule(frames, passes, contexts, options)?;
        }
        if let Some(groups) = &passes {
            let limit = if contexts.is_some()
                && (self.ordered_external_chart()
                    || settings.calc_on_every_tick
                    || settings.calc_on_every_history_tick)
            {
                crate::MAX_STRATEGY_OBSERVATIONS_PER_BAR as usize
            } else {
                65
            };
            if groups.len() != frames.len()
                || groups
                    .iter()
                    .any(|group| group.is_empty() || group.len() > limit)
            {
                return Err(external_error("invalid execution pass count"));
            }
            for (group_index, (group, frame)) in groups.iter().zip(frames).enumerate() {
                if group_index + 1 < groups.len() && !group.last().unwrap().confirmed {
                    return Err(external_error("only the final bar may be unconfirmed"));
                }
                for (index, pass) in group.iter().enumerate() {
                    let bar = pass.bar;
                    if pass.account.time != frame.time
                        || bar.time != frame.time
                        || pass.event_time_ms < bar.time
                        || (index > 0
                            && ((group[index - 1].confirmed
                                && (!settings.process_orders_on_close
                                    || !pass.confirmed
                                    || group[index - 1].bar != pass.bar
                                    || group[index - 1].event_time_ms != pass.event_time_ms
                                    || group[index - 1].request_data != pass.request_data
                                    || pass
                                        .request_updates
                                        .as_ref()
                                        .is_some_and(|updates| !updates.is_empty())))
                                || group[index - 1].event_time_ms > pass.event_time_ms))
                        || [bar.open, bar.high, bar.low, bar.close, bar.volume]
                            .iter()
                            .any(|v| !v.is_finite())
                        || bar.high < bar.open.max(bar.close)
                        || bar.low > bar.open.min(bar.close)
                        || bar.volume < 0.0
                    {
                        return Err(external_error("invalid execution pass state"));
                    }
                }
            }
        }
        for frame in frames.iter().chain(
            passes
                .iter()
                .flat_map(|groups| groups.iter())
                .flatten()
                .map(|pass| &pass.account),
        ) {
            if [
                frame.position_size,
                frame.equity,
                frame.initial_capital,
                frame.netprofit,
                frame.openprofit,
            ]
            .iter()
            .any(|value| !value.is_finite())
                || frame
                    .position_avg_price
                    .is_some_and(|value| !value.is_finite() || value <= 0.0)
                || (frame.position_size != 0.0 && frame.position_avg_price.is_none())
            {
                return Err(external_error("invalid account feedback"));
            }
        }
        Ok(())
    }

    /// Append authoritative feedback and execute only newly discovered bars.
    /// The caller must rebase corrections and changes to the request environment.
    /// Dataset-end builtins follow streaming append semantics, not retroactive replay.
    /// Empty appends leave state unchanged. Consume any previously bound feedback
    /// before appending. Preflight rejections preserve state; execution errors
    /// after feedback is added poison the runtime.
    pub fn append_external_bars(
        &mut self,
        bars: &[crate::Bar],
        frames: Vec<ExternalAccountFrame>,
        passes: Option<Vec<Vec<ExternalPass>>>,
    ) -> Result<(), RuntimeError> {
        self.append_external_bars_inner(bars, frames, passes, None, None)
    }

    /// Append authoritative feedback with one host execution timestamp per bar.
    /// Scheduled fill passes retain their own explicit event timestamps.
    pub fn append_external_bars_with_execution_times(
        &mut self,
        bars: &[crate::Bar],
        frames: Vec<ExternalAccountFrame>,
        passes: Option<Vec<Vec<ExternalPass>>>,
        execution_times: &[i64],
    ) -> Result<(), RuntimeError> {
        if execution_times.len() != bars.len() {
            return Err(external_error("execution timestamp count must match bars"));
        }
        self.append_external_bars_inner(bars, frames, passes, None, Some(execution_times))
    }

    pub(crate) fn append_external_bars_inner(
        &mut self,
        bars: &[crate::Bar],
        frames: Vec<ExternalAccountFrame>,
        passes: Option<Vec<Vec<ExternalPass>>>,
        contexts: Option<Vec<Vec<ExternalPassContext>>>,
        execution_times: Option<&[i64]>,
    ) -> Result<(), RuntimeError> {
        self.ensure_execution_ready()?;
        if self.external_window_feedback.is_some() {
            return Err(external_error(
                "observed window feedback requires begin/observe/commit streaming",
            ));
        }
        let state = self
            .external_execution
            .as_ref()
            .ok_or_else(|| external_error("external mode is not active"))?;
        if state.stream.is_some() {
            return Err(external_error(
                "commit the open external bar before appending",
            ));
        }
        if state.contexts.is_some() != contexts.is_some() {
            return Err(external_error("external schedule mode changed"));
        }
        if bars.is_empty() && frames.is_empty() && passes.as_ref().is_none_or(Vec::is_empty) {
            return Ok(());
        }
        if frames.len() != bars.len()
            || frames
                .iter()
                .zip(bars)
                .any(|(frame, bar)| frame.time != bar.time)
        {
            return Err(external_error("feedback time/count mismatch"));
        }
        if passes.is_none()
            && let Some(mut clock) = state.request_state.observed_at
        {
            for (index, bar) in bars.iter().enumerate() {
                let observed_at = match execution_times.and_then(|times| times.get(index)) {
                    Some(time) => *time,
                    None => self
                        .request_environment
                        .chart_close(bar.time)?
                        .saturating_sub(1),
                };
                if observed_at < clock {
                    return Err(external_error(
                        "chart observation precedes requested-data availability",
                    ));
                }
                clock = observed_at;
            }
        }
        if bars.windows(2).any(|pair| pair[1].time <= pair[0].time)
            || bars
                .first()
                .is_some_and(|bar| self.previous_bar_time.is_some_and(|time| bar.time <= time))
        {
            return Err(external_error(
                "append requires strictly increasing bar times; rebase corrections",
            ));
        }
        if state.frames.len() != self.bars {
            return Err(external_error(
                "execute pending feedback before appending new feedback",
            ));
        }
        self.validate_external_feedback(
            &frames,
            passes.as_deref(),
            contexts.as_deref(),
            state.options,
        )?;
        let state = self
            .external_execution
            .as_mut()
            .ok_or_else(|| external_error("external mode is not active"))?;
        if state
            .passes
            .as_ref()
            .and_then(|groups| groups.last())
            .and_then(|group| group.last())
            .is_some_and(|pass| !pass.confirmed)
        {
            return Err(external_error(
                "rebase an unconfirmed final bar before appending",
            ));
        }
        state.frames.extend(frames);
        if let (Some(previous), Some(appended)) = (&mut state.passes, passes) {
            previous.extend(appended);
        }
        if let (Some(previous), Some(appended)) = (&mut state.contexts, contexts) {
            previous.extend(appended);
        }
        let result = match execution_times {
            Some(times) => self.append_bars_with_execution_times(bars, times),
            None => self.append_bars(bars),
        };
        if result.is_err() {
            self.execution_failed = true;
        }
        result
    }

    pub fn external_intents(&self) -> Result<&[ExternalOrderIntent], RuntimeError> {
        let state = self
            .external_execution
            .as_ref()
            .ok_or_else(|| external_error("external mode is not active"))?;
        if let Some(error) = &state.error {
            return Err(external_error(error));
        }
        Ok(&state.intents)
    }

    pub fn external_risk_configuration(&self) -> Option<&crate::StrategyRiskConfiguration> {
        self.external_execution
            .as_ref()
            .and_then(|state| state.risk_configuration.as_ref())
    }

    pub(crate) fn external_value(&mut self, name: &str) -> Option<PineValue> {
        let state = self.external_execution.as_mut()?;
        if let Some((index, pass)) = &state.active_pass {
            if let Some(context) = state
                .contexts
                .as_ref()
                .and_then(|groups| groups.get(self.bars))
                .and_then(|group| group.get(*index))
            {
                let historical = context.bar_state == ExternalBarState::Historical;
                match name {
                    "barstate.ishistory" => return Some(PineValue::Bool(historical)),
                    "barstate.isrealtime" => return Some(PineValue::Bool(!historical)),
                    "barstate.isconfirmed" => {
                        return Some(PineValue::Bool(historical || pass.confirmed));
                    }
                    "barstate.isnew" => return Some(PineValue::Bool(context.is_new)),
                    "barstate.islast" if !historical => return Some(PineValue::Bool(true)),
                    "barstate.islastconfirmedhistory"
                        if historical
                            && state
                                .contexts
                                .as_ref()
                                .and_then(|groups| groups.get(self.bars + 1))
                                .and_then(|group| group.first())
                                .is_some_and(|next| {
                                    next.bar_state == ExternalBarState::Realtime
                                }) =>
                    {
                        return Some(PineValue::Bool(true));
                    }
                    "barstate.islastconfirmedhistory" if !historical => {
                        return Some(PineValue::Bool(false));
                    }
                    _ => {}
                }
            } else {
                match name {
                    "barstate.isconfirmed" => return Some(PineValue::Bool(pass.confirmed)),
                    "barstate.isnew" => return Some(PineValue::Bool(*index == 0)),
                    "barstate.islastconfirmedhistory" if !pass.confirmed => {
                        return Some(PineValue::Bool(false));
                    }
                    _ => {}
                }
            }
        }
        if !name.starts_with("strategy.") {
            return None;
        }
        let constant = crate::builtins::variables::eval_static_builtin_value(name);
        if constant != PineValue::Void {
            return Some(constant);
        }
        let Some(frame) = state
            .active_pass
            .as_ref()
            .map(|(_, pass)| &pass.account)
            .or_else(|| state.frames.get(self.bars))
        else {
            state.error = Some("missing account feedback".into());
            return Some(PineValue::Na);
        };
        Some(match name {
            "strategy.position_size" => PineValue::Float(frame.position_size),
            "strategy.position_avg_price" => frame
                .position_avg_price
                .map_or(PineValue::Na, PineValue::Float),
            "strategy.equity" => PineValue::Float(frame.equity),
            "strategy.initial_capital" => PineValue::Float(frame.initial_capital),
            "strategy.netprofit" => PineValue::Float(frame.netprofit),
            "strategy.openprofit" => PineValue::Float(frame.openprofit),
            _ => {
                state.error = Some(format!("account field {name}"));
                PineValue::Na
            }
        })
    }

    pub(crate) fn eval_external_call(
        &mut self,
        callee: &str,
        args: &[HirCallArg],
    ) -> Result<PineValue, RuntimeError> {
        if callee == "strategy.default_entry_qty" {
            return self.eval_strategy_default_entry_qty(args);
        }
        if callee.starts_with("strategy.risk.") {
            return if self
                .external_execution
                .as_ref()
                .is_some_and(|state| state.options.risk_rules)
            {
                Ok(PineValue::Void)
            } else {
                Err(external_error("host risk enforcement was not negotiated"))
            };
        }
        let names: &[&str] = match callee {
            "strategy.entry" | "strategy.order" => &[
                "id",
                "direction",
                "qty",
                "limit",
                "stop",
                "oca_name",
                "oca_type",
                "comment",
                "alert_message",
                "disable_alert",
            ],
            "strategy.close" => &[
                "id",
                "qty",
                "qty_percent",
                "comment",
                "alert_message",
                "disable_alert",
            ],
            "strategy.exit" => &[
                "id",
                "from_entry",
                "stop",
                "limit",
                "profit",
                "loss",
                "trail_price",
                "trail_points",
                "trail_offset",
                "qty",
                "qty_percent",
                "oca_name",
                "comment",
                "comment_profit",
                "comment_loss",
                "comment_trailing",
                "alert_message",
                "alert_profit",
                "alert_loss",
                "alert_trailing",
                "disable_alert",
            ],
            "strategy.cancel" => &["id"],
            "strategy.cancel_all" => &[],
            "strategy.close_all" => &["comment", "alert_message", "disable_alert"],
            _ => return Err(external_error(format!("order API {callee}"))),
        };
        for (index, arg) in args.iter().enumerate() {
            if arg.name.as_deref() == Some(pine_ir::OMITTED_BUILTIN_ARG) {
                continue;
            }
            if (callee == "strategy.exit"
                && (arg.name.as_deref() == Some("oca_name") || (arg.name.is_none() && index == 11)))
                || arg.name.as_deref().map_or(index >= names.len(), |name| {
                    !names.contains(&name) && name != "when"
                })
            {
                return Err(external_error(format!(
                    "unsupported external order argument {} at position {index} for {callee}",
                    arg.name.as_deref().unwrap_or("<positional>")
                )));
            }
        }
        if matches!(
            callee,
            "strategy.entry" | "strategy.close" | "strategy.close_all"
        ) && let Some(arg) = args.iter().find(|arg| arg.name.as_deref() == Some("when"))
            && self.eval_expr(&arg.value)? != PineValue::Bool(true)
        {
            return Ok(PineValue::Void);
        }
        let id = if ["strategy.close_all", "strategy.cancel_all"].contains(&callee) {
            String::new()
        } else {
            match self.eval_expr(
                call_arg_expr(args, 0, "id").ok_or_else(|| external_error("id is required"))?,
            )? {
                PineValue::String(id) if !id.is_empty() => id,
                _ => return Err(external_error("id must be a nonempty string")),
            }
        };
        let opening = matches!(callee, "strategy.entry" | "strategy.order");
        let (limit, stop) = if opening {
            (
                self.eval_optional_order_price(call_arg_expr(args, 3, "limit"))?,
                self.eval_optional_order_price(call_arg_expr(args, 4, "stop"))?,
            )
        } else {
            (None, None)
        };
        if [limit, stop]
            .into_iter()
            .flatten()
            .any(|price| !price.is_finite() || price <= 0.0)
        {
            return Err(external_error("invalid price or quantity"));
        }
        let (direction, qty, metadata) = if opening {
            let value = self.eval_expr(
                call_arg_expr(args, 1, "direction")
                    .ok_or_else(|| external_error("direction required"))?,
            )?;
            let direction = match value {
                PineValue::String(value) if value == "strategy.long" => "long",
                PineValue::String(value) if value == "strategy.short" => "short",
                _ => return Err(external_error("invalid direction")),
            };
            let metadata = self.external_order_metadata(callee, args)?;
            let qty = self.external_order_quantity(
                args,
                direction == "long",
                limit.is_none() && stop.is_none(),
            )?;
            if qty == 0.0 {
                return Ok(PineValue::Void);
            }
            (Some(direction.to_string()), Some(qty), metadata)
        } else {
            (None, None, self.external_order_metadata(callee, args)?)
        };
        let mut numbers = [None; 9];
        numbers[0] = limit;
        numbers[1] = stop;
        for (slot, name) in [
            "limit",
            "stop",
            "qty_percent",
            "qty",
            "profit",
            "loss",
            "trail_price",
            "trail_points",
            "trail_offset",
        ]
        .iter()
        .enumerate()
        {
            // Opening quantity and prices were evaluated exactly once above.
            if opening && matches!(*name, "qty" | "limit" | "stop") {
                continue;
            }
            let position = match (callee, *name) {
                ("strategy.entry" | "strategy.order", "limit") => 3,
                ("strategy.entry" | "strategy.order", "stop") => 4,
                ("strategy.entry" | "strategy.order", "qty") => 2,
                ("strategy.close", "qty") => 1,
                ("strategy.close", "qty_percent") => 2,
                ("strategy.exit", "stop") => 2,
                ("strategy.exit", "limit") => 3,
                ("strategy.exit", "qty") => 9,
                ("strategy.exit", "qty_percent") => 10,
                ("strategy.exit", "profit") => 4,
                ("strategy.exit", "loss") => 5,
                ("strategy.exit", "trail_price") => 6,
                ("strategy.exit", "trail_points") => 7,
                ("strategy.exit", "trail_offset") => 8,
                _ => usize::MAX,
            };
            let expr = call_arg_expr(args, position, name);
            if let Some(expr) = expr {
                let value = self
                    .eval_expr(expr)?
                    .as_f64()
                    .ok_or_else(|| external_error("order value must be numeric"))?;
                if !value.is_finite() || value <= 0.0 || (slot == 2 && value > 100.0) {
                    return Err(external_error("invalid price or quantity"));
                }
                numbers[slot] = Some(value);
            }
        }
        if numbers[2].is_some() && (qty.is_some() || numbers[3].is_some()) {
            return Err(external_error("choose qty or qty_percent"));
        }
        let from_entry = if callee == "strategy.exit" {
            let trail_activation = numbers[6].is_some() || numbers[7].is_some();
            if trail_activation != numbers[8].is_some()
                || (numbers[6].is_some() && numbers[7].is_some())
            {
                return Err(external_error(
                    "trailing exit requires one activation and trail_offset",
                ));
            }
            if [numbers[0], numbers[1], numbers[4], numbers[5], numbers[8]]
                .iter()
                .all(Option::is_none)
            {
                return Err(external_error(
                    "exit requires a price, distance or trailing bracket",
                ));
            }
            match call_arg_expr(args, 1, "from_entry") {
                Some(expr) => match self.eval_expr(expr)? {
                    PineValue::String(value) => Some(value),
                    _ => return Err(external_error("from_entry must be a string")),
                },
                None => None,
            }
        } else {
            None
        };
        let mut oca_name = None;
        let mut oca_type = None;
        if opening {
            if let Some(expr) = call_arg_expr(args, 5, "oca_name") {
                oca_name = Some(match self.eval_expr(expr)? {
                    PineValue::String(value) => value,
                    _ => return Err(external_error("oca_name must be a string")),
                });
            }
            if let Some(expr) = call_arg_expr(args, 6, "oca_type") {
                oca_type = Some(match self.eval_expr(expr)? {
                    PineValue::String(value) => match value.as_str() {
                        "strategy.oca.none" => "none".to_owned(),
                        "strategy.oca.cancel" => "cancel".to_owned(),
                        "strategy.oca.reduce" => "reduce".to_owned(),
                        _ => return Err(external_error("invalid OCA type")),
                    },
                    _ => return Err(external_error("invalid OCA type")),
                });
            }
        }
        let state = self.external_execution.as_mut().unwrap();
        state.intents.push(ExternalOrderIntent {
            bar_index: self.bars,
            pass_index: state.active_pass.as_ref().map(|(index, _)| *index),
            action: callee.trim_start_matches("strategy.").to_owned(),
            id,
            direction,
            qty: qty.or(numbers[3]),
            limit: numbers[0],
            stop: numbers[1],
            qty_percent: numbers[2],
            from_entry,
            profit: numbers[4],
            loss: numbers[5],
            trail_price: numbers[6],
            trail_points: numbers[7],
            trail_offset: numbers[8],
            oca_name,
            oca_type,
            metadata,
        });
        Ok(PineValue::Void)
    }
}
