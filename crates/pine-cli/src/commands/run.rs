use std::{collections::HashMap, fs, sync::Arc};

use pine_host_support::RunningAlertConfig;
use pine_runtime::{
    BarUpdate, ChartContext, HistoricalRuntime, InMemoryRequestDataProvider, MagnifierInput,
    NoRequestDataProvider, RealtimeRuntime, RequestEnvironment, RequestKey, RequestTimeframe,
    RuntimeProfile, RuntimeResult, input_calls, magnifier_input_from_json,
    public_runtime_profiled_result_json, public_runtime_result_json,
    session_window_input_from_json,
};
use pine_sema::analyze_input;

use crate::bars_csv::parse_bars_csv;
use crate::library_sources::{
    LibrarySourceSpec, analysis_input_from_paths, parse_library_source_spec,
};
use crate::usage;

mod input_overrides;
mod realtime_updates;

use input_overrides::{InputOverrideSpec, input_overrides_from_specs, parse_input_override_spec};

pub(crate) fn run(args: Vec<String>) -> Result<(), String> {
    let options = parse_options(&args)?;
    run_with_options(&options)
}

pub(crate) fn run_incremental(args: Vec<String>) -> Result<(), String> {
    let options = parse_options(&args)?;
    run_with_options_in_mode(&options, ExecutionMode::Incremental)
}

pub(crate) fn run_realtime_history(args: Vec<String>) -> Result<(), String> {
    let options = parse_options(&args)?;
    run_with_options_in_mode(&options, ExecutionMode::RealtimeHistory)
}

pub(crate) fn run_realtime_forming(args: Vec<String>) -> Result<(), String> {
    let options = parse_options(&args)?;
    run_with_options_in_mode(&options, ExecutionMode::RealtimeForming)
}

