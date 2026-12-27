use pine_runtime::{
    BarUpdate, OutputRetention, RealtimeRuntime, RealtimeUpdateContext, RequestKey,
    RequestTimeframe, RuntimeReplica, ValueWhenLimits, public_runtime_changes_json,
    runtime_changes_from_json, runtime_result_from_json, session_window_input_from_json,
};
use serde_json::Value;
use wasm_bindgen::prelude::*;

use crate::input_overrides::input_overrides_from_json;
use crate::request_bars::{
    bar_from_json, execution_times_from_json, request_environment_and_execution_times_from_json,
};
use crate::run::{WasmProgram, parse_bars_csv};

pub(crate) const REALTIME_SESSION_SCHEMA_VERSION: u32 = 1;

#[wasm_bindgen(js_name = realtimeSessionSchemaVersion)]
pub fn realtime_session_schema_version() -> u32 {
    REALTIME_SESSION_SCHEMA_VERSION
}

#[wasm_bindgen(js_name = realtimeRequestFeedSchemaVersion)]
pub fn realtime_request_feed_schema_version() -> u32 {
    pine_runtime::REALTIME_REQUEST_FEED_SCHEMA_VERSION
}

#[wasm_bindgen(js_name = runtimeChangesSchemaVersion)]
pub fn runtime_changes_schema_version() -> u32 {
    pine_runtime::PUBLIC_RUNTIME_CHANGES_SCHEMA_VERSION
}

#[wasm_bindgen(js_name = RealtimeSession)]
pub struct WasmRealtimeSession {
    runtime: RealtimeRuntime<'static>,
    seeded: bool,
}

#[wasm_bindgen(js_name = RuntimeReplica)]
pub struct WasmRuntimeReplica {
    inner: RuntimeReplica,
}

impl WasmRealtimeSession {
    pub(crate) fn from_program(
        hir: pine_runtime::PreparedProgram,
        request_bars_json: &str,
        input_overrides_json: &str,
    ) -> Result<Self, String> {
        let request_json = if request_bars_json.trim().is_empty() {
            "{}"
        } else {
            request_bars_json
        };
        let overrides_json = if input_overrides_json.trim().is_empty() {
            "{}"
        } else {
            input_overrides_json
        };
        let parsed = request_environment_and_execution_times_from_json(request_json)?;
        if parsed.execution_times.is_some() {
            return Err(
                "realtime session request bars must not include `$executionTimes`; pass them to seedWithExecutionTimes"
                    .to_owned(),
            );
        }
        let input_overrides = input_overrides_from_json(overrides_json, &hir)?;
        let mut runtime =
            RealtimeRuntime::from_prepared_with_request_environment_and_input_overrides(
                &hir,
                parsed.environment,
                input_overrides,
            );
        if let Some(magnifier) = parsed.magnifier {
            runtime = runtime.with_magnifier_input(magnifier);
        }
        if let Some(session_windows) = parsed.session_windows {
            runtime = runtime
                .with_session_windows(session_windows)
                .map_err(|err| err.message)?;
        }
        Ok(Self {
            runtime,
            seeded: false,
        })
    }

    fn require_seeded(&self) -> Result<(), String> {
        if self.seeded {
            Ok(())
        } else {
            Err("realtime session must be seeded before updates".to_owned())
        }
    }

    pub(crate) fn seed_internal(
        &mut self,
        bars_csv: &str,
        execution_times: Option<&[i64]>,
    ) -> Result<String, String> {
        self.seed_state_internal(bars_csv, execution_times)?;
        Ok(crate::snapshot::result_view_snapshot_json(
            &self.runtime.result_view(),
        ))
    }

    pub(crate) fn seed_state_internal(
        &mut self,
        bars_csv: &str,
        execution_times: Option<&[i64]>,
    ) -> Result<(), String> {
        if self.seeded {
            return Err("realtime session history has already been seeded".to_owned());
        }
        let bars = parse_bars_csv(bars_csv)?;
        match execution_times {
            Some(times) => self
                .runtime
                .seed_historical_with_execution_times_without_output(&bars, times),
            None => self.runtime.seed_historical_without_output(&bars),
        }
        .map_err(|err| err.message)?;
        self.seeded = true;
        Ok(())
    }

