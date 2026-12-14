use pine_runtime::{
    Bar, BarUpdate, HistoricalRuntime, RealtimeRuntime, StrategyResult, run_historical,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn bars() -> Vec<Bar> {
    [(101.0, 99.0); 4]
        .into_iter()
        .chain([(106.0, 94.0), (106.0, 99.0)])
        .enumerate()
        .map(|(index, (high, low))| Bar {
            time: 1_700_000_000_000 + index as i64 * 60_000,
            open: 100.0,
            high,
            low,
            close: 100.0,
            volume: 100.0,
        })
        .collect()
}

fn run(version: u8, calls: &str) -> StrategyResult {
    run_with_entry(version, "qty=2", calls)
}

fn run_with_entry(version: u8, entry_args: &str, calls: &str) -> StrategyResult {
    let bar_number = if version < 4 {
        "cum(1)"
    } else {
        "bar_index + 1"
    };
    let source = format!(
        "//@version={version}\nstrategy(\"Exit prices\")\nn = {bar_number}\nif n == 1\n    strategy.entry(\"E\", strategy.long, {entry_args})\n{calls}\nplot(strategy.position_size)\n"
    );
    let analysis = analyze_source(&SourceFile::new("strategy-exit-na.pine", &source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{source}\n{:?}",
        analysis.diagnostics
    );
    let program = analysis.hir.unwrap();
    let bars = bars();
    let expected = run_historical(&program, &bars).unwrap().strategy.unwrap();
    let mut incremental = HistoricalRuntime::new(&program);
    let mut realtime = RealtimeRuntime::new(&program);
    for bar in bars {
        incremental.append_bar(bar).unwrap();
        realtime.update(BarUpdate::historical(bar)).unwrap();
    }
    assert_eq!(incremental.result().strategy.unwrap(), expected, "{source}");
    assert_eq!(realtime.result().strategy.unwrap(), expected, "{source}");
    expected
}

fn assert_exit(result: &StrategyResult, price: f64, qty: f64, bar_index: usize) {
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.trades.len(), 1, "{:?}", result.trades);
    let trade = &result.trades[0];
    assert_eq!(trade.exit_id, "X");
    assert_eq!(
        (trade.exit_price, trade.qty, trade.exit_bar_index),
        (price, qty, bar_index)
    );
    assert_eq!(result.position.last().unwrap().size, 2.0 - qty);
}

#[test]
fn missing_single_price_disables_an_existing_exit() {
    for version in 2..=6 {
        for args in [
            "stop=n == 3 ? 95.0 : na",
            "from_entry=\"E\", limit=n == 3 ? 105.0 : na, qty_percent=50",
        ] {
            let result = run(
                version,
                &format!("if n >= 2 and n <= 4\n    strategy.exit(\"X\", {args})"),
            );
            assert!(result.trades.is_empty());
            assert!(result.diagnostics.is_empty());
            assert_eq!(result.position.last().unwrap().size, 2.0);
        }
    }
}

#[test]
fn missing_bracket_leg_does_not_discard_the_other_trigger() {
    for version in [4, 5, 6] {
        for (args, price, bar_index) in [
            ("stop=close[10], profit=0", 100.0, 2),
            ("loss=close[10], limit=105.0", 105.0, 4),
            ("stop=95.0, profit=close[10]", 95.0, 4),
            ("loss=0, profit=close[10]", 100.0, 2),
        ] {
            let result = run(
                version,
                &format!("if n == 2\n    strategy.exit(\"X\", \"E\", {args})"),
            );
            assert_exit(&result, price, 2.0, bar_index);
        }
    }
}

#[test]
fn missing_trailing_activation_waits_for_a_valid_value() {
    for version in [5, 6] {
        let result = run(
            version,
            "if n == 2 or n == 3\n    strategy.exit(\"X\", \"E\", trail_price=n == 2 ? na : 105.0, trail_offset=1)",
        );
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.trades.len(), 1);
        let trade = &result.trades[0];
        assert_eq!(
            (&*trade.exit_id, trade.qty, trade.exit_bar_index),
            ("X", 2.0, 4)
        );
        assert!((105.0..106.0).contains(&trade.exit_price));
    }
}

#[test]
fn same_side_absolute_and_relative_levels_follow_the_source_version() {
    for version in [4, 5, 6] {
        let result = run(
            version,
            "if n == 2\n    strategy.exit(\"X\", \"E\", limit=close[10], profit=0)",
        );
        assert_exit(&result, 100.0, 2.0, 2);
        let result = run(
            version,
            "if n == 2\n    strategy.exit(\"X\", \"E\", limit=105.0, profit=0)",
        );
        if version == 6 {
            assert_exit(&result, 100.0, 2.0, 2);
        } else {
            assert_exit(&result, 105.0, 2.0, 4);
        }
    }
}

#[test]
fn all_missing_combined_levels_disable_a_deferred_exit() {
    let original = "if n == 1\n    strategy.exit(\"X\", \"E\", limit=105.0, profit=900)";
    let repeated =
        format!("{original}\nif n == 2\n    strategy.exit(\"X\", \"E\", limit=na, profit=na)");
    for version in [5, 6] {
        let entry = "qty=2, limit=96.0";
        let expected = run_with_entry(version, entry, original);
        assert_eq!(expected.trades.len(), 1);
        assert_eq!(expected.trades[0].entry_bar_index, 4);
        assert_exit(&expected, 105.0, 2.0, 4);
        let updated = run_with_entry(version, entry, &repeated);
        assert!(updated.trades.is_empty());
        assert!(updated.diagnostics.is_empty());
        assert_eq!(updated.position.last().unwrap().size, 2.0);
    }
}

