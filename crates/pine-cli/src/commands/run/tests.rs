use super::*;

#[test]
fn standard_ohlc_prices_are_used_in_all_cli_modes() {
    let mut options = parse_options(&[
        workspace_path("tests/fixtures/runtime/standard_ohlc/strategy.pine"),
        "--bars".into(),
        workspace_path("tests/fixtures/runtime/standard_ohlc/chart.csv"),
        "--chart-type".into(),
        "heikinashi".into(),
        "--standard-ohlc".into(),
        workspace_path("tests/fixtures/runtime/standard_ohlc/observations.json"),
        "--execution-times".into(),
        workspace_path("tests/fixtures/runtime/standard_ohlc/times.txt"),
    ])
    .unwrap();
    for mode in [
        ExecutionMode::Batch,
        ExecutionMode::Incremental,
        ExecutionMode::RealtimeHistory,
        ExecutionMode::RealtimeForming,
    ] {
        let result: serde_json::Value =
            serde_json::from_str(&run_json_with_options_in_mode(&options, mode).unwrap()).unwrap();
        assert_eq!(
            result["plots"][0]["values"],
            serde_json::json!([1000, 1001, 1002, 1003, 1004])
        );
        assert_eq!(result["strategy"]["trades"][0]["entryPrice"], 101);
        assert_eq!(result["strategy"]["trades"][0]["exitPrice"], 104);
    }
    options.standard_ohlc_path = None;
    assert!(
        run_json_with_options(&options)
            .unwrap_err()
            .contains("E_STANDARD_OHLC_INPUT")
    );
}

#[test]
fn bar_calendar_file_drives_all_cli_run_modes() {
    let base = std::env::temp_dir().join(format!("pine-cli-calendar-{}", std::process::id()));
    fs::create_dir_all(&base).unwrap();
    let script = base.join("calendar.pine");
    let bars = base.join("bars.csv");
    let calendar = base.join("calendar.json");
    let open: i64 = 1_791_466_200_000;
    let close = open + 23_400_000;
    fs::write(
        &script,
        "//@version=6\nindicator(\"calendar\")\nplot(time_close-time)\nplot(hour)\n",
    )
    .unwrap();
    fs::write(
        &bars,
        format!("time,open,high,low,close,volume\n{open},10,10,10,10,1\n"),
    )
    .unwrap();
    let input = serde_json::json!({"schemaVersion":1,"symbols":[{"symbol":"NASDAQ:AAPL","timezone":"America/New_York","timeframes":[{"timeframe":"D","intervals":[{"open":open,"close":close,"tradingDay":open.div_euclid(86_400_000)*86_400_000}]}]}]});
    fs::write(&calendar, input.to_string()).unwrap();
    let args = vec![
        script.display().to_string(),
        "--bars".into(),
        bars.display().to_string(),
        "--chart-symbol".into(),
        "NASDAQ:AAPL".into(),
        "--chart-timeframe".into(),
        "D".into(),
        "--bar-calendars".into(),
        calendar.display().to_string(),
    ];
    let options = parse_options(&args).unwrap();
    for mode in [
        ExecutionMode::Batch,
        ExecutionMode::Incremental,
        ExecutionMode::RealtimeHistory,
        ExecutionMode::RealtimeForming,
    ] {
        let output: serde_json::Value =
            serde_json::from_str(&run_json_with_options_in_mode(&options, mode).unwrap()).unwrap();
        assert_eq!(
            output["plots"][0]["values"],
            serde_json::json!([23_400_000])
        );
        assert_eq!(output["plots"][1]["values"], serde_json::json!([9]));
    }
    fs::write(&calendar, r#"{"schemaVersion":2,"symbols":[]}"#).unwrap();
    assert!(
        run_json_with_options(&options)
            .unwrap_err()
            .contains("schema version")
    );
    for path in [script, bars, calendar] {
        fs::remove_file(path).unwrap();
    }
    let _ = fs::remove_dir(base);
}

#[test]
fn synthetic_forming_bar_fills_split_stops_before_confirmation() {
    let base = std::env::temp_dir().join(format!("pine-cli-split-stop-{}", std::process::id()));
    fs::create_dir_all(&base).unwrap();
    let script = base.join("split.pine");
    let bars = base.join("bars.csv");
    fs::write(
        &script,
        r#"//@version=4
strategy("Split stop")
if bar_index==0
    strategy.entry("S",strategy.short,qty=0.0635)
    strategy.exit("X1","S",stop=1458.2,limit=1390,qty_percent=25)
    strategy.exit("X2","S",stop=1458.2,limit=1380,qty_percent=25)
    strategy.exit("X3","S",stop=1458.2,limit=1370)
plot(strategy.position_size)
plot(strategy.closedtrades)
"#,
    )
    .unwrap();
    fs::write(&bars,"time,open,high,low,close,volume\n1,1509.84,1510.49,1436.13,1448.06,100\n2,1448.34,1466.5,1410.34,1449.03,200\n").unwrap();
    let options = parse_options(&[
        script.display().to_string(),
        "--bars".into(),
        bars.display().to_string(),
        "--chart-quantity-precision".into(),
        "4".into(),
        "--chart-price-grid".into(),
        "1/100".into(),
    ])
    .unwrap();
    let result = |mode| -> serde_json::Value {
        serde_json::from_str(&run_json_with_options_in_mode(&options, mode).unwrap()).unwrap()
    };
    let historical = result(ExecutionMode::Batch);
    let forming = result(ExecutionMode::RealtimeForming);
    for path in [script, bars] {
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(base).unwrap();
    let trades = forming["strategy"]["trades"].as_array().unwrap();
    assert_eq!(trades.len(), 3);
    assert!(trades.iter().all(|t| t["exitPrice"] == 1458.2));
    assert_eq!(forming["strategy"], historical["strategy"]);
    assert_eq!(forming["plots"], historical["plots"]);
}

#[test]
fn realtime_cli_seeds_the_known_historical_boundary() {
    let options = parse_options(&[
        workspace_path("tests/fixtures/runtime/history_boundary_guard.pine"),
        "--bars".to_owned(),
        workspace_path("tests/fixtures/runtime/bars.csv"),
    ])
    .unwrap();
    let batch = run_json_with_options(&options).unwrap();
    let realtime = run_json_with_options_in_mode(&options, ExecutionMode::RealtimeHistory).unwrap();
    assert_eq!(batch, realtime);
    let forming = run_json_with_options_in_mode(&options, ExecutionMode::RealtimeForming).unwrap();
    let forming: serde_json::Value = serde_json::from_str(&forming).unwrap();
    assert_eq!(
        forming["plots"][1]["values"],
        serde_json::json!([0, 0, 1, 0])
    );
}

#[test]
fn candidate_macd_batch_incremental_and_realtime_history_match() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/macd.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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
    let batch = run_json_with_options(&options).expect("batch");
    let incremental =
        run_json_with_options_in_mode(&options, ExecutionMode::Incremental).expect("incremental");
    let realtime = run_json_with_options_in_mode(&options, ExecutionMode::RealtimeHistory)
        .expect("realtime history");
    assert_eq!(batch, incremental);
    assert_eq!(batch, realtime);
    assert!(batch.contains("\"schemaVersion\":9"));
    let expected = fs::read_to_string(workspace_path("tests/snapshots/runtime_macd.json"))
        .expect("macd snapshot");
    let actual: serde_json::Value = serde_json::from_str(&batch).expect("batch json");
    let expected: serde_json::Value = serde_json::from_str(&expected).expect("snapshot json");
    assert_eq!(actual["plots"][0]["values"], expected["plots"][0]["values"]);
}

#[test]
fn explicit_point_value_cli_validates_positive_finite_contract_values() {
    for value in ["0", "-1", "NaN", "inf", "true"] {
        let args = ["a.pine", "--bars", "a.csv", "--chart-point-value", value].map(str::to_owned);
        assert!(
            parse_options(&args).unwrap_err().contains("pointValue"),
            "{value}"
        );
    }
    for value in ["0.01", "0.5", "5", "50"] {
        let args = ["a.pine", "--bars", "a.csv", "--chart-point-value", value].map(str::to_owned);
        assert_eq!(
            parse_options(&args).unwrap().chart_context.point_value(),
            value.parse::<f64>().unwrap()
        );
    }
    let args = ["a.pine", "--bars", "a.csv", "--chart-point-value", "1.0"].map(str::to_owned);
    assert_eq!(
        parse_options(&args).unwrap().chart_context.point_value(),
        1.0
    );
}

#[test]
fn quantity_precision_fixture_matches_installed_host_contract() {
    let args = vec![
        workspace_path("tests/fixtures/runtime/quantity_precision.pine"),
        "--bars".to_owned(),
        workspace_path("tests/fixtures/runtime/quantity_precision_bars.csv"),
        "--chart-price-grid".to_owned(),
        "1/10".to_owned(),
        "--chart-quantity-precision".to_owned(),
        "6".to_owned(),
        "--chart-point-value".to_owned(),
        "1".to_owned(),
    ];
    let options = parse_options(&args).unwrap();
    let output = run_json_with_options(&options).unwrap();
    assert_snapshot("runtime_quantity_precision.json", &output);
}

#[test]
fn chart_quantity_precision_cli_validates_the_explicit_profile() {
    for value in ["-1", "1.5", "true", "10", "4294967296"] {
        let args = [
            "a.pine",
            "--bars",
            "a.csv",
            "--chart-quantity-precision",
            value,
        ]
        .map(str::to_owned);
        assert!(parse_options(&args).is_err(), "{value}");
    }
    let args = [
        "a.pine",
        "--bars",
        "a.csv",
        "--chart-quantity-precision",
        "6",
    ]
    .map(str::to_owned);
    assert_eq!(
        parse_options(&args).unwrap().chart_context.min_contract(),
        0.000001
    );
}
use std::path::PathBuf;

#[test]
fn chart_price_grid_cli_rejects_invalid_metadata() {
    for grid in ["0/10", "1/0", "-1/10", "1/1.5", "10", "1/10/20"] {
        let args = ["a.pine", "--bars", "a.csv", "--chart-price-grid", grid].map(str::to_owned);
        assert!(parse_options(&args).is_err(), "{grid}");
    }
    let args = ["a.pine", "--bars", "a.csv", "--chart-price-grid", "1/10"].map(str::to_owned);
    assert_eq!(parse_options(&args).unwrap().chart_context.min_tick(), 0.1);
}

fn workspace_path(path: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
        .display()
        .to_string()
}

fn assert_snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/snapshots")
        .join(name);
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    assert_eq!(actual.trim_end(), expected.trim_end(), "{name} changed");
}