pub(crate) fn run_realtime_updates(args: Vec<String>) -> Result<(), String> {
    let (options, updates) = parse_run_options(&args, true)?;
    let path = updates.ok_or_else(|| "run-realtime-updates requires --updates".to_owned())?;
    run_with_options_in_mode(&options, ExecutionMode::RealtimeUpdates(path))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExecutionMode<'a> {
    Batch,
    Incremental,
    RealtimeHistory,
    RealtimeForming,
    RealtimeUpdates(&'a str),
}

#[derive(Debug)]
struct RunOptions {
    path: String,
    bars_path: String,
    magnifier_bars_path: Option<String>,
    standard_ohlc_path: Option<String>,
    session_windows_path: Option<String>,
    execution_times_path: Option<String>,
    strategy_properties: Option<pine_runtime::StrategyProperties>,
    chart_context: ChartContext,
    profile: bool,
    request_bars: Vec<RequestBarsSpec>,
    bar_calendars_path: Option<String>,
    currency_rates_path: Option<String>,
    library_sources: Vec<LibrarySourceSpec>,
    input_overrides: Vec<InputOverrideSpec>,
    strategy_alert_template: Option<StrategyAlertTemplateOptions>,
    strategy_running_alert: Option<StrategyRunningAlertOptions>,
}

#[derive(Debug)]
struct StrategyAlertTemplateOptions {
    template: String,
    index: usize,
}

#[derive(Debug)]
struct StrategyRunningAlertOptions {
    config: RunningAlertConfig,
    index: usize,
}

#[derive(Debug)]
struct RequestBarsSpec {
    key: RequestKey,
    path: String,
}

fn run_with_options(options: &RunOptions) -> Result<(), String> {
    run_with_options_in_mode(options, ExecutionMode::Batch)
}

fn run_with_options_in_mode(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
) -> Result<(), String> {
    println!(
        "{}",
        run_output_with_options_in_mode(options, execution_mode)?
    );
    Ok(())
}

#[cfg(test)]
fn run_output_with_options(options: &RunOptions) -> Result<String, String> {
    run_output_with_options_in_mode(options, ExecutionMode::Batch)
}

fn run_output_with_options_in_mode(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
) -> Result<String, String> {
    if options.profile
        && (options.strategy_alert_template.is_some() || options.strategy_running_alert.is_some())
    {
        return Err("strategy alert rendering cannot be combined with --profile".to_owned());
    }
    if let Some(template) = &options.strategy_alert_template {
        let result = run_result_with_options_in_mode(options, execution_mode)?;
        return render_strategy_alert_template(&result, template);
    }
    if let Some(running_alert) = &options.strategy_running_alert {
        let result = run_result_with_options_in_mode(options, execution_mode)?;
        return render_strategy_running_alert(&result, running_alert);
    }
    run_json_with_options_in_mode(options, execution_mode)
}

#[cfg(test)]
fn run_json_with_options(options: &RunOptions) -> Result<String, String> {
    run_json_with_options_in_mode(options, ExecutionMode::Batch)
}

fn run_json_with_options_in_mode(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
) -> Result<String, String> {
    if options.profile {
        return run_profiled_json_with_options_in_mode(options, execution_mode);
    }
    let result = run_result_with_options_in_mode(options, execution_mode)?;
    Ok(public_runtime_result_json(&result))
}

fn run_profiled_json_with_options_in_mode(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
) -> Result<String, String> {
    let (result, profile) = match execution_mode {
        ExecutionMode::Batch | ExecutionMode::Incremental => {
            run_historical(options, execution_mode, |runtime| {
                (runtime.result(), runtime.profile())
            })?
        }
        _ => run_realtime(options, execution_mode)?,
    };
    Ok(public_runtime_profiled_result_json(&result, &profile))
}

fn run_result_with_options_in_mode(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
) -> Result<RuntimeResult, String> {
    match execution_mode {
        ExecutionMode::Batch | ExecutionMode::Incremental => {
            run_historical(options, execution_mode, |runtime| runtime.result())
        }
        _ => run_realtime(options, execution_mode).map(|(result, _)| result),
    }
}

// Keep the large historical and realtime runtime values in separate stack
// frames. On Windows the combined debug frame can exhaust the CLI stack.
fn run_historical<T>(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
    finish: impl FnOnce(&HistoricalRuntime<'_>) -> T,
) -> Result<T, String> {
    let input = analysis_input_from_paths(&options.path, &options.library_sources)?;
    let source = input.root().clone();
    let analysis = analyze_input(&input);
    if !analysis.diagnostics.is_empty() {
        for diagnostic in analysis.diagnostics {
            eprintln!("{}", diagnostic.format(&source));
        }
        return Err("analysis failed".to_owned());
    }
    let Some(mut hir) = analysis.hir else {
        return Err("analysis did not produce executable HIR".to_owned());
    };
    if let Some(properties) = options.strategy_properties {
        properties.apply_to(&mut hir)?;
    }

    let bars_text = fs::read_to_string(&options.bars_path)
        .map_err(|err| format!("failed to read {}: {err}", options.bars_path))?;
    let bars = parse_bars_csv(&bars_text)?;
    let request_environment = request_environment_from_options(options)?;
    let input_calls = input_calls(&hir)
        .into_iter()
        .map(|input| (input.call_site_id, input))
        .collect::<HashMap<_, _>>();
    let input_overrides = input_overrides_from_specs(&options.input_overrides, &input_calls)?;
    let execution_times = execution_times_from_path(options.execution_times_path.as_deref())?;
    let magnifier = magnifier_input_from_path(options.magnifier_bars_path.as_deref())?;
    let session_windows = session_windows_from_path(options.session_windows_path.as_deref())?;
    if execution_mode == ExecutionMode::Incremental
        && let Some(execution_times) = &execution_times
        && execution_times.len() != bars.len()
    {
        return Err(format!(
            "runtime failed: execution timestamp count {} does not match bar count {}",
            execution_times.len(),
            bars.len()
        ));
    }

    let mut runtime = HistoricalRuntime::with_request_environment_and_input_overrides(
        &hir,
        request_environment,
        input_overrides,
    );
    if let Some(magnifier) = magnifier {
        runtime = runtime.with_magnifier_input(magnifier);
    }
    if let Some(session_windows) = session_windows {
        runtime = runtime
            .with_session_windows(session_windows)
            .map_err(|err| err.message)?;
    }
    match execution_times.as_deref() {
        Some(execution_times) => runtime.append_bars_with_execution_times(&bars, execution_times),
        None => runtime.append_bars(&bars),
    }
    .map_err(|err| format!("runtime failed: {}", err.message))?;
    Ok(finish(&runtime))
}

fn configured_realtime<'a>(
    create: impl FnOnce() -> RealtimeRuntime<'a>,
    magnifier: Option<MagnifierInput>,
    session_windows: Option<pine_runtime::SessionWindowInput>,
) -> Result<Box<RealtimeRuntime<'a>>, String> {
    let mut runtime = create();
    if let Some(magnifier) = magnifier {
        runtime = runtime.with_magnifier_input(magnifier);
    }
    if let Some(session_windows) = session_windows {
        runtime = runtime
            .with_session_windows(session_windows)
            .map_err(|err| err.message)?;
    }
    Ok(Box::new(runtime))
}

