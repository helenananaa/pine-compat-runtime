//! `strategy.exit` levels that evaluate to Pine `na` are unspecified: a call
//! with an `na` level must behave exactly like the same call without it.

use pine_runtime::{
    Bar, BarUpdate, HistoricalRuntime, RealtimeRuntime, RuntimeResult, public_runtime_result_json,
    run_historical,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

const NA_FORMS: [&str; 4] = [
    "na",
    "float(na)",
    "close / (close - close)",
    "bar_index < 0 ? 1.0 : na",
];

fn compile(source: &str) -> pine_ir::HirProgram {
    let analysis = analyze_source(&SourceFile::new("exit-na-levels.pine", source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{source}\n{:?}",
        analysis.diagnostics
    );
    analysis.hir.unwrap()
}

fn bars() -> Vec<Bar> {
    (0..6)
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

fn assert_equivalent(reference: &str, candidate: &str) {
    let references = runs(reference);
    assert!(
        !references[0].strategy.as_ref().unwrap().trades.is_empty(),
        "reference does not trade: {reference}"
    );
    for (expected, actual) in references.into_iter().zip(runs(candidate)) {
        let comparable = |result: &RuntimeResult| {
            let mut value: serde_json::Value =
                serde_json::from_str(&public_runtime_result_json(result)).unwrap();
            // Distinct programs allocate different call sites, so plot IDs
            // differ; all plotted values remain comparable.
            for plot in value["plots"].as_array_mut().unwrap() {
                plot.as_object_mut().unwrap().remove("id");
            }
            value
        };
        assert_eq!(comparable(&actual), comparable(&expected), "{candidate}");
        let diagnostics = actual.strategy.unwrap().diagnostics;
        assert!(diagnostics.is_empty(), "{candidate}: {diagnostics:?}");
    }
}

/// A long entry filled at 101 on bar 1, an exit placed from bar 1 on, and a
/// closing market order on bar 4 so every reference closes a trade.
fn script(version: u8, from_entry: &str, levels: &str) -> String {
    let exit = if levels.is_empty() {
        String::new()
    } else {
        format!("if bar_index >= 1\n    strategy.exit(\"X\"{from_entry}, {levels})\n")
    };
    format!(
        "//@version={version}\nstrategy(\"exit levels\")\nif bar_index == 0\n    strategy.entry(\"L\", strategy.long, qty=2)\n{exit}if bar_index == 4\n    strategy.close_all()\nplot(strategy.position_size)\n"
    )
}

#[test]
fn na_levels_match_the_call_without_them_in_all_execution_modes() {
    // (reference levels, candidate levels with `{na}` placeholders). An empty
    // reference means the script never calls strategy.exit.
    let cases = [
        ("", "stop={na}"),
        ("", "limit={na}"),
        ("", "profit={na}"),
        ("", "loss={na}"),
        ("", "stop={na}, limit={na}"),
        ("", "trail_price={na}, trail_offset=50"),
        ("", "trail_points=50, trail_offset={na}"),
        ("limit=103.5", "stop={na}, limit=103.5"),
        ("stop=100.5", "stop=100.5, limit={na}"),
        ("profit=250", "stop={na}, profit=250"),
        ("stop=100.5", "stop=100.5, profit={na}"),
        ("limit=103.5", "loss={na}, limit=103.5"),
        ("loss=50", "loss=50, limit={na}"),
        ("profit=250", "loss={na}, profit=250"),
        ("loss=50", "loss=50, profit={na}"),
        ("limit=103.5, qty=1", "stop={na}, limit=103.5, qty=1"),
        (
            "stop=100.5, qty_percent=50",
            "stop=100.5, profit={na}, qty_percent=50",
        ),
    ];
    for version in [5, 6] {
        for na in NA_FORMS {
            for (reference, candidate) in cases {
                let candidate = candidate.replace("{na}", na);
                assert_equivalent(
                    &script(version, ", \"L\"", reference),
                    &script(version, ", \"L\"", &candidate),
                );
            }
        }
    }
}

#[test]
fn na_levels_match_the_call_without_them_when_from_entry_is_omitted() {
    let cases = [
        ("", "stop={na}"),
        ("profit=250", "stop={na}, profit=250"),
        ("stop=100.5", "stop=100.5, limit={na}"),
        ("loss=50", "loss=50, profit={na}"),
        ("limit=103.5, qty=1", "stop={na}, limit=103.5, qty=1"),
    ];
    for version in [5, 6] {
        for na in NA_FORMS {
            for (reference, candidate) in cases {
                let candidate = candidate.replace("{na}", na);
                assert_equivalent(
                    &script(version, "", reference),
                    &script(version, "", &candidate),
                );
            }
        }
    }
}

#[test]
fn level_that_is_na_until_ready_matches_a_call_made_once_ready() {
    for version in [5, 6] {
        let script = |body: &str| {
            format!(
                "//@version={version}\nstrategy(\"ready level\")\nif bar_index == 0\n    strategy.entry(\"L\", strategy.long, qty=2)\n{body}if bar_index == 5\n    strategy.close_all()\nplot(strategy.position_size)\n"
            )
        };
        assert_equivalent(
            &script("if bar_index >= 3\n    strategy.exit(\"X\", \"L\", stop=103.5)\n"),
            &script(
                "level = bar_index >= 3 ? 103.5 : na\nif bar_index >= 1\n    strategy.exit(\"X\", \"L\", stop=level)\n",
            ),
        );
        // The average price is na while flat, so an exit called on every bar
        // acts only while a position is open.
        assert_equivalent(
            &script(
                "if strategy.position_size > 0\n    strategy.exit(\"X\", \"L\", stop=strategy.position_avg_price - 0.5)\n",
            ),
            &script("strategy.exit(\"X\", \"L\", stop=strategy.position_avg_price - 0.5)\n"),
        );
    }
}

#[test]
fn legacy_profit_and_trail_points_use_the_specified_target() {
    let script = |levels: &str| {
        format!(
            "//@version=4\nstrategy(\"legacy profit\")\nif bar_index == 0\n    strategy.entry(\"L\", strategy.long, qty=2)\nif bar_index >= 1\n    strategy.exit(\"X\", \"L\", {levels})\nif bar_index == 4\n    strategy.close_all()\nplot(strategy.position_size)\n"
        )
    };
    for candidate in [
        "profit=na, trail_points=250",
        "profit=250, trail_points=na",
        "profit=250, trail_points=400",
    ] {
        assert_equivalent(&script("profit=250"), &script(candidate));
    }
}

#[test]
fn level_expressions_are_evaluated_once_and_invalid_levels_remain_diagnostics() {
    let script = "//@version=5\nstrategy(\"evaluation\")\nvar calls = array.new_int()\nlevel() =>\n    array.push(calls, bar_index)\n    float(na)\nif bar_index == 0\n    strategy.entry(\"L\", strategy.long, qty=2)\nif bar_index >= 1\n    strategy.exit(\"X\", \"L\", stop=level(), profit=level())\nplot(array.size(calls))\n";
    let result = run_historical(&compile(script), &bars()).unwrap();
    let values = result.plots[0]
        .values
        .iter()
        .map(|value| value.as_f64())
        .collect::<Vec<_>>();
    assert_eq!(
        values,
        [0.0, 2.0, 4.0, 6.0, 8.0, 10.0].map(Some).to_vec(),
        "each level argument runs once per call"
    );
    let strategy = result.strategy.unwrap();
    assert_eq!(strategy.orders.len(), 1);
    assert!(
        strategy.diagnostics.is_empty(),
        "{:?}",
        strategy.diagnostics
    );

    for na in NA_FORMS {
        let script = format!(
            "//@version=6\nstrategy(\"invalid\")\nif bar_index == 0\n    strategy.entry(\"L\", strategy.long, qty=2)\nif bar_index == 1\n    strategy.exit(\"X\", stop={na}, profit=-1)\nplot(strategy.position_size)\n"
        );
        let result = run_historical(&compile(&script), &bars()).unwrap();
        let strategy = result.strategy.unwrap();
        assert!(
            strategy
                .diagnostics
                .iter()
                .any(|d| d.code == "E_STRATEGY_EXIT_TICKS"),
            "{script}: {:?}",
            strategy.diagnostics
        );
        assert!(
            strategy
                .diagnostics
                .iter()
                .all(|d| d.code != "E_STRATEGY_EXIT_PRICE"),
            "{script}: {:?}",
            strategy.diagnostics
        );
    }
}