#[test]
fn parses_request_bars_spec_with_exchange_prefixed_symbol() {
    let spec = parse_request_bars_spec("NASDAQ:AAPL:1=request.csv")
        .expect("request bars spec should parse");

    assert_eq!(spec.key.symbol(), "NASDAQ:AAPL");
    assert_eq!(spec.key.timeframe().value(), "1");
    assert_eq!(spec.path, "request.csv");
}

#[test]
fn parses_run_options_with_library_source() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--library-source".to_owned(),
        "user/lib/1=lib.pine".to_owned(),
    ])
    .expect("run options");

    assert_eq!(options.path, "script.pine");
    assert_eq!(options.bars_path, "bars.csv");
    assert_eq!(options.library_sources.len(), 1);
    assert_eq!(options.library_sources[0].key, "user/lib/1");
    assert_eq!(options.library_sources[0].path, "lib.pine");
    assert!(options.input_overrides.is_empty());
    assert!(options.strategy_alert_template.is_none());
    assert!(options.strategy_running_alert.is_none());
}

#[test]
fn parses_run_options_with_magnifier_bars() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--magnifier-bars".to_owned(),
        "magnifier.json".to_owned(),
    ])
    .expect("run options");
    assert_eq!(
        options.magnifier_bars_path.as_deref(),
        Some("magnifier.json")
    );
}

#[test]
fn parses_run_options_with_session_windows() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--session-windows".to_owned(),
        "session.json".to_owned(),
    ])
    .expect("run options");
    assert_eq!(
        options.session_windows_path.as_deref(),
        Some("session.json")
    );
}

#[test]
fn runs_strategy_session_windows_keep_filled_orders_across_utc_midnight_and_reset_on_window_switch()
{
    let script_path =
        workspace_path("tests/fixtures/runtime/strategy_session_overnight_filled_orders.pine");
    let bars_path =
        workspace_path("tests/fixtures/runtime/strategy_session_overnight_filled_orders_bars.csv");
    let overnight_path =
        workspace_path("tests/fixtures/runtime/strategy_session_overnight_windows.json");
    let switch_path =
        workspace_path("tests/fixtures/runtime/strategy_session_window_switch_windows.json");
    let utc_options = RunOptions {
        path: script_path.clone(),
        bars_path: bars_path.clone(),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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
    let overnight_options = RunOptions {
        path: script_path.clone(),
        bars_path: bars_path.clone(),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: Some(overnight_path),
        strategy_properties: None,
        execution_times_path: None,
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
    let switch_options = RunOptions {
        path: script_path,
        bars_path,
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: Some(switch_path),
        strategy_properties: None,
        execution_times_path: None,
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

    let utc = run_json_with_options(&utc_options).expect("utc CLI output");
    let overnight = run_json_with_options(&overnight_options).expect("overnight CLI output");
    let switch = run_json_with_options(&switch_options).expect("window-switch CLI output");
    let utc_parsed: serde_json::Value = serde_json::from_str(&utc).expect("utc JSON");
    let overnight_parsed: serde_json::Value =
        serde_json::from_str(&overnight).expect("overnight JSON");
    let switch_parsed: serde_json::Value = serde_json::from_str(&switch).expect("switch JSON");

    let last_size = |value: &serde_json::Value| {
        value["strategy"]["position"]
            .as_array()
            .and_then(|rows| rows.last())
            .and_then(|row| row["size"].as_f64())
    };
    assert_eq!(last_size(&utc_parsed), Some(2.0));
    assert_ne!(
        last_size(&overnight_parsed),
        Some(2.0),
        "same overnight windowId across UTC midnight must keep the filled-order count: {overnight}"
    );
    assert_eq!(
        last_size(&switch_parsed),
        Some(2.0),
        "a windowId change must reset the filled-order count once: {switch}"
    );
}

#[test]
fn runs_strategy_use_bar_magnifier_true_with_lower_bar_gap_fill() {
    let script_path = workspace_path("tests/fixtures/runtime/strategy_use_bar_magnifier_gap.pine");
    let bars_path =
        workspace_path("tests/fixtures/runtime/strategy_use_bar_magnifier_gap_bars.csv");
    let magnifier_path =
        workspace_path("tests/fixtures/runtime/strategy_use_bar_magnifier_gap.json");
    let baseline_options = RunOptions {
        path: script_path.clone(),
        bars_path: bars_path.clone(),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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
    let magnifier_options = RunOptions {
        path: script_path,
        bars_path,
        standard_ohlc_path: None,
        magnifier_bars_path: Some(magnifier_path),
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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

    let baseline = run_json_with_options(&baseline_options).expect("baseline CLI output");
    let first = run_json_with_options(&magnifier_options).expect("magnifier CLI output");
    let second = run_json_with_options(&magnifier_options).expect("repeated magnifier CLI output");
    assert_eq!(first, second);
    assert_ne!(first, baseline);
    assert_snapshot("runtime_strategy_use_bar_magnifier_gap.json", &first);

    let parsed: serde_json::Value = serde_json::from_str(&first).expect("magnifier JSON");
    assert_eq!(parsed["strategy"]["orders"][0]["id"], "STP");
    assert_eq!(parsed["strategy"]["orders"][0]["barIndex"], 1);
    assert_eq!(parsed["strategy"]["orders"][0]["time"], 2000);
    assert_eq!(parsed["strategy"]["orders"][0]["price"], 11.0);

    let baseline_parsed: serde_json::Value =
        serde_json::from_str(&baseline).expect("baseline JSON");
    assert_eq!(baseline_parsed["strategy"]["orders"][0]["price"], 10.5);
    assert!(baseline.contains("W_MAGNIFIER_FALLBACK"), "{baseline}");

    assert_eq!(
        run_json_with_options_in_mode(&magnifier_options, ExecutionMode::Incremental)
            .expect("incremental magnifier CLI output"),
        first
    );
    assert_eq!(
        run_json_with_options_in_mode(&magnifier_options, ExecutionMode::RealtimeHistory)
            .expect("realtime-history magnifier CLI output"),
        first
    );
}

#[test]
fn parses_run_options_with_execution_times() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--execution-times".to_owned(),
        "timestamps.txt".to_owned(),
    ])
    .expect("execution time run options");

    assert_eq!(
        options.execution_times_path.as_deref(),
        Some("timestamps.txt")
    );
}

#[test]
fn parses_execution_time_lines_and_reports_invalid_values() {
    assert_eq!(
        parse_execution_times("execution_time\n101\n\n205\n").expect("execution times"),
        vec![101, 205]
    );
    assert_eq!(
        parse_execution_times("timenow\n-1\n0\n").expect("signed timestamps"),
        vec![-1, 0]
    );

    let error =
        parse_execution_times("execution_time\nnope\n").expect_err("invalid timestamp should fail");
    assert!(error.contains("invalid execution timestamp `nope` on line 2"));
}

#[test]
fn parses_chart_context_options_for_request_execution() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--chart-symbol".to_owned(),
        "TEST".to_owned(),
        "--chart-timeframe".to_owned(),
        "5".to_owned(),
    ])
    .expect("chart context run options");

    assert_eq!(options.chart_context.symbol(), "TEST");
    assert_eq!(options.chart_context.timeframe().value(), "5");
}

#[test]
fn parses_run_options_with_input_overrides() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--input-override".to_owned(),
        "12=5".to_owned(),
        "--input-override".to_owned(),
        "13=#4CAF50".to_owned(),
    ])
    .expect("run options");

    assert_eq!(options.input_overrides.len(), 2);
    assert_eq!(options.input_overrides[0].call_site_id, 12);
    assert_eq!(options.input_overrides[0].value, "5");
    assert_eq!(options.input_overrides[1].call_site_id, 13);
    assert_eq!(options.input_overrides[1].value, "#4CAF50");
}