    fn seed_open_internal(
        &mut self,
        bars_csv: &str,
        options_json: Option<&str>,
    ) -> Result<(), String> {
        if self.seeded {
            return Err("realtime session history has already been seeded".to_owned());
        }
        let value: Value = serde_json::from_str(options_json.unwrap_or("{}"))
            .map_err(|err| format!("open seed options must be a JSON object: {err}"))?;
        let options = value
            .as_object()
            .ok_or_else(|| "open seed options must be a JSON object".to_owned())?;
        if let Some(field) = options
            .keys()
            .find(|key| !matches!(key.as_str(), "executionTimes" | "openingUpdate"))
        {
            return Err(format!("open seed options have unknown field `{field}`"));
        }
        let times = crate::request_bars::parse_execution_times(options.get("executionTimes"))?;
        let opening = options
            .get("openingUpdate")
            .map(|v| {
                v.as_bool()
                    .ok_or_else(|| "openingUpdate must be a bool".to_owned())
            })
            .transpose()?
            .unwrap_or(true);
        let bars = parse_bars_csv(bars_csv)?;
        self.runtime
            .seed_open_without_output(&bars, times.as_deref(), opening)
            .map_err(|err| err.message)?;
        self.seeded = true;
        Ok(())
    }

    pub(crate) fn replay_internal(
        &mut self,
        bars_csv: &str,
        execution_times: Option<&[i64]>,
    ) -> Result<String, String> {
        self.require_seeded()?;
        let bars = parse_bars_csv(bars_csv)?;
        match execution_times {
            Some(times) => self
                .runtime
                .replay_historical_with_execution_times_without_output(&bars, times),
            None => self.runtime.replay_historical_without_output(&bars),
        }
        .map_err(|err| err.message)?;
        Ok(crate::snapshot::result_view_snapshot_json(
            &self.runtime.result_view(),
        ))
    }

    pub(crate) fn correct_internal(
        &mut self,
        from_time: i64,
        bars_csv: &str,
        execution_times: Option<&[i64]>,
    ) -> Result<String, String> {
        self.require_seeded()?;
        let bars = parse_bars_csv(bars_csv)?;
        match execution_times {
            Some(times) => self
                .runtime
                .correct_historical_with_execution_times_without_output(from_time, &bars, times),
            None => self
                .runtime
                .correct_historical_without_output(from_time, &bars),
        }
        .map_err(|err| err.message)?;
        Ok(crate::snapshot::result_view_snapshot_json(
            &self.runtime.result_view(),
        ))
    }

    fn parse_from_time(from_time: f64) -> Result<i64, String> {
        if !from_time.is_finite() || from_time.fract() != 0.0 {
            return Err("fromTime must be an integer millisecond timestamp".to_owned());
        }
        Ok(from_time as i64)
    }

    pub(crate) fn apply_chart_update(
        &mut self,
        bar_json: &str,
        context_json: &str,
        forming: bool,
        changes: bool,
    ) -> Result<String, String> {
        self.require_seeded()?;
        let bar = bar_from_json(bar_json)?;
        let context = context_from_json(context_json)?;
        let update = if forming {
            BarUpdate::forming(bar)
        } else {
            BarUpdate::confirmed(bar)
        };
        let output = if changes {
            let changes = self
                .runtime
                .apply_update_with_context_ref(update, context)
                .map_err(|err| err.message)?;
            public_runtime_changes_json(changes)
        } else {
            self.runtime
                .update_with_context_without_output(update, context)
                .map_err(|err| err.message)?;
            crate::snapshot::result_view_snapshot_json(&self.runtime.result_view())
        };
        Ok(output)
    }

    pub(crate) fn apply_request_update(
        &mut self,
        symbol: &str,
        timeframe: &str,
        bar_json: &str,
        forming: bool,
    ) -> Result<String, String> {
        self.require_seeded()?;
        let timeframe = RequestTimeframe::parse(timeframe).map_err(|err| err.to_string())?;
        let key = RequestKey::new(symbol, timeframe);
        let bar = bar_from_json(bar_json)?;
        let update = if forming {
            BarUpdate::forming(bar)
        } else {
            BarUpdate::confirmed(bar)
        };
        match self
            .runtime
            .apply_request_update_ref(key, update)
            .map_err(|err| err.message)?
        {
            Some(changes) => Ok(public_runtime_changes_json(changes)),
            None => Ok("null".to_owned()),
        }
    }

    pub(crate) fn apply_request_feed_updates_json(&mut self, updates: &str) -> Result<(), String> {
        self.require_seeded()?;
        let updates: Vec<pine_runtime::RequestFeedUpdate> =
            serde_json::from_str(updates).map_err(|error| error.to_string())?;
        self.runtime
            .apply_request_feed_updates(&updates)
            .map_err(|error| error.message)
    }

