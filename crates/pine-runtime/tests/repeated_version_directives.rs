//! Published TradingView strategies repeat an identical `//@version=N`
//! annotation where sections from other scripts were pasted in. A repeated
//! annotation selects the same dialect, so the script must run exactly as it
//! does with a single annotation. Annotations naming different versions stay
//! rejected.

use pine_runtime::{
    Bar, BarUpdate, HistoricalRuntime, RealtimeRuntime, RuntimeResult, public_runtime_result_json,
    run_historical,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn compile(source: &str) -> pine_ir::HirProgram {
    let analysis = analyze_source(&SourceFile::new("repeated-version.pine", source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{source}\n{:?}",
        analysis.diagnostics
    );
    analysis.hir.unwrap()
}

/// A triangle wave, so the two moving averages cross in both directions.
fn bars() -> Vec<Bar> {
    (0..48)
        .map(|i| {
            let close = 100.0 + 2.0 * (((i % 8) as f64) - 4.0).abs();
            Bar {
                time: 1_700_000_000_000 + i * 60_000,
                open: close - 0.5,
                high: close + 1.0,
                low: close - 1.0,
                close,
                volume: 100.0,
            }
        })
        .collect()
}

fn runs(source: &str) -> Vec<RuntimeResult> {
    let program = compile(source);
    let bars = bars();
    let mut incremental = HistoricalRuntime::new(&program);
    let mut realtime = RealtimeRuntime::new(&program);
    let mut forming = RealtimeRuntime::new(&program);
    for bar in &bars {
        incremental.append_bar(*bar).unwrap();
        realtime.update(BarUpdate::historical(*bar)).unwrap();
        forming.update(BarUpdate::forming(*bar)).unwrap();
        forming.update(BarUpdate::forming(*bar)).unwrap();
        forming.update(BarUpdate::confirmed(*bar)).unwrap();
    }
    vec![
        run_historical(&program, &bars).unwrap(),
        incremental.result(),
        realtime.result(),
        forming.result(),
    ]
}

fn comparable(result: &RuntimeResult) -> serde_json::Value {
    let mut value: serde_json::Value =
        serde_json::from_str(&public_runtime_result_json(result)).unwrap();
    // Plot IDs come from call-site positions, which the extra comment lines
    // shift; all plotted values remain comparable.
    for plot in value["plots"].as_array_mut().unwrap() {
        plot.as_object_mut().unwrap().remove("id");
    }
    value
}

/// `extra` is inserted at the marked points: after a pasted section header,
/// inside an `if` block, and before the last plot.
fn crossover_script(version: u8, extra: &str) -> String {
    let (sma, crossover, crossunder) = if version >= 5 {
        ("ta.sma", "ta.crossover", "ta.crossunder")
    } else {
        ("sma", "crossover", "crossunder")
    };
    let block_extra = if extra.is_empty() {
        String::new()
    } else {
        format!("    {extra}")
    };
    format!(
        "//@version={version}\nstrategy(\"repeated version\", overlay=true)\n// pasted section\n{extra}fast = {sma}(close, 2)\nslow = {sma}(close, 4)\nif {crossover}(fast, slow)\n    strategy.entry(\"L\", strategy.long)\n{block_extra}if {crossunder}(fast, slow)\n    strategy.close(\"L\")\n{extra}plot(fast)\nplot(strategy.position_size)\n"
    )
}

#[test]
fn repeated_identical_version_directives_run_like_one_in_all_execution_modes() {
    for version in [4, 5, 6] {
        let single = crossover_script(version, "");
        let repeated = crossover_script(version, &format!("//@version={version}\n"));
        assert_eq!(repeated.matches("@version").count(), 4, "{repeated}");

        let expected = runs(&single);
        let actual = runs(&repeated);
        let strategy = expected[0].strategy.as_ref().unwrap();
        assert!(
            strategy.trades.len() >= 2,
            "{single}: {:?}",
            strategy.trades
        );
        for (expected, actual) in expected.iter().zip(&actual) {
            assert_eq!(comparable(actual), comparable(expected), "{repeated}");
            let diagnostics = &actual.strategy.as_ref().unwrap().diagnostics;
            assert!(diagnostics.is_empty(), "{repeated}: {diagnostics:?}");
        }
    }
}

#[test]
fn conflicting_version_directives_stay_rejected() {
    let source = crossover_script(5, "//@version=6\n");
    let analysis = analyze_source(&SourceFile::new("conflicting-version.pine", &source));
    let codes: Vec<_> = analysis
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(
        codes,
        vec!["E_LANGUAGE_VERSION_DUPLICATE"; 3],
        "{source}: {:?}",
        analysis.diagnostics
    );
    assert!(analysis.hir.is_none());
}