#[test]
fn parses_run_options_with_strategy_alert_template() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--render-strategy-order-alert-template".to_owned(),
        "Order: {{strategy.order.alert_message}}".to_owned(),
        "--strategy-alert-index".to_owned(),
        "1".to_owned(),
    ])
    .expect("run options");
    let template = options
        .strategy_alert_template
        .as_ref()
        .expect("strategy alert template");

    assert_eq!(template.template, "Order: {{strategy.order.alert_message}}");
    assert_eq!(template.index, 1);
    assert!(options.strategy_running_alert.is_none());
}

#[test]
fn parses_run_options_with_strategy_running_alert() {
    let options = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--render-strategy-running-alert".to_owned(),
        "Running: {{strategy.order.alert_message}}".to_owned(),
        "--strategy-alert-index".to_owned(),
        "1".to_owned(),
        "--running-alert-script-snapshot-id".to_owned(),
        "snapshot-1".to_owned(),
        "--running-alert-symbol".to_owned(),
        "NASDAQ:AAPL".to_owned(),
        "--running-alert-timeframe".to_owned(),
        "60".to_owned(),
    ])
    .expect("run options");
    let running_alert = options
        .strategy_running_alert
        .as_ref()
        .expect("strategy running alert");

    assert!(options.strategy_alert_template.is_none());
    assert_eq!(running_alert.index, 1);
    assert_eq!(running_alert.config.script_snapshot_id, "snapshot-1");
    assert_eq!(running_alert.config.symbol, "NASDAQ:AAPL");
    assert_eq!(running_alert.config.timeframe, "60");
    assert_eq!(
        running_alert.config.message_template,
        "Running: {{strategy.order.alert_message}}"
    );
}

#[test]
fn rejects_partial_strategy_alert_template_options() {
    let error = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--render-strategy-order-alert-template".to_owned(),
        "{{strategy.order.alert_message}}".to_owned(),
    ])
    .expect_err("strategy alert index is required");

    assert!(error.contains("usage: pine-compat"));
}

#[test]
fn rejects_partial_strategy_running_alert_options() {
    let error = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--render-strategy-running-alert".to_owned(),
        "{{strategy.order.alert_message}}".to_owned(),
        "--strategy-alert-index".to_owned(),
        "0".to_owned(),
        "--running-alert-script-snapshot-id".to_owned(),
        "snapshot-1".to_owned(),
    ])
    .expect_err("running alert symbol and timeframe are required");

    assert!(error.contains("usage: pine-compat"));
}

#[test]
fn rejects_mixed_strategy_alert_rendering_options() {
    let error = parse_options(&[
        "script.pine".to_owned(),
        "--bars".to_owned(),
        "bars.csv".to_owned(),
        "--render-strategy-order-alert-template".to_owned(),
        "{{strategy.order.alert_message}}".to_owned(),
        "--render-strategy-running-alert".to_owned(),
        "{{strategy.order.alert_message}}".to_owned(),
        "--strategy-alert-index".to_owned(),
        "0".to_owned(),
        "--running-alert-script-snapshot-id".to_owned(),
        "snapshot-1".to_owned(),
        "--running-alert-symbol".to_owned(),
        "NASDAQ:AAPL".to_owned(),
        "--running-alert-timeframe".to_owned(),
        "60".to_owned(),
    ])
    .expect_err("only one alert rendering mode is allowed");

    assert!(error.contains("usage: pine-compat"));
}

#[test]
fn chart_timeframe_sets_main_period_without_request_bars() {
    let chart = ChartContext::new("COINBASE:BTCUSD", RequestTimeframe::parse("1D").unwrap());
    let environment = request_environment_from_specs(&[], chart, None).unwrap();
    assert_eq!(
        environment.main_timeframe(),
        &RequestTimeframe::parse("1D").unwrap()
    );
}

#[test]
fn builds_request_environment_from_csv_specs() {
    let path = std::env::temp_dir().join(format!(
        "pine-request-bars-{}-{}.csv",
        std::process::id(),
        line!()
    ));
    fs::write(&path, "time,open,high,low,close,volume\n0,10,11,9,12,100\n")
        .expect("write request bars");
    let spec = parse_request_bars_spec(&format!("NYSE:IBM:1={}", path.display()))
        .expect("request bars spec");

    let environment = request_environment_from_specs(&[spec], ChartContext::default(), None)
        .expect("request environment from CSV");
    let bars = environment
        .provider()
        .bars(&RequestKey::new("NYSE:IBM", RequestTimeframe::default()))
        .expect("request bars");

    assert_eq!(bars[0].close, 12.0);
    let _ = fs::remove_file(path);
}

#[test]
fn duplicate_request_bars_keys_fail() {
    let path = std::env::temp_dir().join(format!(
        "pine-request-bars-duplicate-{}.csv",
        std::process::id()
    ));
    fs::write(&path, "time,open,high,low,close,volume\n0,1,1,1,1,1\n").expect("write request bars");
    let first = parse_request_bars_spec(&format!("NYSE:IBM:1={}", path.display()))
        .expect("first request bars spec");
    let second = parse_request_bars_spec(&format!("NYSE:IBM:1={}", path.display()))
        .expect("second request bars spec");

    let error =
        match request_environment_from_specs(&[first, second], ChartContext::default(), None) {
            Ok(_) => panic!("duplicate request bars should fail"),
            Err(error) => error,
        };

    assert!(error.contains("duplicate request data for symbol `NYSE:IBM` timeframe `1`"));
    let _ = fs::remove_file(path);
}

#[test]
fn runs_timenow_with_explicit_execution_times_in_normal_and_profile_modes() {
    let script = std::env::temp_dir().join(format!(
        "pine-timenow-cli-{}-{}.pine",
        std::process::id(),
        line!()
    ));
    let execution_times = std::env::temp_dir().join(format!(
        "pine-timenow-cli-{}-{}.txt",
        std::process::id(),
        line!()
    ));
    fs::write(
        &script,
        "//@version=4\nstudy(\"clock\")\nplot(timenow)\nplot(timenow - time)\n",
    )
    .expect("write timenow script");
    fs::write(&execution_times, "execution_time\n101\n202\n303\n404\n")
        .expect("write execution times");

    let options = RunOptions {
        path: script.to_string_lossy().into_owned(),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: Some(execution_times.to_string_lossy().into_owned()),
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
    let output = run_json_with_options(&options).expect("CLI timenow output");
    assert!(output.contains("\"values\":[101,202,303,404]"));
    assert!(output.contains("\"values\":[100,200,300,400]"));
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::Incremental)
            .expect("incremental CLI timenow output"),
        output
    );
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::RealtimeHistory)
            .expect("realtime-history CLI timenow output"),
        output
    );
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::RealtimeForming)
            .expect("realtime-forming CLI timenow output"),
        output
    );

    let profile_options = RunOptions {
        profile: true,
        ..options
    };
    let profile = run_json_with_options(&profile_options).expect("profiled CLI timenow output");
    assert!(profile.contains("\"values\":[101,202,303,404]"));
    assert!(profile.contains("\"bars\":4"));
    let forming_profile =
        run_json_with_options_in_mode(&profile_options, ExecutionMode::RealtimeForming)
            .expect("profiled realtime-forming CLI timenow output");
    let mut batch_json: serde_json::Value =
        serde_json::from_str(&profile).expect("batch profile JSON");
    let mut forming_json: serde_json::Value =
        serde_json::from_str(&forming_profile).expect("forming profile JSON");
    assert_eq!(
        forming_json["profile"]["bars"],
        batch_json["profile"]["bars"]
    );
    assert_eq!(
        forming_json["profile"]["plotValues"],
        batch_json["profile"]["plotValues"]
    );
    batch_json
        .as_object_mut()
        .expect("batch object")
        .remove("profile");
    forming_json
        .as_object_mut()
        .expect("forming object")
        .remove("profile");
    assert_eq!(forming_json, batch_json);

    let _ = fs::remove_file(script);
    let _ = fs::remove_file(execution_times);
}