fn run_realtime(
    options: &RunOptions,
    execution_mode: ExecutionMode<'_>,
) -> Result<(RuntimeResult, RuntimeProfile), String> {
    let input = analysis_input_from_paths(&options.path, &options.library_sources)?;
    let source = input.root().clone();
    let analysis = analyze_input(&input);
    if !analysis.diagnostics.is_empty() {
        for diagnostic in analysis.diagnostics {
            eprintln!("{}", diagnostic.format(&source));
        }
        return Err("analysis failed".to_owned());
    }
    let Some(mut hir) = analysis.hir else {
        return Err("analysis did not produce executable HIR".to_owned());
    };
    if let Some(properties) = options.strategy_properties {
        properties.apply_to(&mut hir)?;
    }

    let bars_text = fs::read_to_string(&options.bars_path)
        .map_err(|err| format!("failed to read {}: {err}", options.bars_path))?;
    let bars = parse_bars_csv(&bars_text)?;
    let request_environment = request_environment_from_options(options)?;
    let input_calls = input_calls(&hir)
        .into_iter()
        .map(|input| (input.call_site_id, input))
        .collect::<HashMap<_, _>>();
    let input_overrides = input_overrides_from_specs(&options.input_overrides, &input_calls)?;
    let execution_times = execution_times_from_path(options.execution_times_path.as_deref())?;
    let magnifier = magnifier_input_from_path(options.magnifier_bars_path.as_deref())?;
    let session_windows = session_windows_from_path(options.session_windows_path.as_deref())?;
    if let Some(execution_times) = &execution_times
        && execution_times.len() != bars.len()
    {
        return Err(format!(
            "runtime failed: execution timestamp count {} does not match bar count {}",
            execution_times.len(),
            bars.len()
        ));
    }

    let (history, forming) = if execution_mode == ExecutionMode::RealtimeForming {
        let (last, history) = bars.split_last().ok_or_else(|| {
            "runtime failed: realtime forming requires at least one bar".to_owned()
        })?;
        (history, Some(last))
    } else {
        (bars.as_slice(), None)
    };
    let mut runtime = configured_realtime(
        || {
            RealtimeRuntime::with_request_environment_and_input_overrides(
                &hir,
                request_environment,
                input_overrides,
            )
        },
        magnifier,
        session_windows,
    )?;
    runtime
        .prepare_magnifier_chart_bar_count(history.len())
        .map_err(|err| format!("runtime failed: {}", err.message))?;
    if let ExecutionMode::RealtimeUpdates(path) = execution_mode {
        let json =
            fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
        realtime_updates::replay(&mut runtime, history, execution_times.as_deref(), &json)?;
        return Ok((runtime.result(), runtime.profile()));
    }
    if let Some(last) = forming {
        let confirmed_execution_time = execution_times
            .as_ref()
            .and_then(|values| values.last().copied());
        let preview = if options.standard_ohlc_path.is_some() {
            // The standard-price provider keys its observations by the
            // exact synthetic chart update. Keep its existing lookup key.
            pine_runtime::Bar {
                time: last.time,
                open: last.open + 3.0,
                high: last.high + 9.0,
                low: last.low - 7.0,
                close: last.close + 5.0,
                volume: last.volume + 11.0,
            }
        } else {
            // A pending order can fill on the first observed close and
            // survive rollback. Only the open is known at this point.
            pine_runtime::Bar {
                time: last.time,
                open: last.open,
                high: last.open,
                low: last.open,
                close: last.open,
                volume: 0.0,
            }
        };
        let observe = |runtime: &mut RealtimeRuntime<'_>, update, execution_time| {
            runtime
                .update_with_context_without_output(
                    update,
                    pine_runtime::RealtimeUpdateContext {
                        execution_time,
                        opening_update: None,
                    },
                )
                .map_err(|err| format!("runtime failed: {}", err.message))
        };
        // The endpoint is already known while loading the closed prefix.
        // Only the first observation is available to the opening execution.
        runtime
            .seed_with_update(
                history,
                execution_times
                    .as_deref()
                    .map(|times| &times[..history.len()]),
                BarUpdate::forming(preview),
                pine_runtime::RealtimeUpdateContext {
                    execution_time: confirmed_execution_time.map(|time| time.saturating_sub(2)),
                    opening_update: Some(true),
                },
            )
            .map_err(|err| format!("runtime failed: {}", err.message))?;
        let preview_time = confirmed_execution_time.map(|time| time.saturating_sub(1));
        if options.standard_ohlc_path.is_some() {
            observe(&mut runtime, BarUpdate::forming(*last), preview_time)?;
        } else {
            // A CSV specifies the completed range, not a feed of observed
            // ticks. Infer crossings once, between the open and confirmation.
            runtime
                .preview_inferred_ohlc(*last, preview_time)
                .map_err(|err| format!("runtime failed: {}", err.message))?;
        }
        observe(
            &mut runtime,
            BarUpdate::confirmed(*last),
            confirmed_execution_time,
        )?;
    } else {
        match execution_times.as_deref() {
            Some(times) => {
                runtime.seed_historical_with_execution_times_without_output(history, times)
            }
            None => runtime.seed_historical_without_output(history),
        }
        .map_err(|err| format!("runtime failed: {}", err.message))?;
    }
    Ok((runtime.confirmed_result(), runtime.confirmed_profile()))
}

