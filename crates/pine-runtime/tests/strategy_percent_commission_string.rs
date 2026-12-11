//! Published v4 and v5 strategies pass `commission_type="percent"` instead of
//! `strategy.commission.percent`, and TradingView reports the declared value as
//! a percent commission. Both spellings must run identically.

use pine_runtime::{
    Bar, BarUpdate, HistoricalRuntime, RealtimeRuntime, RuntimeResult, public_runtime_result_json,
    run_historical,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn compile(source: &str) -> pine_ir::HirProgram {
    let analysis = analyze_source(&SourceFile::new("percent-commission.pine", source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{source}\n{:?}",
        analysis.diagnostics
    );
    analysis.hir.unwrap()
}

fn bars() -> Vec<Bar> {
    (0..10)
        .map(|i| Bar {
            time: 1_700_000_000_000 + i * 60_000,
            open: 100.0 + i as f64,
            high: 102.0 + i as f64,
            low: 98.0 + i as f64,
            close: 100.0 + i as f64,
            volume: 100.0,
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
    // Plot IDs come from call-site positions, which the different argument
    // spellings shift; all plotted values remain comparable.
    for plot in value["plots"].as_array_mut().unwrap() {
        plot.as_object_mut().unwrap().remove("id");
    }
    value
}

/// A long of 2 is entered on bar 1 and closed on bar 5, so both fills pay the
/// commission.
fn script(version: u8, commission: &str) -> String {
    format!(
        "//@version={version}\nstrategy(\"percent commission\", {commission})\nif bar_index == 1\n    strategy.entry(\"L\", strategy.long, qty=2)\nif bar_index == 5\n    strategy.close(\"L\")\nplot(strategy.netprofit)\n"
    )
}

fn profit(result: &RuntimeResult) -> f64 {
    let trades = &result.strategy.as_ref().unwrap().trades;
    assert_eq!(trades.len(), 1, "{trades:?}");
    trades[0].profit
}

#[test]
fn percent_commission_string_matches_the_constant_in_all_execution_modes() {
    for version in [4, 5] {
        for literal in ["\"percent\"", "'percent'"] {
            let spelled = script(
                version,
                &format!("commission_type={literal}, commission_value=0.5"),
            );
            let constant = script(
                version,
                "commission_type=strategy.commission.percent, commission_value=0.5",
            );
            let free = script(version, "commission_value=0");

            let expected = runs(&constant);
            let actual = runs(&spelled);
            let without_commission = runs(&free);
            for ((expected, actual), free) in expected.iter().zip(&actual).zip(&without_commission)
            {
                assert_eq!(comparable(actual), comparable(expected), "{spelled}");
                assert!(
                    profit(actual) < profit(free) - 1.0,
                    "{spelled}: {} vs {}",
                    profit(actual),
                    profit(free)
                );
                let diagnostics = &actual.strategy.as_ref().unwrap().diagnostics;
                assert!(diagnostics.is_empty(), "{spelled}: {diagnostics:?}");
            }
        }
    }
}
