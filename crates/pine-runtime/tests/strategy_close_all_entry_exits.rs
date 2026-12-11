//! A `strategy.exit` without `from_entry` covers the entries open when it is
//! placed. When `strategy.close` flattens the position, the exit has nothing
//! left to close and must not bind to a later entry, even an opposite one.

use pine_runtime::{
    Bar, BarUpdate, HistoricalRuntime, RealtimeRuntime, RuntimeResult, public_runtime_result_json,
    run_historical,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn compile(source: &str) -> pine_ir::HirProgram {
    let analysis = analyze_source(&SourceFile::new("close-all-entry-exits.pine", source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{source}\n{:?}",
        analysis.diagnostics
    );
    analysis.hir.unwrap()
}

fn bars() -> Vec<Bar> {
    (0..12)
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
    // Distinct programs allocate different call sites, so plot IDs differ;
    // all plotted values remain comparable.
    for plot in value["plots"].as_array_mut().unwrap() {
        plot.as_object_mut().unwrap().remove("id");
    }
    value
}

/// Entry "L" is the only entry while the exit is placed, so an exit without
/// `from_entry` must behave exactly like the same exit bound to "L".
fn assert_matches_bound_exit(omitted: &str, bound: &str) -> Vec<RuntimeResult> {
    let omitted_runs = runs(omitted);
    for (expected, actual) in runs(bound).iter().zip(&omitted_runs) {
        assert_eq!(comparable(actual), comparable(expected), "{omitted}");
        let diagnostics = &actual.strategy.as_ref().unwrap().diagnostics;
        assert!(diagnostics.is_empty(), "{omitted}: {diagnostics:?}");
    }
    omitted_runs
}

/// A long of 2 fills at 102 on bar 2. From then on, while the position is
/// open, the exit is placed at levels the long never reaches. strategy.close
/// flattens it at 105 on bar 5, and a short of 2 fills at 108 on bar 8. For a
/// short those levels are immediately marketable.
fn reversal_script(version: u8, from_entry: &str, levels: &str) -> String {
    format!(
        "//@version={version}\nstrategy(\"close all-entry exits\")\nif bar_index == 1\n    strategy.entry(\"L\", strategy.long, qty=2)\nif strategy.position_size > 0\n    strategy.exit(\"X\"{from_entry}, {levels})\nif bar_index == 4\n    strategy.close(\"L\")\nif bar_index == 7\n    strategy.entry(\"S\", strategy.short, qty=2)\nplot(strategy.position_size)\n"
    )
}

#[test]
fn full_close_cancels_exits_without_from_entry_in_all_execution_modes() {
    let shapes = [
        "limit=close * 1.5",
        "stop=close * 0.5",
        "stop=close * 0.5, limit=close * 1.5",
        "limit=close * 1.5, qty=1",
        "limit=close * 1.5, qty_percent=50",
        "stop=close * 0.5, qty_percent=50",
        // na leaves the stop unspecified, so this is a limit-only exit.
        "stop=na, limit=close * 1.5, qty_percent=50",
    ];
    for version in [4, 5, 6] {
        for levels in shapes {
            let omitted = reversal_script(version, "", levels);
            let results =
                assert_matches_bound_exit(&omitted, &reversal_script(version, ", \"L\"", levels));
            for result in results {
                let strategy = result.strategy.unwrap();
                assert!(
                    strategy.orders.iter().all(|order| order.id != "X"),
                    "{omitted}: {:?}",
                    strategy.orders
                );
                assert_eq!(strategy.trades.len(), 1, "{omitted}");
                assert_eq!(
                    strategy.position.last().map(|snapshot| snapshot.size),
                    Some(-2.0),
                    "{omitted}"
                );
            }
        }
    }
}

#[test]
fn partial_close_keeps_exits_without_from_entry_in_all_execution_modes() {
    // strategy.close(qty=1) leaves 1 open at 104 on bar 4; the limit at 108
    // then closes that remainder on a later bar. The bar depends on the
    // chart's limit-fill settings, so only the order of events is asserted.
    for version in [4, 5, 6] {
        let script = |from_entry: &str| {
            format!(
                "//@version={version}\nstrategy(\"partial close\")\nif bar_index == 1\n    strategy.entry(\"L\", strategy.long, qty=2)\nif strategy.position_size > 0\n    strategy.exit(\"X\"{from_entry}, limit=108)\nif bar_index == 3\n    strategy.close(\"L\", qty=1)\nplot(strategy.position_size)\n"
            )
        };
        let omitted = script("");
        for result in assert_matches_bound_exit(&omitted, &script(", \"L\"")) {
            let strategy = result.strategy.unwrap();
            let exits: Vec<_> = strategy
                .orders
                .iter()
                .filter(|order| order.id == "X")
                .map(|order| (order.bar_index, order.qty))
                .collect();
            assert!(
                matches!(exits[..], [(bar, qty)] if bar > 4 && qty == 1.0),
                "{omitted}: {exits:?}"
            );
            assert_eq!(strategy.trades.len(), 2, "{omitted}");
            assert_eq!(
                strategy.position.last().map(|snapshot| snapshot.size),
                Some(0.0),
                "{omitted}"
            );
        }
    }
}