fn render_strategy_alert_template(
    result: &RuntimeResult,
    template: &StrategyAlertTemplateOptions,
) -> Result<String, String> {
    let strategy = result
        .strategy
        .as_ref()
        .ok_or_else(|| "runtime result does not contain strategy alerts".to_owned())?;
    let alert = strategy.alerts.get(template.index).ok_or_else(|| {
        format!(
            "strategy alert index {} is out of range for {} alert(s)",
            template.index,
            strategy.alerts.len()
        )
    })?;
    pine_runtime::render_strategy_order_fill_alert_template(&template.template, alert)
        .map_err(|err| err.to_string())
}

fn render_strategy_running_alert(
    result: &RuntimeResult,
    running_alert: &StrategyRunningAlertOptions,
) -> Result<String, String> {
    let strategy = result
        .strategy
        .as_ref()
        .ok_or_else(|| "runtime result does not contain strategy alerts".to_owned())?;
    let alert = strategy.alerts.get(running_alert.index).ok_or_else(|| {
        format!(
            "strategy alert index {} is out of range for {} alert(s)",
            running_alert.index,
            strategy.alerts.len()
        )
    })?;
    pine_host_support::render_strategy_order_fill_running_alert(&running_alert.config, alert)
        .map_err(|err| err.to_string())
}

fn parse_options(args: &[String]) -> Result<RunOptions, String> {
    parse_run_options(args, false).map(|(options, _)| options)
}