#[test]
fn inactive_exit_reserves_quantity_until_cancelled_or_repriced() {
    for version in [5, 6] {
        for bound in ["", ", \"E\""] {
            let old = format!("if n == 2\n    strategy.exit(\"Old\"{bound}, limit=105)");
            let missing = format!("if n == 3\n    strategy.exit(\"Old\"{bound}, limit=close[10])");
            let other = format!("if n == 4\n    strategy.exit(\"X\"{bound}, limit=104, qty=2)");
            // Native controls G, H and I: even an initially inactive exit
            // consumes the reservation. Explicit cancellation releases it.
            for initial in ["", &old] {
                let script = format!("{initial}\n{missing}\n{other}");
                let held = run(version, &script);
                assert!(held.diagnostics.is_empty(), "{script}");
                assert!(held.trades.is_empty(), "{script}");
                let cancelled = format!(
                    "{initial}\n{missing}\nif n == 4\n    strategy.cancel(\"Old\")\n{other}"
                );
                assert_exit(&run(version, &cancelled), 104.0, 2.0, 4);
            }
            let reprice = other.replace("\"X\"", "\"Old\"");
            let updated = run(version, &format!("{old}\n{missing}\n{reprice}"));
            assert_eq!(updated.trades.len(), 1);
            assert_eq!(updated.trades[0].exit_price, 104.0);
            assert!(updated.diagnostics.is_empty());
        }
    }
}

#[test]
fn missing_exit_with_zero_size_while_flat_has_no_target_to_reserve() {
    let result = run(
        6,
        "if n == 1\n    strategy.exit(\"Idle\", limit=na, qty=0)\nif n == 2\n    strategy.exit(\"X\", \"E\", limit=105)",
    );
    assert_exit(&result, 105.0, 2.0, 4);
}

#[test]
fn zero_size_inactive_exit_still_blocks_a_replacement_order() {
    for binding in ["", ", \"E\""] {
        let calls = format!(
            "if n == 2\n    strategy.exit(\"Old\"{binding}, limit=close[10], qty=0)\nif n == 3\n    strategy.exit(\"X\"{binding}, limit=105, qty=1)"
        );
        let held = run_with_entry(6, "qty=1", &calls);
        assert!(held.diagnostics.is_empty());
        assert!(held.trades.is_empty());
        assert_eq!(held.position.last().unwrap().size, 1.0);
        let priced = run_with_entry(6, "qty=1", &calls.replace("close[10]", "106"));
        assert!(priced.diagnostics.is_empty());
        assert_eq!(priced.trades.len(), 1);
        assert_eq!(priced.trades[0].exit_id, "Old");
        assert_eq!(priced.trades[0].exit_price, 106.0);
    }
}

#[test]
fn zero_fixed_exit_falls_back_to_percent_or_full() {
    for version in 4..=6 {
        for (args, qty) in [
            ("qty=0", 2.0),
            ("qty=int(1/close), qty_percent=50", 1.0),
            ("qty=1, qty_percent=0", 1.0),
        ] {
            let calls =
                format!("if n == 1\n    strategy.exit(\"X\", \"E\", stop=50, limit=105, {args})");
            assert_exit(&run(version, &calls), 105.0, qty, 4);
        }
    }
}

#[test]
fn zero_exit_percentage_requires_a_target_and_no_fixed_override() {
    for version in 4..=6 {
        for price in ["105", "close[10]"] {
            let source = format!(
                r#"//@version={version}
strategy("Invalid percentage")
if bar_index == 0
    strategy.exit("NoTarget", "E", limit=105, qty_percent=0)
if bar_index == 1
    strategy.entry("E", strategy.long, qty=2)
    strategy.exit("X", "E", limit={price}, qty=0, qty_percent=0)
plot(strategy.position_size)
"#
            );
            let analysis = analyze_source(&SourceFile::new("percent.pine", &source));
            assert!(
                analysis.diagnostics.is_empty(),
                "{:?}",
                analysis.diagnostics
            );
            let program = analysis.hir.unwrap();
            let error = run_historical(&program, &bars()).unwrap_err();
            assert!(error.message.contains("qty_percent"));
            assert!(error.message.contains("on bar 1"));
        }
    }
}

#[test]
fn inactive_exit_does_not_displace_other_ids_or_overreserve_partial_size() {
    let active = "if n == 2\n    strategy.exit(\"X\", \"E\", limit=105)";
    let other = "if n == 3\n    strategy.exit(\"Y\", \"E\", limit=na)";
    assert_exit(&run(6, &format!("{active}\n{other}")), 105.0, 2.0, 4);
    let partial = "if n == 2\n    strategy.exit(\"Y\", \"E\", limit=na, qty=1)\nif n == 3\n    strategy.exit(\"X\", \"E\", limit=105, qty=2)";
    assert_exit(&run(6, partial), 105.0, 1.0, 4);
}

#[test]
fn active_combined_and_relative_triggers_can_be_disabled_and_rearmed() {
    for levels in ["limit=105, profit=900", "profit=500", "stop=95, loss=900"] {
        let original = format!("if n == 2\n    strategy.exit(\"X\", \"E\", {levels})");
        let disable = "if n == 3\n    strategy.exit(\"X\", \"E\", limit=na, profit=na)";
        let updated = format!("{original}\n{disable}");
        let result = run(6, &updated);
        assert!(result.trades.is_empty(), "{levels}");
        assert!(result.diagnostics.is_empty());
        let rearm = "if n == 4\n    strategy.exit(\"X\", \"E\", limit=104, profit=700)";
        assert_exit(&run(6, &format!("{updated}\n{rearm}")), 104.0, 2.0, 4);
    }
}