    pub(crate) fn request_bar_close_json(
        &self,
        symbol: &str,
        timeframe: &str,
        open_time: &str,
    ) -> Result<String, String> {
        let timeframe = RequestTimeframe::parse(timeframe).map_err(|error| error.to_string())?;
        let open_time =
            serde_json::from_str::<i64>(open_time).map_err(|error| error.to_string())?;
        self.runtime
            .request_bar_close(&RequestKey::new(symbol, timeframe), open_time)
            .map(|close| close.to_string())
            .map_err(|error| error.message)
    }
}

#[wasm_bindgen]
impl WasmRealtimeSession {
    /// Limit logical valuewhen events, including requested-context checkpoints.
    /// Passing null/undefined restores unlimited aggregate retention.
    #[wasm_bindgen(js_name = setValueWhenLimit)]
    pub fn set_valuewhen_limit(&mut self, max_values: JsValue) -> Result<(), JsValue> {
        let max_retained_values = if max_values.is_null() || max_values.is_undefined() {
            None
        } else {
            let value = max_values.as_f64().ok_or_else(|| {
                JsValue::from_str(
                    "maxValues must be a nonnegative safe integer that fits this platform",
                )
            })?;
            if !value.is_finite()
                || value < 0.0
                || value.fract() != 0.0
                || value > 9_007_199_254_740_991.0
            {
                return Err(JsValue::from_str(
                    "maxValues must be a nonnegative safe integer that fits this platform",
                ));
            }
            Some(usize::try_from(value as u64).map_err(|_| {
                JsValue::from_str(
                    "maxValues must be a nonnegative safe integer that fits this platform",
                )
            })?)
        };
        self.runtime
            .set_valuewhen_limits(ValueWhenLimits {
                max_retained_values,
            })
            .map_err(|error| JsValue::from_str(&error.message))
    }

    #[wasm_bindgen(js_name = valueWhenLimit)]
    pub fn valuewhen_limit(&self) -> Option<usize> {
        self.runtime.valuewhen_limits().max_retained_values
    }

    #[wasm_bindgen(js_name = valueWhenRetainedValues)]
    pub fn valuewhen_retained_values(&self) -> usize {
        self.runtime.valuewhen_retained_values()
    }

    #[wasm_bindgen(js_name = confirmedValueWhenRetainedValues)]
    pub fn confirmed_valuewhen_retained_values(&self) -> usize {
        self.runtime.confirmed_valuewhen_retained_values()
    }

    #[wasm_bindgen(js_name = seedState)]
    pub fn seed_state(&mut self, bars_csv: &str) -> Result<(), JsValue> {
        self.seed_state_internal(bars_csv, None)
            .map_err(|err| JsValue::from_str(&err))
    }

    /// Load history and one forming row. Optional JSON fields are
    /// executionTimes (one per row) and openingUpdate (default true).
    #[wasm_bindgen(js_name = seedOpen)]
    pub fn seed_open(
        &mut self,
        bars_csv: &str,
        options_json: Option<String>,
    ) -> Result<String, JsValue> {
        self.seed_open_state(bars_csv, options_json)?;
        Ok(crate::snapshot::result_view_snapshot_json(
            &self.runtime.result_view(),
        ))
    }