fn parse_run_options(
    args: &[String],
    allow_updates: bool,
) -> Result<(RunOptions, Option<&str>), String> {
    let mut updates = None;
    let Some(path) = args.first() else {
        return Err(usage());
    };
    let mut options = RunOptions {
        path: path.clone(),
        bars_path: String::new(),
        magnifier_bars_path: None,
        standard_ohlc_path: None,
        session_windows_path: None,
        execution_times_path: None,
        strategy_properties: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };
    let mut strategy_alert_template = None;
    let mut strategy_running_alert_template = None;
    let mut running_alert_script_snapshot_id = None;
    let mut running_alert_symbol = None;
    let mut running_alert_timeframe = None;
    let mut strategy_alert_index = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--strategy-properties" => {
                index += 1;
                super::load_strategy_properties(
                    &mut options.strategy_properties,
                    args.get(index).ok_or_else(usage)?,
                )?;
            }
            "--updates" if allow_updates => {
                index += 1;
                let value = args.get(index).ok_or_else(usage)?;
                if value.trim().is_empty() || updates.replace(value.as_str()).is_some() {
                    return Err("expected one nonempty --updates path".to_owned());
                }
            }
            "--chart-type" => {
                index += 1;
                let value = args.get(index).ok_or_else(usage)?;
                options.chart_context = options
                    .chart_context
                    .clone()
                    .with_chart_type(pine_runtime::ChartType::parse(value)?);
            }
            "--standard-ohlc" => {
                index += 1;
                options.standard_ohlc_path = Some(args.get(index).ok_or_else(usage)?.clone());
            }
            "--bars" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                options.bars_path = value.clone();
            }
            "--magnifier-bars" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                if value.trim().is_empty() {
                    return Err("magnifier bars path must not be empty".to_owned());
                }
                options.magnifier_bars_path = Some(value.clone());
            }
            "--session-windows" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                if value.trim().is_empty() {
                    return Err("session windows path must not be empty".to_owned());
                }
                options.session_windows_path = Some(value.clone());
            }
            "--execution-times" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                if value.trim().is_empty() {
                    return Err("execution times path must not be empty".to_owned());
                }
                options.execution_times_path = Some(value.clone());
            }
            "--profile" => {
                options.profile = true;
            }
            "--chart-symbol" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                if value.trim().is_empty() {
                    return Err("chart symbol must not be empty".to_owned());
                }
                options.chart_context = options.chart_context.clone().with_symbol(value.trim());
            }
            "--chart-currency" => {
                index += 1;
                let value = args.get(index).ok_or_else(usage)?;
                options.chart_context = options
                    .chart_context
                    .clone()
                    .with_currency(value.trim())
                    .map_err(str::to_owned)?;
            }
            "--chart-timeframe" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                let timeframe =
                    RequestTimeframe::parse(value).map_err(|error| error.to_string())?;
                options.chart_context = options.chart_context.clone().with_timeframe(timeframe);
            }
            "--chart-quantity-precision" => {
                index += 1;
                let value = args.get(index).ok_or_else(usage)?;
                let precision = value.parse::<u32>().map_err(|_| {
                    "chart quantity precision must be an integer between 0 and 9".to_owned()
                })?;
                options.chart_context = options
                    .chart_context
                    .with_quantity_precision(precision)
                    .map_err(str::to_owned)?;
            }
            "--chart-quantity-step" | "--chart-min-contract" => {
                let key = args[index].as_str();
                index += 1;
                let value = args.get(index).ok_or_else(usage)?;
                options.chart_context = if key == "--chart-quantity-step" {
                    options.chart_context.with_quantity_step(value)
                } else {
                    options.chart_context.with_min_contract(value)
                }
                .map_err(str::to_owned)?;
            }
            "--chart-point-value" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(usage)?
                    .parse::<f64>()
                    .map_err(|_| "chart pointValue must be numeric".to_owned())?;
                options.chart_context = options
                    .chart_context
                    .with_point_value(value)
                    .map_err(str::to_owned)?;
            }
            "--chart-price-grid" => {
                index += 1;
                let value = args.get(index).ok_or_else(usage)?;
                let (min_move, price_scale) = value
                    .split_once('/')
                    .ok_or("chart price grid must be MIN_MOVE/PRICE_SCALE")?;
                options.chart_context = options
                    .chart_context
                    .clone()
                    .with_price_grid(
                        min_move
                            .parse()
                            .map_err(|_| "chart minMove must be a positive integer")?,
                        price_scale
                            .parse()
                            .map_err(|_| "chart priceScale must be a positive integer")?,
                    )
                    .map_err(str::to_owned)?;
            }
            "--render-strategy-order-alert-template" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                strategy_alert_template = Some(value.clone());
            }
            "--render-strategy-running-alert" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                strategy_running_alert_template = Some(value.clone());
            }
            "--running-alert-script-snapshot-id" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                running_alert_script_snapshot_id = Some(value.clone());
            }
            "--running-alert-symbol" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                running_alert_symbol = Some(value.clone());
            }
            "--running-alert-timeframe" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                running_alert_timeframe = Some(value.clone());
            }
            "--strategy-alert-index" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                strategy_alert_index = Some(parse_strategy_alert_index(value)?);
            }
            "--bar-calendars" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                options.bar_calendars_path = Some(value.clone());
            }
            "--currency-rates" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                options.currency_rates_path = Some(value.clone());
            }
            "--request-bars" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                options.request_bars.push(parse_request_bars_spec(value)?);
            }
            "--library-source" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                options
                    .library_sources
                    .push(parse_library_source_spec(value)?);
            }
            "--input-override" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(usage());
                };
                options
                    .input_overrides
                    .push(parse_input_override_spec(value)?);
            }
            _ => return Err(usage()),
        }
        index += 1;
    }
    if options.bars_path.is_empty() {
        return Err(usage());
    }
    if strategy_alert_template.is_some() && strategy_running_alert_template.is_some() {
        return Err(usage());
    }
    options.strategy_alert_template = match (strategy_alert_template, &strategy_alert_index) {
        (None, _) => None,
        (Some(template), Some(index)) => Some(StrategyAlertTemplateOptions {
            template,
            index: *index,
        }),
        (Some(_), None) => return Err(usage()),
    };
    options.strategy_running_alert = if options.strategy_alert_template.is_some() {
        if strategy_running_alert_template.is_some()
            || running_alert_script_snapshot_id.is_some()
            || running_alert_symbol.is_some()
            || running_alert_timeframe.is_some()
        {
            return Err(usage());
        }
        None
    } else {
        match (
            strategy_running_alert_template,
            running_alert_script_snapshot_id,
            running_alert_symbol,
            running_alert_timeframe,
            strategy_alert_index,
        ) {
            (None, None, None, None, None) => None,
            (
                Some(template),
                Some(script_snapshot_id),
                Some(symbol),
                Some(timeframe),
                Some(index),
            ) => Some(StrategyRunningAlertOptions {
                config: RunningAlertConfig::new_strategy_order_fills(
                    script_snapshot_id,
                    symbol,
                    timeframe,
                    template,
                ),
                index,
            }),
            _ => return Err(usage()),
        }
    };
    Ok((options, updates))
}