#[test]
fn cli_timenow_fails_closed_when_execution_times_are_missing_or_misaligned() {
    let script = std::env::temp_dir().join(format!(
        "pine-timenow-cli-negative-{}-{}.pine",
        std::process::id(),
        line!()
    ));
    let execution_times = std::env::temp_dir().join(format!(
        "pine-timenow-cli-negative-{}-{}.txt",
        std::process::id(),
        line!()
    ));
    fs::write(
        &script,
        "//@version=6\nindicator(\"clock\")\nplot(timenow)\n",
    )
    .expect("write timenow script");
    fs::write(&execution_times, "101\n").expect("write mismatched execution times");

    let mut options = RunOptions {
        path: script.to_string_lossy().into_owned(),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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
    let missing = run_json_with_options(&options).expect_err("missing execution time input");
    assert!(missing.contains("timenow requires an explicit execution timestamp"));

    options.execution_times_path = Some(execution_times.to_string_lossy().into_owned());
    let mismatch = run_json_with_options(&options).expect_err("mismatched execution time input");
    assert!(mismatch.contains("execution timestamp count 1 does not match bar count 4"));

    let _ = fs::remove_file(script);
    let _ = fs::remove_file(execution_times);
}

#[test]
fn runs_input_overrides_integration_fixture() {
    let script = std::env::temp_dir().join(format!(
        "pine-input-overrides-{}-{}.pine",
        std::process::id(),
        line!()
    ));
    fs::write(
        &script,
        r##"//@version=5
indicator("input overrides")
length = input.int(2, "Length")
scale = input.float(1.0, "Scale")
enabled = input.bool(true, "Enabled")
mode = input.string("SMA", "Mode")
shade = input.color(color.red, "Shade")
base = enabled and mode == "SMA" ? ta.sma(close, length) * scale : open
plot(base)
plot(color.r(shade))
plot(color.g(shade))
plot(color.t(shade))
bgcolor(shade)
"##,
    )
    .expect("write input override script");
    let input = analysis_input_from_paths(&script.to_string_lossy(), &[])
        .expect("analysis input from script");
    let analysis = analyze_input(&input);
    let hir = analysis.hir.expect("HIR");
    let input_ids = input_calls(&hir)
        .into_iter()
        .filter_map(|input| input.title.map(|title| (title, input.call_site_id)))
        .collect::<HashMap<_, _>>();
    let input_override_specs = vec![
        parse_input_override_spec(&format!("{}=1", input_ids["Length"])).expect("length override"),
        parse_input_override_spec(&format!("{}=2.0", input_ids["Scale"])).expect("scale override"),
        parse_input_override_spec(&format!("{}=true", input_ids["Enabled"]))
            .expect("enabled override"),
        parse_input_override_spec(&format!("{}=SMA", input_ids["Mode"])).expect("mode override"),
        parse_input_override_spec(&format!("{}=#00FF0080", input_ids["Shade"]))
            .expect("shade override"),
    ];
    let options = RunOptions {
        path: script.to_string_lossy().into_owned(),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: input_override_specs,
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("input override output");

    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::Incremental)
            .expect("incremental input override output"),
        output
    );
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::RealtimeHistory)
            .expect("realtime-history input override output"),
        output
    );
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::RealtimeForming)
            .expect("realtime-forming input override output"),
        output
    );

    assert!(output.contains("\"values\":[2,4,6,8]"));
    assert!(output.contains("\"values\":[0,0,0,0]"));
    assert!(output.contains("\"values\":[255,255,255,255]"));
    assert!(output.contains("\"values\":[50,50,50,50]"));
    assert!(output.contains("\"values\":[4311679104,4311679104,4311679104,4311679104]"));

    let profile_options = RunOptions {
        path: script.to_string_lossy().into_owned(),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: vec![
            parse_input_override_spec(&format!("{}=1", input_ids["Length"]))
                .expect("length override"),
            parse_input_override_spec(&format!("{}=2.0", input_ids["Scale"]))
                .expect("scale override"),
        ],
        strategy_alert_template: None,
        strategy_running_alert: None,
    };
    let profile_output =
        run_json_with_options(&profile_options).expect("profile input override output");

    assert!(profile_output.contains("\"values\":[2,4,6,8]"));
    let _ = fs::remove_file(script);
}