    /// Like seedOpen without constructing a snapshot.
    #[wasm_bindgen(js_name = seedOpenState)]
    pub fn seed_open_state(
        &mut self,
        bars_csv: &str,
        options_json: Option<String>,
    ) -> Result<(), JsValue> {
        self.seed_open_internal(bars_csv, options_json.as_deref())
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = seedStateWithExecutionTimes)]
    pub fn seed_state_with_execution_times(
        &mut self,
        bars_csv: &str,
        execution_times_json: &str,
    ) -> Result<(), JsValue> {
        let times = execution_times_from_json(execution_times_json)
            .map_err(|err| JsValue::from_str(&err))?;
        self.seed_state_internal(bars_csv, Some(&times))
            .map_err(|err| JsValue::from_str(&err))
    }
    #[wasm_bindgen(js_name = seed)]
    pub fn seed(&mut self, bars_csv: &str) -> Result<String, JsValue> {
        self.seed_internal(bars_csv, None)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = seedWithExecutionTimes)]
    pub fn seed_with_execution_times(
        &mut self,
        bars_csv: &str,
        execution_times_json: &str,
    ) -> Result<String, JsValue> {
        let times = execution_times_from_json(execution_times_json)
            .map_err(|err| JsValue::from_str(&err))?;
        self.seed_internal(bars_csv, Some(&times))
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = replay)]
    pub fn replay(&mut self, bars_csv: &str) -> Result<String, JsValue> {
        self.replay_internal(bars_csv, None)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = replayWithExecutionTimes)]
    pub fn replay_with_execution_times(
        &mut self,
        bars_csv: &str,
        execution_times_json: &str,
    ) -> Result<String, JsValue> {
        let times = execution_times_from_json(execution_times_json)
            .map_err(|err| JsValue::from_str(&err))?;
        self.replay_internal(bars_csv, Some(&times))
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = correct)]
    pub fn correct(&mut self, from_time: f64, bars_csv: &str) -> Result<String, JsValue> {
        let from_time = Self::parse_from_time(from_time).map_err(|err| JsValue::from_str(&err))?;
        self.correct_internal(from_time, bars_csv, None)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = correctWithExecutionTimes)]
    pub fn correct_with_execution_times(
        &mut self,
        from_time: f64,
        bars_csv: &str,
        execution_times_json: &str,
    ) -> Result<String, JsValue> {
        let from_time = Self::parse_from_time(from_time).map_err(|err| JsValue::from_str(&err))?;
        let times = execution_times_from_json(execution_times_json)
            .map_err(|err| JsValue::from_str(&err))?;
        self.correct_internal(from_time, bars_csv, Some(&times))
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = applyForming)]
    pub fn apply_forming(&mut self, bar_json: &str) -> Result<String, JsValue> {
        self.apply_forming_with_context(bar_json, "{}")
    }

    #[wasm_bindgen(js_name = applyFormingWithContext)]
    pub fn apply_forming_with_context(
        &mut self,
        bar_json: &str,
        context_json: &str,
    ) -> Result<String, JsValue> {
        self.apply_chart_update(bar_json, context_json, true, true)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = applyConfirmed)]
    pub fn apply_confirmed(&mut self, bar_json: &str) -> Result<String, JsValue> {
        self.apply_confirmed_with_context(bar_json, "{}")
    }

    #[wasm_bindgen(js_name = applyConfirmedWithContext)]
    pub fn apply_confirmed_with_context(
        &mut self,
        bar_json: &str,
        context_json: &str,
    ) -> Result<String, JsValue> {
        self.apply_chart_update(bar_json, context_json, false, true)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = updateForming)]
    pub fn update_forming(&mut self, bar_json: &str) -> Result<String, JsValue> {
        self.update_forming_with_context(bar_json, "{}")
    }

    #[wasm_bindgen(js_name = updateFormingWithContext)]
    pub fn update_forming_with_context(
        &mut self,
        bar_json: &str,
        context_json: &str,
    ) -> Result<String, JsValue> {
        self.apply_chart_update(bar_json, context_json, true, false)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = updateConfirmed)]
    pub fn update_confirmed(&mut self, bar_json: &str) -> Result<String, JsValue> {
        self.update_confirmed_with_context(bar_json, "{}")
    }

    #[wasm_bindgen(js_name = updateConfirmedWithContext)]
    pub fn update_confirmed_with_context(
        &mut self,
        bar_json: &str,
        context_json: &str,
    ) -> Result<String, JsValue> {
        self.apply_chart_update(bar_json, context_json, false, false)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = applyRequestForming)]
    pub fn apply_request_forming(
        &mut self,
        symbol: &str,
        timeframe: &str,
        bar_json: &str,
    ) -> Result<String, JsValue> {
        self.apply_request_update(symbol, timeframe, bar_json, true)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = applyRequestConfirmed)]
    pub fn apply_request_confirmed(
        &mut self,
        symbol: &str,
        timeframe: &str,
        bar_json: &str,
    ) -> Result<String, JsValue> {
        self.apply_request_update(symbol, timeframe, bar_json, false)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(js_name = applyRequestFeedUpdates)]
    pub fn apply_request_feed_updates(&mut self, updates_json: &str) -> Result<(), JsValue> {
        self.apply_request_feed_updates_json(updates_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = requestBarClose)]
    pub fn request_bar_close(
        &self,
        symbol: &str,
        timeframe: &str,
        open_time_json: &str,
    ) -> Result<String, JsValue> {
        self.request_bar_close_json(symbol, timeframe, open_time_json)
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = replica)]
    pub fn replica(&self) -> WasmRuntimeReplica {
        WasmRuntimeReplica {
            inner: self.runtime.replica(),
        }
    }

    #[wasm_bindgen(js_name = streamSnapshot)]
    pub fn stream_snapshot(&self) -> String {
        crate::snapshot::stream_snapshot_json(
            &self.runtime.result_view(),
            self.runtime.revision(),
            self.runtime.display_origin(),
        )
    }

    #[wasm_bindgen(js_name = setOutputRetention)]
    pub fn set_output_retention(&mut self, keep_confirmed_bars: u32) {
        self.runtime
            .set_output_retention(OutputRetention::keep_confirmed_bars(
                keep_confirmed_bars as usize,
            ));
    }

    #[wasm_bindgen(js_name = clearOutputRetention)]
    pub fn clear_output_retention(&mut self) {
        self.runtime
            .set_output_retention(OutputRetention::unlimited());
    }

    #[wasm_bindgen(js_name = extendSessionWindows)]
    pub fn extend_session_windows(&mut self, session_windows_json: &str) -> Result<(), JsValue> {
        let input = session_window_input_from_json(session_windows_json)
            .map_err(|err| JsValue::from_str(&err))?;
        self.runtime
            .extend_session_windows(input)
            .map_err(|err| JsValue::from_str(&err.message))
    }

    #[wasm_bindgen(js_name = result)]
    pub fn result(&self) -> String {
        crate::snapshot::result_view_snapshot_json(&self.runtime.result_view())
    }

    /// Total top-level and strategy diagnostics in the current complete result.
    #[wasm_bindgen(getter, js_name = resultDiagnosticCount)]
    pub fn result_diagnostic_count(&self) -> usize {
        crate::snapshot_writer::diagnostic_count(&self.runtime.result_view())
    }

    /// Capture complete public UTF-8 JSON in an independent, consuming reader.
    /// The session may continue while the caller pulls the captured byte blocks.
    #[wasm_bindgen(js_name = resultChunks)]
    pub fn result_chunks(&self) -> Result<crate::SnapshotChunks, JsValue> {
        crate::snapshot_writer::snapshot_chunks(&self.runtime.result_view())
            .map_err(|error| JsValue::from_str(&error))
    }

    #[wasm_bindgen(js_name = confirmedResult)]
    pub fn confirmed_result(&self) -> String {
        crate::snapshot::result_view_snapshot_json(&self.runtime.confirmed_result_view())
    }

    #[wasm_bindgen(js_name = lastChanges)]
    pub fn last_changes(&self) -> String {
        match self.runtime.last_changes() {
            Some(changes) => public_runtime_changes_json(changes),
            None => "null".to_owned(),
        }
    }

    #[wasm_bindgen(getter, js_name = schemaVersion)]
    pub fn schema_version(&self) -> u32 {
        REALTIME_SESSION_SCHEMA_VERSION
    }

    #[wasm_bindgen(getter, js_name = isSeeded)]
    pub fn is_seeded(&self) -> bool {
        self.seeded
    }

    #[wasm_bindgen(getter, js_name = confirmedBars)]
    pub fn confirmed_bars(&self) -> usize {
        self.runtime.confirmed_bar_count()
    }

    #[wasm_bindgen(getter, js_name = lastConfirmedTime)]
    pub fn last_confirmed_time(&self) -> Option<f64> {
        self.runtime
            .last_confirmed_bar_time()
            .map(|value| value as f64)
    }

    #[wasm_bindgen(getter, js_name = formingTime)]
    pub fn forming_time(&self) -> Option<f64> {
        self.runtime.forming_bar_time().map(|value| value as f64)
    }

    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> u64 {
        self.runtime.revision()
    }

    #[wasm_bindgen(getter, js_name = displayOrigin)]
    pub fn display_origin(&self) -> usize {
        self.runtime.display_origin()
    }
}