fn parse_strategy_alert_index(value: &str) -> Result<usize, String> {
    value
        .parse()
        .map_err(|_| "strategy alert index must be a non-negative integer".to_owned())
}

fn execution_times_from_path(path: Option<&str>) -> Result<Option<Vec<i64>>, String> {
    let Some(path) = path else {
        return Ok(None);
    };
    let text = fs::read_to_string(path)
        .map_err(|err| format!("failed to read execution times {path}: {err}"))?;
    parse_execution_times(&text).map(Some)
}

fn parse_execution_times(text: &str) -> Result<Vec<i64>, String> {
    let mut execution_times = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let value = line.trim();
        if value.is_empty()
            || (index == 0 && matches!(value, "execution_time" | "execution_timestamp" | "timenow"))
        {
            continue;
        }
        let execution_time = value.parse::<i64>().map_err(|_| {
            format!(
                "invalid execution timestamp `{value}` on line {}: expected one integer millisecond timestamp per line",
                index + 1
            )
        })?;
        execution_times.push(execution_time);
    }
    Ok(execution_times)
}

fn parse_request_bars_spec(spec: &str) -> Result<RequestBarsSpec, String> {
    let Some((key, path)) = spec.split_once('=') else {
        return Err("request bars must use SYMBOL:TIMEFRAME=path.csv".to_owned());
    };
    if path.trim().is_empty() {
        return Err("request bars path must not be empty".to_owned());
    }
    let Some((symbol, timeframe)) = key.rsplit_once(':') else {
        return Err("request bars key must use SYMBOL:TIMEFRAME".to_owned());
    };
    if symbol.trim().is_empty() {
        return Err("request bars symbol must not be empty".to_owned());
    }
    let timeframe = RequestTimeframe::parse(timeframe).map_err(|err| err.to_string())?;
    Ok(RequestBarsSpec {
        key: RequestKey::new(symbol.trim(), timeframe),
        path: path.to_owned(),
    })
}