#[test]
fn generic_input_overrides_use_analyzed_value_kinds() {
    let script = std::env::temp_dir().join(format!(
        "pine-generic-input-overrides-{}-{}.pine",
        std::process::id(),
        line!()
    ));
    fs::write(
        &script,
        r##"//@version=5
indicator("generic input overrides")
text_true = input("default", "Text true")
text_number = input("default", "Text number")
text_color = input("default", "Text color")
enabled = input(true, "Enabled")
count = input(1, "Count")
scale = input(1.0, "Scale")
shade = input(color.red, "Shade")
plot(text_true == "true" ? 1 : 0)
plot(text_number == "42" ? 1 : 0)
plot(text_color == "#00FF0080" ? 1 : 0)
plot(enabled ? 1 : 0)
plot(count)
plot(scale)
plot(color.g(shade))
plot(color.t(shade))
"##,
    )
    .expect("write generic input override script");
    let input = analysis_input_from_paths(&script.to_string_lossy(), &[])
        .expect("analysis input from script");
    let analysis = analyze_input(&input);
    let hir = analysis.hir.expect("generic input HIR");
    let input_ids = input_calls(&hir)
        .into_iter()
        .filter_map(|input| input.title.map(|title| (title, input.call_site_id)))
        .collect::<HashMap<_, _>>();
    let options = RunOptions {
        path: script.to_string_lossy().into_owned(),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: vec![
            parse_input_override_spec(&format!("{}=true", input_ids["Text true"]))
                .expect("string true override"),
            parse_input_override_spec(&format!("{}=42", input_ids["Text number"]))
                .expect("string numeric override"),
            parse_input_override_spec(&format!("{}=#00FF0080", input_ids["Text color"]))
                .expect("string color override"),
            parse_input_override_spec(&format!("{}=false", input_ids["Enabled"]))
                .expect("bool override"),
            parse_input_override_spec(&format!("{}=42", input_ids["Count"])).expect("int override"),
            parse_input_override_spec(&format!("{}=2.5", input_ids["Scale"]))
                .expect("float override"),
            parse_input_override_spec(&format!("{}=4311679104", input_ids["Shade"]))
                .expect("public numeric color override"),
        ],
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("generic input override output");
    let output: serde_json::Value = serde_json::from_str(&output).expect("strict JSON output");

    for plot in &output["plots"].as_array().expect("plots")[0..3] {
        assert_eq!(plot["values"], serde_json::json!([1, 1, 1, 1]));
    }
    assert_eq!(
        output["plots"][3]["values"],
        serde_json::json!([0, 0, 0, 0])
    );
    assert_eq!(
        output["plots"][4]["values"],
        serde_json::json!([42, 42, 42, 42])
    );
    assert_eq!(
        output["plots"][5]["values"],
        serde_json::json!([2.5, 2.5, 2.5, 2.5])
    );
    assert_eq!(
        output["plots"][6]["values"],
        serde_json::json!([255, 255, 255, 255])
    );
    assert_eq!(
        output["plots"][7]["values"],
        serde_json::json!([50, 50, 50, 50])
    );
    let _ = fs::remove_file(script);
}

#[test]
fn generic_source_input_override_uses_chart_source_selector() {
    let script = std::env::temp_dir().join(format!(
        "pine-generic-source-override-{}-{}.pine",
        std::process::id(),
        line!()
    ));
    fs::write(
        &script,
        "//@version=5\nindicator(\"source\")\nsrc = input(close, \"Source\")\nplot(src)\n",
    )
    .expect("write source script");
    let input = analysis_input_from_paths(&script.to_string_lossy(), &[]).unwrap();
    let analysis = analyze_input(&input);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let hir = analysis.hir.expect("source HIR");
    let call = input_calls(&hir).into_iter().next().expect("source input");
    assert!(call.is_source);
    let calls = HashMap::from([(call.call_site_id, call)]);
    assert!(
        input_overrides_from_specs(
            &[
                parse_input_override_spec(&format!("{}=hl2", calls.keys().next().unwrap()))
                    .unwrap()
            ],
            &calls,
        )
        .is_ok()
    );
    assert!(
        input_overrides_from_specs(
            &[
                parse_input_override_spec(&format!(
                    "{}=another plot",
                    calls.keys().next().unwrap()
                ))
                .unwrap()
            ],
            &calls,
        )
        .is_err()
    );
    let _ = fs::remove_file(script);
}

#[test]
fn input_overrides_reject_duplicate_ids_and_invalid_public_colors() {
    let script = std::env::temp_dir().join(format!(
        "pine-invalid-input-overrides-{}-{}.pine",
        std::process::id(),
        line!()
    ));
    fs::write(
        &script,
        "//@version=5\nindicator(\"inputs\")\nshade = input.color(color.red, \"Shade\")\nplot(color.r(shade))\n",
    )
    .expect("write invalid input override script");
    let input = analysis_input_from_paths(&script.to_string_lossy(), &[])
        .expect("analysis input from script");
    let hir = analyze_input(&input).hir.expect("input HIR");
    let calls = input_calls(&hir)
        .into_iter()
        .map(|input| (input.call_site_id, input))
        .collect::<HashMap<_, _>>();
    let call_site_id = *calls.keys().next().expect("input callSiteId");

    let duplicate = vec![
        parse_input_override_spec(&format!("{call_site_id}=1")).expect("first override"),
        parse_input_override_spec(&format!("{call_site_id}=2")).expect("second override"),
    ];
    let error = input_overrides_from_specs(&duplicate, &calls)
        .expect_err("duplicate input override should fail");
    assert!(error.contains(&format!(
        "duplicate input override for callSiteId {call_site_id}"
    )));

    let invalid = vec![
        parse_input_override_spec(&format!("{call_site_id}=4311744512"))
            .expect("invalid public color override"),
    ];
    let error = input_overrides_from_specs(&invalid, &calls)
        .expect_err("out-of-range public color should fail");
    assert!(error.contains("valid public color integer"));
    let _ = fs::remove_file(script);
}

#[test]
fn runs_v4_legacy_input_overrides_through_cli_host() {
    let path = workspace_path("tests/fixtures/legacy/v4/runtime/inputs_legacy.pine");
    let input = analysis_input_from_paths(&path, &[]).expect("analysis input from legacy script");
    let analysis = analyze_input(&input);
    let hir = analysis.hir.expect("legacy input HIR");
    let input_ids = input_calls(&hir)
        .into_iter()
        .filter_map(|input| input.title.map(|title| (title, input.call_site_id)))
        .collect::<HashMap<_, _>>();
    let options = RunOptions {
        path,
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: vec![
            parse_input_override_spec(&format!("{}=1", input_ids["Length"]))
                .expect("length override"),
            parse_input_override_spec(&format!("{}=2.0", input_ids["Scale"]))
                .expect("scale override"),
            parse_input_override_spec(&format!("{}=1.0", input_ids["Price"]))
                .expect("price override"),
        ],
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("legacy input override output");

    assert!(output.contains("\"values\":[3,5,7,9]"));
}

#[test]
fn profiled_run_reports_max_bars_back_without_retention_misses() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/profile/dynamic_history_max_bars_back.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("profile max_bars_back output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":32"#));
    assert!(output.contains(r#""historyHasDynamicOffsets":true"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":0"#));
    assert!(output.contains(r#""historyDynamicRetentionMaxMissedOffset":null"#));
}

#[test]
fn profiled_run_reports_max_bars_back_retention_misses() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/profile/dynamic_history_max_bars_back_miss.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("profile max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":2"#));
    assert!(output.contains(r#""historyHasDynamicOffsets":true"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(r#""historyDynamicRetentionMaxMissedOffset":3"#));
}

#[test]
fn profiled_run_reports_udf_max_bars_back_retention_misses() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/profile/dynamic_history_udf_max_bars_back_miss.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("profile UDF max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":2"#));
    assert!(output.contains(r#""historyHasDynamicOffsets":true"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(r#""historyDynamicRetentionMaxMissedOffset":3"#));
}

fn assert_profile_series_max_bars_back_miss(path: &str, context: &str) {
    assert_profile_series_max_bars_back_miss_with_libraries(path, context, Vec::new());
}

fn imported_udt_library_source() -> LibrarySourceSpec {
    LibrarySourceSpec {
        key: "user/udt/1".to_owned(),
        path: workspace_path("tests/fixtures/libraries/import_udt_lib.pine"),
    }
}

fn assert_profile_series_max_bars_back_miss_with_libraries(
    path: &str,
    context: &str,
    library_sources: Vec<LibrarySourceSpec>,
) {
    let options = RunOptions {
        path: workspace_path(path),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources,
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .unwrap_or_else(|err| panic!("profile {context} output: {err}"));

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_effective_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("profile series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_expression_source_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_expression_source_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile expression source series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_alias_expression_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_alias_expression_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile alias expression series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_ternary_expression_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_ternary_expression_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile ternary expression series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_qualified_builtin_ternary_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_qualified_builtin_ternary_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile qualified builtin ternary series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_pure_math_call_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_math_call_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile pure math call series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_named_pure_math_call_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_named_pure_math_call_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile named pure math call series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_numeric_cast_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_numeric_cast_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile numeric cast series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_value_helper_series_max_bars_back_diagnostics() {
    for (path, context) in [
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_nz_call_miss.pine",
            "nz call series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_named_reordered_nz_call_miss.pine",
            "named reordered nz call series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_fixnan_call_miss.pine",
            "fixnan call series max_bars_back miss",
        ),
    ] {
        assert_profile_series_max_bars_back_miss(path, context);
    }
}

#[test]
fn profiled_run_reports_string_numeric_source_series_max_bars_back_diagnostics() {
    for (path, context) in [
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_str_tonumber_call_miss.pine",
            "str.tonumber call series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_str_length_call_miss.pine",
            "str.length call series max_bars_back miss",
        ),
    ] {
        assert_profile_series_max_bars_back_miss(path, context);
    }
}

#[test]
fn profiled_run_reports_udf_length_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_udf_length_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile UDF length series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output =
        run_json_with_options(&options).expect("profile block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_switch_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_switch_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile switch block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_statement_switch_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_statement_switch_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile statement switch series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_expression_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_expression_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile expression block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_tuple_switch_expression_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_tuple_switch_expression_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile tuple switch expression block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_if_expression_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_if_expression_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile if expression block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_tuple_if_expression_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_tuple_if_expression_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile tuple if expression block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_call_argument_block_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_call_argument_block_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile call argument block series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_block_result_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_block_result_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile block result series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_loop_result_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_loop_result_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile loop result series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_for_in_result_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_for_in_result_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile for-in result series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_for_statement_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_for_statement_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile for statement series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_for_in_statement_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_for_in_statement_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile for-in statement series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_while_result_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_while_result_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile while result series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_while_statement_series_max_bars_back_diagnostic() {
    let options = RunOptions {
        path: workspace_path(
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_while_statement_miss.pine",
        ),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: true,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options)
        .expect("profile while statement series max_bars_back miss output");

    assert!(output.contains(r#""historyRetentionMode":"maxBarsBack""#));
    assert!(output.contains(r#""historyMaxBarsBack":10"#));
    assert!(output.contains(r#""historyDynamicRetentionMisses":3"#));
    assert!(output.contains(
        r#""diagnostics":[{"code":"W_HISTORY_MAX_BARS_BACK","message":"dynamic history offsets exceeded max_bars_back=2; 3 reads returned na, maximum requested offset was 3"}]"#
    ));
}

#[test]
fn profiled_run_reports_pure_expr_prefix_udf_series_max_bars_back_diagnostic() {
    assert_profile_series_max_bars_back_miss(
        "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_expr_prefix_udf_call_miss.pine",
        "pure expr prefix UDF series max_bars_back miss",
    );
}

#[test]
fn profiled_run_reports_pure_control_flow_expression_series_max_bars_back_diagnostics() {
    for (path, context) in [
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_if_expression_identity_miss.pine",
            "pure if expression identity series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_switch_expression_identity_miss.pine",
            "pure switch expression identity series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_for_expression_identity_miss.pine",
            "pure for expression identity series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_for_in_array_from_expression_identity_miss.pine",
            "pure for-in array.from expression identity series max_bars_back miss",
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_while_expression_identity_miss.pine",
            "pure while expression identity series max_bars_back miss",
        ),
    ] {
        assert_profile_series_max_bars_back_miss(path, context);
    }
}

#[test]
fn profiled_run_reports_user_method_receiver_alias_series_max_bars_back_diagnostic() {
    assert_profile_series_max_bars_back_miss(
        "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_user_method_receiver_alias_field_miss.pine",
        "pure user method receiver alias series max_bars_back miss",
    );
}

#[test]
fn profiled_run_reports_udt_udf_and_method_series_max_bars_back_diagnostics() {
    let cases = [
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_udf_nested_udt_field_alias_miss.pine",
            "local pure UDF nested UDT field alias series max_bars_back miss",
            false,
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_udf_imported_nested_udt_arg_field_miss.pine",
            "imported pure UDF nested UDT arg field series max_bars_back miss",
            true,
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_nested_pure_user_method_named_direct_nested_udt_arg_expr_miss.pine",
            "local nested pure user method named direct nested UDT arg expression series max_bars_back miss",
            false,
        ),
        (
            "tests/fixtures/profile/dynamic_history_series_max_bars_back_pure_user_method_imported_alias_qualified_direct_receiver_expr_miss.pine",
            "imported alias-qualified direct receiver expression method series max_bars_back miss",
            true,
        ),
    ];

    for (path, context, needs_imported_udt_library) in cases {
        let library_sources = needs_imported_udt_library
            .then(imported_udt_library_source)
            .into_iter()
            .collect();
        assert_profile_series_max_bars_back_miss_with_libraries(path, context, library_sources);
    }
}

#[test]
fn runs_request_bars_integration_fixture() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/request/request_security_host.pine"),
        bars_path: workspace_path("tests/fixtures/request/chart_1m.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        request_bars: vec![
            parse_request_bars_spec(&format!(
                "NYSE:IBM:1={}",
                workspace_path("tests/fixtures/request/ibm_1m.csv")
            ))
            .expect("same timeframe request bars"),
            parse_request_bars_spec(&format!(
                "NYSE:IBM:5={}",
                workspace_path("tests/fixtures/request/ibm_5m.csv")
            ))
            .expect("higher timeframe request bars"),
        ],
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("request integration fixture");
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::Incremental)
            .expect("incremental request integration fixture"),
        output
    );
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::RealtimeHistory)
            .expect("realtime-history request integration fixture"),
        output
    );

    assert!(output.contains("\"values\":[30,32,34,36,38]"));
    assert!(output.contains("\"values\":[null,null,100,100,200]"));
    assert!(output.contains("\"values\":[10,10,10,10,10]"));
    assert!(output.contains("\"values\":[34,35,36,37,38]"));
    assert!(output.contains("\"values\":[null,41,43,45,47]"));
    assert!(output.contains("\"values\":[20.01,21.01,22.01,23.01,24.01]"));
    assert!(output.contains("\"values\":[null,null,null,100,100]"));
    assert!(output.contains("\"values\":[2,10,10,10,10]"));
    assert!(output.contains("\"values\":[null,10,10,10,10]"));
    assert!(
        output.contains(
            "\"values\":[null,null,7.333333333333333,8.222222222222221,8.814814814814815]"
        )
    );
    assert!(output.contains("\"values\":[null,null,13,14,15]"));
    assert!(output.contains("\"values\":[null,null,9,10,11]"));
    assert!(output.contains("\"values\":[null,1,1,1,1]"));
    assert!(output.contains("\"values\":[null,null,2,2,2]"));
    assert!(output.contains("\"values\":[null,null,10,9.523809523809524,9.090909090909092]"));
    assert!(output.contains("\"values\":[null,null,2,2,2]"));
    assert!(output.contains(
        "\"values\":[null,null,0.6666666666666666,0.6666666666666666,0.6666666666666666]"
    ));
    assert!(output.contains("\"values\":[0,0,1,1,1]"));
    assert!(output.matches("\"values\":[0,0,0,0,0]").count() >= 3);
    assert!(output.contains("\"values\":[0,1,0,0,0]"));
    assert!(output.contains("\"values\":[0,1,0,0,0]"));
    assert!(output.contains("\"values\":[0,0,1,0,0]"));
    assert!(output.contains("\"values\":[null,null,0,0,0]"));
    assert!(output.contains("\"values\":[null,null,null,null,1]"));
    assert!(output.contains("\"values\":[null,null,null,null,300]"));
    assert!(output.contains("\"values\":[null,null,100.01,100.01,200.01]"));
    assert!(output.contains("\"values\":[null,null,33,33,66]"));
    assert!(output.contains("\"values\":[null,null,2,2,3]"));
    assert!(output.contains("\"values\":[null,null,33.33,33.33,66.67]"));
    assert!(output.contains("\"values\":[null,null,10,10,14.142135623730951]"));
    assert!(
        output.contains(
            "\"values\":[null,null,4.641588833612779,4.641588833612779,5.848035476425732]"
        )
    );
    assert!(output.contains("\"values\":[null,null,2,2,2.3010299956639813]"));
    assert!(output.contains(
        "\"values\":[null,null,0.8414709848078965,0.8414709848078965,0.9092974268256817]"
    ));
    assert!(output.contains(
        "\"values\":[null,null,0.6216099682706644,0.6216099682706644,-0.32328956686350335]"
    ));
    assert!(output.contains(
        "\"values\":[null,null,0.10033467208545055,0.10033467208545055,0.10033467208545055]"
    ));
    assert!(output.contains("\"values\":[null,null,1,1,4]"));
    let parsed: serde_json::Value = serde_json::from_str(&output).expect("strict JSON output");
    crate::test_support::assert_json_approximately_equal(
        &parsed["plots"][260]["values"],
        &serde_json::json!([
            null,
            null,
            1.3453624047073711,
            1.3453624047073711,
            2.7586228448267445
        ]),
        "request.security math plot",
    );
    assert!(
        output.contains(
            "\"values\":[null,null,4.605170185988092,4.605170185988092,5.298317366548036]"
        )
    );
    assert!(
        output.contains(
            "\"values\":[null,null,2.718281828459045,2.718281828459045,7.38905609893065]"
        )
    );
    assert!(output.contains("\"values\":[null,null,1.0471975511965979,1.0471975511965979,0]"));
    assert!(output.contains(
        "\"values\":[null,null,0.5235987755982989,0.5235987755982989,1.5707963267948966]"
    ));
    assert!(output.contains(
        "\"values\":[null,null,0.7853981633974483,0.7853981633974483,1.1071487177940904]"
    ));
    assert!(output.contains("\"values\":[null,null,95,95,195]"));
    assert!(output.contains("\"values\":[null,null,33,33,66]"));
    assert!(output.contains("\"values\":[null,null,1,1,1]"));
    assert!(
        output.contains(
            "\"values\":[null,null,57.29577951308232,57.29577951308232,114.59155902616465]"
        )
    );
    assert!(output.contains(
        "\"values\":[null,null,0.15707963267948966,0.15707963267948966,0.33161255787892263]"
    ));
    assert!(output.contains("\"values\":[6,7,7,7,8]"));
    assert!(output.contains("\"values\":[2,2,2,3,3]"));
    assert!(output.contains("\"values\":[2.86,3,3.14,3.29,3.43]"));
    assert!(output.contains(
            "\"values\":[4.47213595499958,4.58257569495584,4.69041575982343,4.795831523312719,4.898979485566356]"
        ));
    assert!(output.contains(
            "\"values\":[2.7144176165949068,2.7589241763811208,2.8020393306553872,2.8438669798515654,2.8844991406148166]"
        ));
    assert!(output.contains(
            "\"values\":[1.3010299956639813,1.3222192947339193,1.3424226808222062,1.3617278360175928,1.380211241711606]"
        ));
    assert!(output.contains(
            "\"values\":[0.19866933079506122,0.20845989984609956,0.21822962308086932,0.2279775235351884,0.23770262642713458]"
        ));
    assert!(output.contains(
            "\"values\":[0.9950041652780258,0.9939560979566968,0.9928086358538663,0.9915618937147881,0.9902159962126371]"
        ));
    assert!(output.contains(
            "\"values\":[0.10033467208545055,0.10033467208545055,0.10033467208545055,0.10033467208545055,0.10033467208545055]"
        ));
    assert!(
        output
            .contains("\"values\":[0.04000000000000001,0.04409999999999999,0.0484,0.0529,0.0576]")
    );
    assert!(output.contains(
            "\"values\":[0.223606797749979,0.23706539182259395,0.25059928172283336,0.2641968962724581,0.2778488797889961]"
        ));
    assert!(output.contains(
            "\"values\":[2.995732273553991,3.044522437723423,3.091042453358316,3.1354942159291497,3.1780538303479458]"
        ));
    assert!(output.contains(
            "\"values\":[1.2214027581601699,1.2336780599567432,1.2460767305873808,1.2586000099294778,1.2712491503214047]"
        ));
    assert!(output.contains(
            "\"values\":[1.4706289056333368,1.4656024257545082,1.46057327680715,1.455541327127319,1.4505064444001086]"
        ));
    assert!(output.contains(
            "\"values\":[0.1001674211615598,0.10519390104038849,0.11022304998774664,0.1152549996675776,0.12028988239478806]"
        ));
    crate::test_support::assert_json_approximately_equal(
        &parsed["plots"][286]["values"],
        &serde_json::json!([
            0.19739555984988078,
            0.206992194219821,
            0.21655030497608926,
            0.22606838799388393,
            0.23554498072086333
        ]),
        "request.security atan plot",
    );
    assert!(output.contains("\"values\":[12.5,13.5,14.5,15.5,16.5]"));
    assert!(output.contains("\"values\":[6,7,7,7,8]"));
    assert!(output.contains("\"values\":[1,1,1,1,1]"));
    assert!(output.contains(
            "\"values\":[11.459155902616466,12.032113697747288,12.60507149287811,13.178029288008934,13.750987083139757]"
        ));
    assert!(output.contains(
            "\"values\":[0.017453292519943295,0.019198621771937627,0.020943951023931952,0.022689280275926284,0.024434609527920613]"
        ));
    assert!(output.contains("\"values\":[2,10,10,10,10]"));
    assert!(output.contains("\"values\":[null,6,8,9,9.5]"));
    assert!(output.contains("\"values\":[null,12,13,14,15]"));
    assert!(output.contains("\"values\":[null,9,10,11,12]"));
    assert!(output.matches("\"values\":[null,1,1,1,1]").count() >= 2);
    assert!(
        output
            .contains("\"values\":[null,5,4.761904761904762,4.545454545454546,4.3478260869565215]")
    );
    assert!(output.contains("\"values\":[null,0.5,0.5,0.5,0.5]"));
    assert!(output.contains("\"values\":[20,41,63,86,110]"));
    assert!(
        output
            .matches("\"values\":[null,null,0.816496580927726,0.816496580927726,0.816496580927726]")
            .count()
            >= 2
    );
    assert!(output.contains(
        "\"values\":[null,null,0.9999999999999858,1.0000000000000284,1.0000000000000284]"
    ));
    assert!(
        output
            .matches(
                "\"values\":[null,null,0.6666666666666666,0.6666666666666666,0.6666666666666666]"
            )
            .count()
            >= 2
    );
    assert!(output.contains("\"values\":[null,null,1,1,1]"));
    assert!(
        output
            .matches(
                "\"values\":[null,null,21.333333333333332,22.333333333333332,23.333333333333332]"
            )
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,21.5,22.5]")
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,null,24]")
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,22.462027683060324,23.462027683060324]")
            .count()
            >= 2
    );
    assert!(output.matches("\"values\":[null,null,22,23,24]").count() >= 2);
    assert!(
        output
            .matches("\"values\":[null,null,21,21.666666666666668,22.444444444444446]")
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[20,20.75,21.75,22.8125,23.875]")
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[20,20.875,21.9375,23,24.03125]")
            .count()
            >= 2
    );
    assert!(output.matches("\"values\":[null,1,1,1,1]").count() >= 2);
    assert!(
        output
            .matches("\"values\":[null,null,null,100,100]")
            .count()
            >= 4
    );
    assert!(output.contains(
        "\"values\":[null,null,0.15552315827194782,0.1484539238050411,0.14199940537873496]"
    ));
    assert!(output.contains("\"values\":[null,null,1,1,1]"));
    assert!(output.contains(
        "\"values\":[null,null,0.6666666666666572,0.6666666666666856,0.6666666666666856]"
    ));
    assert!(output.contains("\"values\":[null,null,21,22,23]"));
    assert!(output.contains("\"values\":[null,null,20,21,22]"));
    assert!(output.contains("\"values\":[null,null,21,21.666666666666668,22.444444444444446]"));
    assert!(output.contains("\"values\":[20,20.75,21.75,22.8125,23.875]"));
    assert!(output.contains("\"values\":[20,20.875,21.9375,23,24.03125]"));
    assert!(output.contains("\"values\":[null,1,1,1,1]"));
    assert!(output.contains("\"values\":[null,null,null,100,100]"));
    assert!(output.matches("\"values\":[null,null,325,325,325]").count() >= 2);
    assert!(output.matches("\"values\":[null,null,225,225,225]").count() >= 2);
    assert!(output.matches("\"values\":[null,9,9,9.16,9.4504]").count() >= 2);
    assert!(
        output
            .matches(
                "\"values\":[null,null,100.00000000000001,100.00000000000001,100.00000000000001]"
            )
            .count()
            >= 2
    );
    assert!(
        output
            .matches(
                "\"values\":[null,null,-1.9682539682539681,-1.9696969696969697,-1.9710144927536233]"
            )
            .count()
            >= 2
    );
    assert!(output.matches("\"values\":[5,5,5,5,5]").count() >= 2);
    assert!(output.matches("\"values\":[20,21,22,23,24]").count() >= 2);
    assert!(output.matches("\"values\":[10,10,10,10,10]").count() >= 2);
    assert!(
            output
                .matches(
                    "\"values\":[0.4,1.170731707317073,1.5058823529411764,1.6271186440677967,1.6476964769647697]"
                )
                .count()
                >= 2
        );
    assert!(
        output
            .matches("\"values\":[null,null,null,null,null]")
            .count()
            >= 8
    );
    assert!(output.matches("\"values\":[null,null,21,22,23]").count() >= 8);
    assert!(output.matches("\"values\":[null,null,0,0,0]").count() >= 3);
    assert!(output.matches("\"values\":[null,null,2,2,2]").count() >= 2);
    assert!(output.matches("\"values\":[null,null,null,22,23]").count() >= 2);
    assert!(output.contains("\"values\":[null,null,0,0,0]"));
    assert!(output.contains("\"values\":[null,null,null,null,1]"));
    assert!(output.matches("\"values\":[null,null,null,0,null]").count() >= 2);
    assert!(output.contains("\"values\":[null,null,null,null,200]"));
    assert!(output.matches("\"values\":[null,null,100,100,200]").count() >= 2);
    assert!(output.contains("\"values\":[null,null,90,90,90]"));
    assert!(
        output.contains(
            "\"values\":[null,null,333.3333333333333,333.3333333333333,666.6666666666666]"
        )
    );
    assert!(output.contains(
        "\"values\":[null,null,0.0003333333333333333,0.0003333333333333333,0.0003333333333333333]"
    ));
    assert!(output.matches("\"values\":[null,null,1,1,1]").count() >= 2);
    assert!(
        output
            .matches("\"values\":[null,null,null,null,1000]")
            .count()
            >= 2
    );
    assert!(
        output.contains(
            "\"values\":[null,null,333.3333333333333,333.3333333333333,333.3333333333333]"
        )
    );
    assert!(output.matches("\"values\":[20,20.5,21,21.5,22]").count() >= 2);
    assert!(output.contains("\"values\":[null,null,null,null,null]"));
    assert!(output.contains("\"values\":[null,null,100,100,175]"));
    assert!(output.contains("\"values\":[null,null,100,100,187.5]"));
    assert!(output.matches("\"values\":[null,null,null,null,1]").count() >= 2);
    assert!(
        output
            .matches("\"values\":[null,null,null,null,100]")
            .count()
            >= 2
    );
    assert!(output.contains("\"values\":[null,null,null,null,92.3076923076923]"));
    assert!(output.contains("\"values\":[null,null,null,null,-7.6923076923076925]"));
    assert!(output.contains("\"values\":[null,null,null,null,80]"));
    assert!(output.contains("\"values\":[null,null,null,null,66.66666666666667]"));
    assert!(output.contains("\"values\":[null,null,null,null,-1.3333333333333333]"));
    assert!(output.contains(
        "\"values\":[null,null,0.3333333333333333,0.3333333333333333,0.3333333333333333]"
    ));
    assert!(output.contains("\"values\":[null,null,1.2,1.2,2]"));
    assert!(output.matches("\"values\":[null,null,100,100,150]").count() >= 2);
    assert!(output.contains("\"values\":[null,null,30,30,110]"));
    assert!(output.contains("\"values\":[null,null,null,null,70]"));
    assert!(output.contains("\"values\":[null,null,null,null,210]"));
    assert!(output.contains("\"values\":[null,null,null,null,80]"));
    assert!(
        output
            .matches("\"values\":[null,null,null,null,210]")
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,null,80]")
            .count()
            >= 2
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,null,100]")
            .count()
            >= 4
    );
    assert!(output.contains("\"values\":[null,null,null,null,50]"));
    assert!(output.contains("\"values\":[null,null,100,100,166.66666666666666]"));
    assert!(output.contains("\"values\":[null,null,null,null,1.3333333333333333]"));
    assert!(
        output
            .matches("\"values\":[1000,2000,3000,4000,5000]")
            .count()
            >= 2
    );
    assert!(output.matches("\"values\":[0.1,0.1,0.1,0.1,0.1]").count() >= 2);
    assert!(output.matches("\"values\":[1,1,1,1,1]").count() >= 4);
    assert!(output.matches("\"values\":[null,100,200,300,400]").count() >= 2);
    assert!(
        output
            .matches("\"values\":[null,5,9.761904761904763,14.30735930735931,18.65518539431583]")
            .count()
            >= 2
    );
    assert!(output.matches("\"values\":[500,500,500,500,500]").count() >= 2);
    assert!(output.contains("\"values\":[null,null,0.5,0.5,0.5]"));
    assert!(output.contains("\"values\":[null,null,null,0.5,0.5]"));
    assert!(output.contains("\"values\":[null,null,null,0,0]"));
    assert!(output.contains("\"values\":[null,null,21,22,23]"));
    assert!(output.contains(
        "\"values\":[null,null,22.632993161855453,23.632993161855453,24.632993161855453]"
    ));
    assert!(output.contains(
        "\"values\":[null,null,19.367006838144547,20.367006838144547,21.367006838144547]"
    ));
    assert!(output.contains("\"values\":[20,21,22,23,24]"));
    assert!(output.contains("\"values\":[21,22,23,24,25]"));
    assert!(output.contains("\"values\":[20,20.5,21.25,22.125,23.0625]"));
    assert!(output.contains("\"values\":[24,32.5,37.25,40.125,42.0625]"));
    assert!(output.contains("\"values\":[16,8.5,5.25,4.125,4.0625]"));
    assert!(
        output.contains(
            "\"values\":[0,null,26.666666666666664,26.666666666666664,26.666666666666664]"
        )
    );
    assert!(output.contains("\"values\":[1,1,1,1,1]"));
    assert!(output.contains("\"values\":[null,null,null,10,10]"));
    assert!(output.contains("\"values\":[null,null,null,0,0]"));
    assert!(output.contains("\"values\":[null,null,null,null,100]"));
    assert!(output.contains("\"values\":[20,20.5,21,21.5,22]"));
    assert!(
        output.contains(
            "\"values\":[20,21.5,22.632993161855474,23.73606797749979,24.82842712474619]"
        )
    );
    assert!(
        output.contains(
            "\"values\":[20,19.5,19.367006838144526,19.26393202250021,19.17157287525381]"
        )
    );
    assert!(output.contains("\"values\":[null,null,101,101,201]"));
    for index in 94..=96 {
        assert_eq!(
            parsed["plots"][index]["values"],
            serde_json::json!([null, null, null, null, null])
        );
    }
    assert!(output.contains("\"values\":[null,null,null,null,150]"));
    assert!(output.contains("\"values\":[null,null,null,null,250]"));
    assert!(output.contains("\"values\":[null,null,null,null,50]"));
    assert!(output.contains("\"values\":[null,null,100,100,166.66666666666666]"));
    assert!(output.contains("\"values\":[null,null,null,null,166.66666666666666]"));
    assert!(output.contains("\"values\":[null,null,160,160,333.3333333333333]"));
    assert!(output.contains("\"values\":[null,null,40,40,0]"));
    assert!(output.contains("\"values\":[null,null,100,100,150]"));
    assert!(output.contains("\"values\":[null,null,100,100,250]"));
    assert!(output.contains("\"values\":[null,null,100,100,50]"));
    assert!(output.contains("\"values\":[null,null,null,null,null]"));
    assert!(output.contains("\"values\":[null,null,null,null,null]"));
    assert!(output.contains("\"values\":[null,null,null,null,null]"));
    assert!(output.contains("\"values\":[null,null,null,null,50]"));
    assert!(output.contains("\"values\":[null,20,21,22,23]"));
    assert!(output.contains("\"values\":[10,20,21,22,23]"));
    assert!(output.contains("\"values\":[0,1,1,1,1]"));
    assert!(
        output
            .matches("\"values\":[null,null,null,null,100]")
            .count()
            >= 4
    );
    assert!(output.contains("\"values\":[null,null,90,90,100]"));
    assert!(output.contains("\"values\":[null,null,0,0,100]"));
    assert!(output.contains("\"values\":[10,11,12,13,14]"));
    assert!(output.contains("\"values\":[null,null,90,90,190]"));
    assert!(output.contains("\"values\":[null,null,10,10,10]"));
    assert!(output.contains("\"values\":[null,20.5,21.5,22.5,23.5]"));
    assert!(output.contains("\"values\":[null,null,null,null,150]"));
    assert!(output.contains("\"values\":[null,null,null,null,100]"));
    assert!(output.contains("\"values\":[null,null,100,100,300]"));
    assert!(output.matches("\"values\":[0,1,0,0,0]").count() >= 4);
    assert!(output.matches("\"values\":[0,0,1,0,0]").count() >= 2);
    assert!(output.matches("\"values\":[null,null,0,0,1]").count() >= 5);
    assert!(output.matches("\"values\":[0,0,1,1,1]").count() >= 3);
    assert!(
        output
            .matches(
                "\"values\":[null,null,0.9999999999999858,1.0000000000000284,1.0000000000000284]"
            )
            .count()
            >= 2
    );
    assert!(
        output
            .matches(
                "\"values\":[null,null,0.6666666666666572,0.6666666666666856,0.6666666666666856]"
            )
            .count()
            >= 2
    );
    assert!(output.contains("\"values\":[null,null,null,null,1]"));
    assert!(
        output
            .matches("\"values\":[null,null,null,null,2500]")
            .count()
            >= 2
    );
    assert!(output.matches("\"values\":[null,null,20,21,22]").count() >= 2);
    for index in [40, 163] {
        assert_eq!(
            parsed["plots"][index]["values"],
            serde_json::json!([null, null, null, 100, 100])
        );
    }
    assert_eq!(
        parsed["plots"][164]["values"],
        serde_json::json!([null, null, null, 0, 0])
    );
    for index in [169, 170] {
        assert_eq!(
            parsed["plots"][index]["values"],
            serde_json::json!([null, null, null, null, null])
        );
    }
    assert!(
        output
            .matches("\"values\":[null,null,null,null,150]")
            .count()
            >= 5
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,null,100]")
            .count()
            >= 7
    );
    assert!(
        output
            .matches("\"values\":[null,null,null,null,50]")
            .count()
            >= 2
    );
    assert!(output.contains("\"values\":[null,20.5,21.5,22.5,23.5]"));
    assert!(output.matches("\"values\":[null,100,100,100,100]").count() >= 1);
    assert!(output.contains(
            "\"values\":[null,0.0975609756097561,0.09302325581395349,0.08888888888888889,0.0851063829787234]"
        ));
    assert!(output.matches("\"values\":[null,12,13,14,15]").count() >= 2);
    assert!(output.matches("\"values\":[null,9,10,11,12]").count() >= 2);
    assert!(output.contains("\"values\":[0,0,0,0,0]"));
    assert!(output.contains("\"values\":[0,1,1,1,1]"));
    assert!(output.matches("\"values\":[null,41,43,45,47]").count() >= 2);
    assert!(
        output
            .matches("\"values\":[20.01,21.01,22.01,23.01,24.01]")
            .count()
            >= 2
    );
}

#[test]
fn runs_legacy_v4_security_provider_fixture() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/legacy/v4/runtime/security_provider_legacy.pine"),
        bars_path: workspace_path("tests/fixtures/legacy/v4/runtime/security_chart_bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        request_bars: vec![
            parse_request_bars_spec(&format!(
                "NYSE:IBM:5={}",
                workspace_path("tests/fixtures/legacy/v4/runtime/security_request_5m.csv")
            ))
            .expect("legacy request bars"),
        ],
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("legacy security CLI fixture");
    assert_snapshot("runtime_legacy_v4_security_provider.json", &output);
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::Incremental)
            .expect("incremental legacy security CLI fixture"),
        output
    );
    assert_eq!(
        run_json_with_options_in_mode(&options, ExecutionMode::RealtimeHistory)
            .expect("realtime-history legacy security CLI fixture"),
        output
    );
    assert!(output.contains(r#""values":[null,null,100,100,200]"#));
    assert!(output.contains(r#""diagnostics":[]"#));
}

#[test]
fn legacy_v4_security_cli_missing_provider_error_is_source_spanned() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/legacy/v4/runtime/security_provider_legacy.pine"),
        bars_path: workspace_path("tests/fixtures/legacy/v4/runtime/security_chart_bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        request_bars: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let error = run_json_with_options(&options).expect_err("legacy provider data is required");
    assert_eq!(
        error,
        "runtime failed: legacy security at source span 52..84: missing request data for symbol `NYSE:IBM` timeframe `5`"
    );
}

#[test]
fn runs_imported_function_with_library_source_integration_fixture() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/import.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: vec![LibrarySourceSpec {
            key: "user/lib/1".to_owned(),
            path: workspace_path("tests/fixtures/libraries/import_lib.pine"),
        }],
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: None,
    };

    let output = run_json_with_options(&options).expect("import integration fixture");

    assert!(output.contains("\"values\":[4,6,8,10]"));
}

#[test]
fn run_json_treats_strategy_exit_wrong_entry_as_noop() {
    let base = std::env::temp_dir().join(format!(
        "pine-cli-wrong-entry-{}-{}",
        std::process::id(),
        line!()
    ));
    let bars_path = base.with_extension("csv");
    fs::write(
        &bars_path,
        "time,open,high,low,close,volume\n0,1,1,1,1,1\n1,2,2,2,2,1\n2,3,3,3,3,1\n",
    )
    .expect("write bars");

    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/strategy_exit_unmatched_from_entry_noop.pine"),
        bars_path: bars_path.display().to_string(),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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
    let output = run_json_with_options(&options).expect("strategy no-op output");

    assert!(output.contains(
            "\"orders\":[{\"id\":\"L\",\"barIndex\":1,\"time\":1,\"direction\":\"strategy.long\",\"qty\":2,\"price\":2}]"
        ));
    assert!(output.contains("\"trades\":[]"));
    assert!(output.contains("\"position\":[{\"barIndex\":1,\"size\":2,\"avgPrice\":2}]"));
    assert!(output.contains("\"diagnostics\":[]"));
    assert!(!output.contains("\"direction\":\"strategy.exit\""));
    assert!(!output.contains("pending"));
    assert!(!output.contains("reserved"));
    let _ = fs::remove_file(bars_path);
}

#[test]
fn run_output_renders_strategy_order_alert_template() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/strategy_exit_metadata.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: Some(StrategyAlertTemplateOptions {
            template: "Order: {{strategy.order.alert_message}}".to_owned(),
            index: 1,
        }),
        strategy_running_alert: None,
    };

    let output = run_output_with_options(&options).expect("rendered alert template");

    assert_eq!(output, "Order: loss alert");
}