#[wasm_bindgen]
impl WasmRuntimeReplica {
    #[wasm_bindgen(constructor)]
    pub fn new(
        result_json: &str,
        revision: u64,
        retained_from: u32,
    ) -> Result<WasmRuntimeReplica, JsValue> {
        let result =
            runtime_result_from_json(result_json).map_err(|err| JsValue::from_str(&err))?;
        Ok(Self {
            inner: RuntimeReplica::with_retained_from(result, revision, retained_from as usize),
        })
    }

    #[wasm_bindgen]
    pub fn apply(&mut self, changes_json: &str) -> Result<bool, JsValue> {
        self.apply_internal(changes_json)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen]
    pub fn result(&self) -> String {
        crate::snapshot::borrowed_snapshot_json(self.inner.result())
    }

    #[wasm_bindgen(getter, js_name = resultDiagnosticCount)]
    pub fn result_diagnostic_count(&self) -> usize {
        crate::snapshot_writer::diagnostic_count(&self.inner.result().view())
    }

    /// Capture complete JSON without consuming this replica.
    #[wasm_bindgen(js_name = resultChunks)]
    pub fn result_chunks(&self) -> Result<crate::SnapshotChunks, JsValue> {
        crate::snapshot_writer::snapshot_chunks(&self.inner.result().view())
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Consume this replica and return a reader owning its complete JSON bytes.
    #[wasm_bindgen(js_name = intoResultChunks)]
    pub fn into_result_chunks(self) -> Result<crate::SnapshotChunks, JsValue> {
        crate::snapshot_writer::snapshot_chunks(&self.inner.result().view())
            .map_err(|error| JsValue::from_str(&error))
    }

    /// Finalize this replica and return its complete output. The JavaScript
    /// handle is consumed; use `result` to keep receiving stream updates.
    #[wasm_bindgen(js_name = intoResult)]
    pub fn into_result(self) -> String {
        pine_runtime::into_public_runtime_result_json(self.inner.into_result())
    }

    #[wasm_bindgen]
    pub fn reset(
        &mut self,
        result_json: &str,
        revision: u64,
        retained_from: u32,
    ) -> Result<(), JsValue> {
        self.reset_internal(result_json, revision, retained_from)
            .map_err(|err| JsValue::from_str(&err))
    }

    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> u64 {
        self.inner.revision()
    }

    #[wasm_bindgen(getter, js_name = retainedFrom)]
    pub fn retained_from(&self) -> usize {
        self.inner.retained_from()
    }
}

impl WasmRuntimeReplica {
    pub(crate) fn apply_internal(&mut self, changes_json: &str) -> Result<bool, String> {
        let changes = runtime_changes_from_json(changes_json)?;
        self.inner.apply(&changes).map_err(|err| err.message)
    }

