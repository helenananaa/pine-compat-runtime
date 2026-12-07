use pine_runtime::{
    Bar, HISTORY_EXTENSION_UNSUPPORTED, HistoricalRuntime, history_extension_blocker,
    public_runtime_result_json,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

const STRATEGY: &str = r#"//@version=6
strategy("Brackets", initial_capital=10000, pyramiding=2, default_qty_type=strategy.percent_of_equity, default_qty_value=20, commission_type=strategy.commission.percent, commission_value=0.05)
r = ta.rsi(close, 5)
if r < 35
    strategy.entry("L", strategy.long, limit=close - 0.3)
if r > 65
    strategy.entry("S", strategy.short, stop=close - 0.2)
strategy.exit("XL", "L", profit=80, loss=60)
strategy.exit("XS", "S", trail_points=50, trail_offset=20)
plot(r)
"#;

const INDICATOR: &str = r#"//@version=6
indicator("State")
var count = 0
basis = ta.ema(close, 10)
if ta.cross(close, basis)
    count += 1
    label.new(bar_index, high, str.tostring(count))
plot(basis)
plot(count)
"#;

fn compile(source: &str) -> pine_ir::HirProgram {
    analyze_source(&SourceFile::new("extension.pine", source))
        .hir
        .expect("program compiles")
}

fn bars(count: usize) -> Vec<Bar> {
    (0..count)
        .map(|index| {
            let close = 100.0 + 10.0 * (index as f64 / 7.0).sin() + ((index * 7) % 5) as f64 * 0.3;
            let open = if index % 2 == 0 {
                close + 0.5
            } else {
                close - 0.5
            };
            Bar {
                time: 1_700_000_000_000 + index as i64 * 60_000,
                open,
                high: open.max(close) + 1.0,
                low: open.min(close) - 1.0,
                close,
                volume: 10.0,
            }
        })
        .collect()
}

fn executed<'a>(program: &'a pine_ir::HirProgram, bars: &[Bar]) -> HistoricalRuntime<'a> {
    let mut runtime = HistoricalRuntime::new(program);
    let first = runtime.initialize_historical_dataset(bars, None).unwrap();
    for bar in &bars[first..] {
        runtime.append_bar(*bar).unwrap();
    }
    runtime
}

fn extended(program: &pine_ir::HirProgram, bars: &[Bar], first: usize, steps: &[usize]) -> String {
    let mut runtime = executed(program, &bars[..first]);
    let mut count = first;
    for step in steps {
        let next = &bars[count..count + step];
        runtime.extend_historical_dataset(next, None).unwrap();
        for bar in next {
            runtime.append_bar(*bar).unwrap();
        }
        count += step;
    }
    assert_eq!(count, bars.len());
    public_runtime_result_json(&runtime.result())
}

#[test]
fn extension_equals_one_dataset_of_every_bar() {
    let bars = bars(300);
    for source in [STRATEGY, INDICATOR] {
        let program = compile(source);
        assert_eq!(history_extension_blocker(&program), None);
        let complete = public_runtime_result_json(&executed(&program, &bars).result());
        assert_eq!(extended(&program, &bars, 200, &[1; 100]), complete);
        assert_eq!(extended(&program, &bars, 40, &[7, 50, 1, 2, 200]), complete);
    }
}

#[test]
fn horizon_reads_requests_and_initial_windows_block_extension() {
    let header = "//@version=6\nindicator(\"Blocked\")\n";
    for read in [
        "plot(last_bar_index)",
        "plot(last_bar_time)",
        "plot(barstate.islast ? 1 : 0)",
        "plot(barstate.islastconfirmedhistory ? 1 : 0)",
        "plot(chart.right_visible_bar_time)",
        "plot(session.islastbar ? 1 : 0)",
        "plot(session.islastbar_regular ? 1 : 0)",
        "f() =>\n    last_bar_index - bar_index\nplot(f())",
    ] {
        let program = compile(&format!("{header}{read}\n"));
        assert_eq!(
            history_extension_blocker(&program),
            Some("the script reads where the dataset ends"),
            "{read}"
        );
    }
    let requested = compile(&format!(
        "{header}plot(request.security(\"OTHER\", \"1\", close))\n"
    ));
    assert_eq!(
        history_extension_blocker(&requested),
        Some("requested data is frozen with the initial dataset")
    );
    let window = compile("//@version=6\nindicator(\"Window\", calc_bars_count=5)\nplot(close)\n");
    assert!(
        history_extension_blocker(&window).is_some_and(|reason| reason.contains("calc_bars_count"))
    );
    let plain = compile(&format!(
        "{header}plot(bar_index)\nplot(barstate.isfirst ? 1 : 0)\n"
    ));
    assert_eq!(history_extension_blocker(&plain), None);
}

#[test]
fn refused_extension_leaves_the_runtime_usable() {
    let program = compile("//@version=6\nindicator(\"Horizon\")\nplot(last_bar_index)\n");
    let bars = bars(8);
    let mut runtime = executed(&program, &bars[..5]);
    let before = public_runtime_result_json(&runtime.result());
    let error = runtime
        .extend_historical_dataset(&bars[5..], None)
        .unwrap_err();
    assert!(
        error
            .message
            .starts_with(&format!("{HISTORY_EXTENSION_UNSUPPORTED}: ")),
        "{}",
        error.message
    );
    assert!(!runtime.is_execution_poisoned());
    assert_eq!(public_runtime_result_json(&runtime.result()), before);
}

#[test]
fn extension_requires_an_executed_horizon_and_following_bars() {
    let program = compile("//@version=6\nindicator(\"Plain\")\nplot(ta.sma(close, 3))\n");
    let bars = bars(10);

    let mut fresh = HistoricalRuntime::new(&program);
    assert!(fresh.extend_historical_dataset(&bars[..2], None).is_err());

    let mut runtime = HistoricalRuntime::new(&program);
    runtime
        .initialize_historical_dataset(&bars[..5], None)
        .unwrap();
    runtime.append_bar(bars[0]).unwrap();
    let error = runtime
        .extend_historical_dataset(&bars[5..], None)
        .unwrap_err();
    assert!(error.message.contains("horizon"), "{}", error.message);
    for bar in &bars[1..5] {
        runtime.append_bar(*bar).unwrap();
    }

    assert!(runtime.extend_historical_dataset(&[], None).is_err());
    assert!(
        runtime
            .extend_historical_dataset(&bars[4..6], None)
            .is_err()
    );
    assert!(
        runtime
            .extend_historical_dataset(&[bars[6], bars[5]], None)
            .is_err()
    );
    assert!(
        runtime
            .extend_historical_dataset(&bars[5..7], Some(&[1_i64][..]))
            .is_err()
    );
    assert!(!runtime.is_execution_poisoned());

    runtime.extend_historical_dataset(&bars[5..], None).unwrap();
    for bar in &bars[5..] {
        runtime.append_bar(*bar).unwrap();
    }
    assert_eq!(
        public_runtime_result_json(&runtime.result()),
        public_runtime_result_json(&executed(&program, &bars).result())
    );
}