fn request_environment_from_specs(
    specs: &[RequestBarsSpec],
    chart_context: ChartContext,
    calendars_path: Option<&str>,
) -> Result<RequestEnvironment, String> {
    let environment = if specs.is_empty() {
        RequestEnvironment::new(chart_context, Arc::new(NoRequestDataProvider))
    } else {
        let mut streams = Vec::with_capacity(specs.len());
        for spec in specs {
            let text = fs::read_to_string(&spec.path)
                .map_err(|err| format!("failed to read {}: {err}", spec.path))?;
            streams.push((spec.key.clone(), parse_bars_csv(&text)?));
        }
        let provider =
            InMemoryRequestDataProvider::from_streams(streams).map_err(|err| err.to_string())?;
        RequestEnvironment::new(chart_context, Arc::new(provider))
    };
    match calendars_path {
        Some(path) => {
            let json =
                fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
            let calendars =
                pine_runtime::bar_calendars_from_json(&json).map_err(|err| err.to_string())?;
            Ok(environment.with_bar_calendars(Arc::new(calendars)))
        }
        None => Ok(environment),
    }
}

fn request_environment_from_options(options: &RunOptions) -> Result<RequestEnvironment, String> {
    let environment = request_environment_from_specs(
        &options.request_bars,
        options.chart_context.clone(),
        options.bar_calendars_path.as_deref(),
    )?;
    let environment = if let Some(path) = &options.standard_ohlc_path {
        let text =
            fs::read_to_string(path).map_err(|error| format!("failed to read {path}: {error}"))?;
        environment
            .with_standard_ohlc_provider(Arc::new(pine_runtime::standard_ohlc_from_json(&text)?))
    } else {
        environment
    };
    match &options.currency_rates_path {
        Some(path) => {
            let text = fs::read_to_string(path)
                .map_err(|error| format!("failed to read {path}: {error}"))?;
            let rates =
                pine_runtime::currency_rates_from_json(&text).map_err(|error| error.to_string())?;
            Ok(environment.with_currency_rates(Arc::new(rates)))
        }
        None => Ok(environment),
    }
}

fn magnifier_input_from_path(path: Option<&str>) -> Result<Option<MagnifierInput>, String> {
    let Some(path) = path else {
        return Ok(None);
    };
    let text = fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    magnifier_input_from_json(&text).map(Some)
}

fn session_windows_from_path(
    path: Option<&str>,
) -> Result<Option<pine_runtime::SessionWindowInput>, String> {
    let Some(path) = path else {
        return Ok(None);
    };
    let text = fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    session_window_input_from_json(&text).map(Some)
}

#[cfg(test)]
mod tests;