    pub(crate) fn reset_internal(
        &mut self,
        result_json: &str,
        revision: u64,
        retained_from: u32,
    ) -> Result<(), String> {
        let result = runtime_result_from_json(result_json)?;
        self.inner
            .reset_with_retained_from(result, revision, retained_from as usize);
        Ok(())
    }
}

#[wasm_bindgen]
impl WasmProgram {
    #[wasm_bindgen(js_name = realtimeSession)]
    pub fn realtime_session(&self) -> Result<WasmRealtimeSession, JsValue> {
        self.realtime_session_with_request_bars_and_input_overrides("{}", "{}")
    }

    #[wasm_bindgen(js_name = realtimeSessionWithRequestBars)]
    pub fn realtime_session_with_request_bars(
        &self,
        request_bars_json: &str,
    ) -> Result<WasmRealtimeSession, JsValue> {
        self.realtime_session_with_request_bars_and_input_overrides(request_bars_json, "{}")
    }

    #[wasm_bindgen(js_name = realtimeSessionWithRequestBarsAndInputOverrides)]
    pub fn realtime_session_with_request_bars_and_input_overrides(
        &self,
        request_bars_json: &str,
        input_overrides_json: &str,
    ) -> Result<WasmRealtimeSession, JsValue> {
        WasmRealtimeSession::from_program(self.hir.clone(), request_bars_json, input_overrides_json)
            .map_err(|err| JsValue::from_str(&err))
    }
}

fn context_from_json(json: &str) -> Result<RealtimeUpdateContext, String> {
    let trimmed = json.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return Ok(RealtimeUpdateContext::default());
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|err| format!("realtime update context must be a JSON object: {err}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "realtime update context must be a JSON object".to_owned())?;
    if let Some(field) = object
        .keys()
        .find(|field| !matches!(field.as_str(), "executionTime" | "openingUpdate"))
    {
        return Err(format!(
            "realtime update context has unknown field `{field}`"
        ));
    }
    let mut context = RealtimeUpdateContext::default();
    if let Some(value) = object.get("executionTime") {
        context.execution_time =
            Some(value.as_i64().ok_or_else(|| {
                "executionTime must be an integer millisecond timestamp".to_owned()
            })?);
    }
    if let Some(value) = object.get("openingUpdate") {
        context.opening_update = Some(
            value
                .as_bool()
                .ok_or_else(|| "openingUpdate must be a bool".to_owned())?,
        );
    }
    Ok(context)
}
