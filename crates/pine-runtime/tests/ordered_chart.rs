//! Ordered chart snapshots: ordinal bars that may share timestamps and end
//! with unconfirmed preview rows.
use pine_runtime::{
    Bar, HistoricalRuntime, ORDERED_CHART_INPUT_CONTRACT, public_runtime_result_json,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

const SOURCE_TIME: i64 = 1_700_000_040_000;

const STATES: &str = r#"//@version=6
indicator("ordered")
var count = 0
count += 1
plot(ta.sma(close, 2))
plot(time)
plot(bar_index)
plot(barstate.isconfirmed ? 1 : 0)
plot(barstate.islast ? 1 : 0)
plot(barstate.islastconfirmedhistory ? 1 : 0)
plot(barstate.isrealtime ? 1 : 0)
plot(last_bar_index)
plot(count)
"#;

fn compile(source: &str) -> pine_ir::HirProgram {
    analyze_source(&SourceFile::new("ordered.pine", source))
        .hir
        .expect("program compiles")
}

fn bar(time: i64, close: f64) -> Bar {
    Bar {
        time,
        open: close - 2.0,
        high: close,
        low: close - 2.0,
        close,
        volume: 2.0,
    }
}

fn same_clock(closes: &[f64]) -> Vec<Bar> {
    closes
        .iter()
        .map(|close| bar(SOURCE_TIME, *close))
        .collect()
}

fn plots(runtime: &HistoricalRuntime<'_>) -> Vec<Vec<Option<f64>>> {
    runtime
        .result()
        .plots
        .iter()
        .map(|plot| plot.values.iter().map(|value| value.as_f64()).collect())
        .collect()
}

fn ordered<'a>(
    program: &'a pine_ir::HirProgram,
    bars: &[Bar],
    closed: &[bool],
) -> HistoricalRuntime<'a> {
    let mut runtime = HistoricalRuntime::new(program);
    runtime.execute_ordered_chart(bars, closed, None).unwrap();
    runtime
}

#[test]
fn contract_name_is_stable() {
    assert_eq!(ORDERED_CHART_INPUT_CONTRACT, "ordered-chart-input/1");
}

#[test]
fn equal_timestamps_stay_distinct_bars_and_previews_follow_the_confirmed_prefix() {
    let program = compile(STATES);
    let runtime = ordered(
        &program,
        &same_clock(&[102.0, 104.0, 106.0]),
        &[true, false, false],
    );
    let t = Some(SOURCE_TIME as f64);
    assert_eq!(
        plots(&runtime),
        vec![
            vec![None, Some(103.0), Some(105.0)],
            vec![t, t, t],
            vec![Some(0.0), Some(1.0), Some(2.0)],
            vec![Some(1.0), Some(0.0), Some(0.0)],
            vec![Some(0.0), Some(0.0), Some(1.0)],
            vec![Some(1.0), Some(0.0), Some(0.0)],
            vec![Some(0.0), Some(1.0), Some(1.0)],
            vec![Some(2.0); 3],
            vec![Some(1.0), Some(2.0), Some(3.0)],
        ]
    );
}

#[test]
fn a_fully_confirmed_increasing_snapshot_matches_ordinary_history() {
    let program = compile(STATES);
    let bars: Vec<Bar> = (0..6)
        .map(|index| bar(SOURCE_TIME + index * 60_000, 100.0 + (index % 3) as f64))
        .collect();
    let snapshot = ordered(&program, &bars, &[true; 6]);
    let mut ordinary = HistoricalRuntime::new(&program);
    let skip = ordinary.initialize_historical_dataset(&bars, None).unwrap();
    for bar in &bars[skip..] {
        ordinary.append_bar(*bar).unwrap();
    }
    assert_eq!(
        public_runtime_result_json(&snapshot.result()),
        public_runtime_result_json(&ordinary.result())
    );
}

#[test]
fn the_last_confirmed_row_is_counted_inside_the_calculation_window() {
    let program = compile(
        "//@version=6\nindicator(\"window\", calc_bars_count=3)\nplot(close)\nplot(barstate.isconfirmed ? 1 : 0)\nplot(barstate.islast ? 1 : 0)\nplot(barstate.islastconfirmedhistory ? 1 : 0)\n",
    );
    let runtime = ordered(
        &program,
        &same_clock(&[1.0, 2.0, 3.0, 4.0, 5.0]),
        &[true, true, true, false, false],
    );
    assert_eq!(
        plots(&runtime),
        vec![
            vec![Some(3.0), Some(4.0), Some(5.0)],
            vec![Some(1.0), Some(0.0), Some(0.0)],
            vec![Some(0.0), Some(0.0), Some(1.0)],
            vec![Some(1.0), Some(0.0), Some(0.0)],
        ]
    );
}

fn rejection(
    runtime: &mut HistoricalRuntime<'_>,
    bars: &[Bar],
    closed: &[bool],
    clocks: Option<&[i64]>,
) -> String {
    let error = runtime
        .execute_ordered_chart(bars, closed, clocks)
        .unwrap_err()
        .message;
    assert!(error.starts_with("E_ORDERED_CHART_INPUT: "), "{error}");
    error
}

#[test]
fn invalid_snapshots_fail_before_execution() {
    let program = compile(STATES);
    let bars = same_clock(&[1.0, 2.0, 3.0]);
    let decreasing = [bar(SOURCE_TIME, 1.0), bar(SOURCE_TIME - 1, 2.0)];
    let clocks = [1_i64, 2];
    let mut runtime = HistoricalRuntime::new(&program);
    for (error, message) in [
        (
            rejection(&mut runtime, &bars, &[true, true], None),
            "must match",
        ),
        (
            rejection(&mut runtime, &bars, &[true; 3], Some(&clocks[..])),
            "must match",
        ),
        (
            rejection(&mut runtime, &decreasing, &[true, true], None),
            "nondecreasing",
        ),
        (
            rejection(&mut runtime, &bars, &[true, false, true], None),
            "cannot follow an unconfirmed",
        ),
    ] {
        assert!(error.contains(message), "{error}");
    }
    // Rejected input left the runtime unused.
    runtime
        .execute_ordered_chart(&bars, &[true, true, false], None)
        .unwrap();
    assert_eq!(plots(&runtime)[2], vec![Some(0.0), Some(1.0), Some(2.0)]);
}

#[test]
fn strategies_need_host_owned_accounts() {
    let program = compile("//@version=6\nstrategy(\"s\")\nplot(close)\n");
    let error = HistoricalRuntime::new(&program)
        .execute_ordered_chart(&same_clock(&[1.0]), &[true], None)
        .unwrap_err()
        .message;
    assert_eq!(
        error,
        "E_ORDERED_CHART_INPUT: strategies on ordered charts require external account execution"
    );
}