#[test]
fn run_output_rejects_unknown_strategy_order_alert_placeholder() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/strategy_exit_metadata.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: Some(StrategyAlertTemplateOptions {
            template: "{{close}}".to_owned(),
            index: 1,
        }),
        strategy_running_alert: None,
    };

    let error = run_output_with_options(&options).expect_err("unknown placeholder fails");

    assert!(error.contains("unsupported strategy order-fill alert placeholder `{{close}}`"));
}

#[test]
fn run_output_renders_strategy_running_alert() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/strategy_exit_metadata.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: Some(StrategyRunningAlertOptions {
            config: RunningAlertConfig::new_strategy_order_fills(
                "snapshot-1",
                "NYSE:IBM",
                "1",
                "Running: {{strategy.order.alert_message}}",
            ),
            index: 1,
        }),
    };

    let output = run_output_with_options(&options).expect("rendered running alert");

    assert_eq!(output, "Running: loss alert");
}

#[test]
fn run_output_rejects_unknown_strategy_running_alert_placeholder() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/strategy_exit_metadata.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
        chart_context: ChartContext::default(),
        profile: false,
        request_bars: Vec::new(),
        bar_calendars_path: None,
        currency_rates_path: None,
        library_sources: Vec::new(),
        input_overrides: Vec::new(),
        strategy_alert_template: None,
        strategy_running_alert: Some(StrategyRunningAlertOptions {
            config: RunningAlertConfig::new_strategy_order_fills(
                "snapshot-1",
                "NYSE:IBM",
                "1",
                "{{close}}",
            ),
            index: 1,
        }),
    };

    let error = run_output_with_options(&options).expect_err("unknown placeholder fails");

    assert!(error.contains("unsupported strategy order-fill alert placeholder `{{close}}`"));
}

#[test]
fn run_json_keeps_strategy_alert_template_output_out_of_default_json() {
    let options = RunOptions {
        path: workspace_path("tests/fixtures/runtime/strategy_exit_metadata.pine"),
        bars_path: workspace_path("tests/fixtures/runtime/bars.csv"),
        standard_ohlc_path: None,
        magnifier_bars_path: None,
        session_windows_path: None,
        strategy_properties: None,
        execution_times_path: None,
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

    let output = run_json_with_options(&options).expect("default strategy alert JSON");

    assert!(output.contains("\"message\":\"loss alert\""));
    assert!(!output.contains("renderedMessage"));
}
