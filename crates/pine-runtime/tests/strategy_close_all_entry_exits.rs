//! A `strategy.exit` without `from_entry` covers the entries open when it is
//! placed. When a close or margin call flattens the position, the exit has nothing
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

fn runs(source: &str, bars: &[Bar]) -> Vec<RuntimeResult> {
    let program = compile(source);
    let mut incremental = HistoricalRuntime::new(&program);
    let mut realtime = RealtimeRuntime::new(&program);
    let mut forming = RealtimeRuntime::new(&program);
    for bar in bars {
        incremental.append_bar(*bar).unwrap();
        realtime.update(BarUpdate::historical(*bar)).unwrap();
        forming.update(BarUpdate::forming(*bar)).unwrap();
        forming.update(BarUpdate::forming(*bar)).unwrap();
        forming.update(BarUpdate::confirmed(*bar)).unwrap();
    }
    vec![
        run_historical(&program, bars).unwrap(),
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
    let bars = bars();
    let omitted_runs = runs(omitted, &bars);
    for (expected, actual) in runs(bound, &bars).iter().zip(&omitted_runs) {
        assert_eq!(comparable(actual), comparable(expected), "{omitted}");
        let diagnostics = &actual.strategy.as_ref().unwrap().diagnostics;
        assert!(diagnostics.is_empty(), "{omitted}: {diagnostics:?}");
    }
    omitted_runs
}

fn margin_bars(mark: f64, last: f64) -> Vec<Bar> {
    [4.0, 4.0, 4.0, mark, mark, mark, last, last]
        .into_iter()
        .enumerate()
        .map(|(i, price)| Bar {
            time: 1_700_000_000_000 + i as i64 * 60_000,
            open: price,
            high: price,
            low: price,
            close: price,
            volume: 100.0,
        })
        .collect()
}

#[test]
fn fifo_keeps_exits_dormant_until_their_entry_fills() {
    for (side, reverse, limit, stop) in [("long", "short", 130, 120), ("short", "long", 70, 80)] {
        for exit_id in ["X", "Other"] {
            let source = format!(
                r#"//@version=6
strategy("Pending reversal")
if bar_index == 0
    strategy.entry("E", strategy.{side}, qty=1)
if bar_index == 1
    strategy.entry("R", strategy.{reverse}, qty=1, limit={limit})
    strategy.exit("X", "E", limit={limit})
    strategy.exit("{exit_id}", "R", stop={stop})
if bar_index == 4
    strategy.cancel("R")
    strategy.close_all()
plot(strategy.position_size)
"#
            );
            for run in runs(&source, &bars()[..6]) {
                let s = run.strategy.unwrap();
                assert!(s.diagnostics.is_empty(), "{source}");
                assert_eq!(s.trades.len(), 1, "{source}");
                assert_eq!(s.trades[0].exit_time, bars()[5].time, "{source}");
            }
        }
    }
}

#[test]
fn fifo_activates_the_parked_stop_after_reversal() {
    let source = r#"//@version=6
strategy("Pending stop")
if bar_index == 0
    strategy.entry("E", strategy.long, qty=1)
if bar_index == 1
    strategy.entry("R", strategy.short, qty=1, limit=130)
    strategy.exit("X", "R", stop=140)
plot(strategy.position_size)
"#;
    let bars = margin_bars(130.0, 145.0);
    for run in runs(source, &bars) {
        let s = run.strategy.unwrap();
        assert!(s.diagnostics.is_empty());
        let ids: Vec<_> = s.orders.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["E", "R", "X"]);
        assert_eq!(s.trades[0].exit_time, bars[3].time);
        assert_eq!(s.trades[1].exit_time, bars[6].time);
    }
}

#[test]
fn limits_placed_flat_keep_their_quantity_when_another_entry_fills_first() {
    for (qty, expected) in [(1, 1.0), (2, 0.0), (3, -1.0)] {
        let source = format!(
            r#"//@version=6
strategy("Two resting limits")
if bar_index == 0
    strategy.entry("S", strategy.short, qty={qty}, limit=130)
    strategy.entry("L", strategy.long, qty=2, limit=4)
plot(strategy.position_size)
"#
        );
        for run in runs(&source, &margin_bars(130.0, 145.0)) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            assert_eq!(s.orders.len(), 2);
            assert_eq!(s.orders[1].qty, f64::from(qty));
            assert_eq!(s.position.last().unwrap().size, expected);
        }
    }
}

#[test]
fn attached_stop_already_crossed_at_entry_uses_the_entry_mark() {
    let source = r#"//@version=6
strategy("Stop behind entry")
if bar_index == 0
    strategy.entry("S", strategy.short, qty=1, limit=105)
    strategy.exit("X", "S", stop=104)
plot(strategy.position_size)
"#;
    let mut bars = bars();
    bars[1].high = 110.0;
    // The forming feed only observes the close. Supply the entry tick there.
    bars[1].close = 105.0;
    for run in runs(source, &bars[..2]) {
        let s = run.strategy.unwrap();
        assert!(s.diagnostics.is_empty());
        assert_eq!(s.trades.len(), 1);
        assert_eq!(s.trades[0].entry_price, 105.0);
        assert_eq!(s.trades[0].exit_price, 105.0);
    }
}

#[test]
fn full_bracket_blocks_a_later_trailing_exit_even_when_resubmitted() {
    for version in [5, 6] {
        let source = format!(
            r#"//@version={version}
strategy("First exit owns the position")
if bar_index == 0
    strategy.entry("E", strategy.long, qty=3)
strategy.exit("First", "E", stop=50, limit=200)
strategy.exit("Second", "E", trail_price=80, trail_offset=1)
if bar_index == 4
    strategy.close_all()
plot(strategy.position_size)
"#
        );
        let bars = bars();
        for run in runs(&source, &bars[..6]) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            assert_eq!(s.trades.len(), 1);
            assert_eq!(s.trades[0].exit_time, bars[5].time);
            assert_eq!(s.trades[0].qty, 3.0);
        }
    }
}

#[test]
fn blocked_exit_uses_released_quantity_without_resubmission() {
    for (release, filled) in [
        (r#"strategy.cancel("First")"#, 3.0),
        (r#"strategy.exit("First", "E", limit=200, qty=1)"#, 2.0),
    ] {
        let source = format!(
            r#"//@version=6
strategy("Waiting exit")
if bar_index == 0
    strategy.entry("E", strategy.long, qty=3)
    strategy.exit("First", "E", limit=200)
    strategy.exit("Second", "E", limit=50)
if bar_index == 2
    {release}
plot(strategy.position_size)
"#
        );
        let bars = bars();
        for run in runs(&source, &bars[..5]) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            assert_eq!(s.trades.len(), 1);
            assert_eq!(s.trades[0].exit_time, bars[3].time);
            assert_eq!(s.trades[0].qty, filled);
            assert_eq!(s.position.last().unwrap().size, 3.0 - filled);
        }
    }
}

#[test]
fn close_all_can_free_a_pyramiding_slot_for_the_next_market_entry() {
    for (side, sign) in [("long", 1.0), ("short", -1.0)] {
        let source = format!(
            r#"//@version=6
strategy("Replace after full close", pyramiding=1)
if bar_index == 0
    strategy.entry("E", strategy.{side}, qty=3)
if bar_index == 2
    strategy.close_all()
    strategy.entry("E", strategy.{side}, qty=2)
if bar_index == 4
    strategy.close_all()
plot(strategy.position_size)
"#
        );
        for run in runs(&source, &bars()[..6]) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            assert_eq!(s.trades.len(), 2);
            assert_eq!(s.trades[0].qty, sign * 3.0);
            assert_eq!(s.trades[1].qty, sign * 2.0);
            assert_eq!(s.trades[0].exit_time, s.trades[1].entry_time);
            assert_eq!(s.trades[0].exit_price, s.trades[1].entry_price);
        }
    }
}

#[test]
fn fifo_distributes_exit_quantity_per_lot_before_closing_the_oldest() {
    for request in ["qty=1", "qty_percent=50"] {
        let source = format!(
            r#"//@version=6
strategy("Lot sizes", pyramiding=3)
if bar_index < 3
    strategy.entry("E", strategy.long, qty=2)
if bar_index == 3
    strategy.exit("X", limit=50, {request})
plot(strategy.position_size)
"#
        );
        for run in runs(&source, &bars()[..6]) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            let fills: Vec<_> = s
                .trades
                .iter()
                .map(|t| (t.entry_bar_index, t.qty))
                .collect();
            assert_eq!(fills, [(1, 1.0), (1, 1.0), (2, 1.0)]);
            assert_eq!(s.position.last().unwrap().size, 3.0);
        }
    }
}

#[test]
fn all_entry_limit_covers_pending_entries_and_leaves_no_decimal_residue() {
    let source = r#"//@version=6
strategy("Pending lots", pyramiding=3)
if bar_index < 3
    strategy.entry("E", strategy.long, qty=bar_index == 2 ? 0.02 : 0.01)
if bar_index == 0
    strategy.exit("X", qty=0.04, limit=110)
plot(strategy.position_size)
"#;
    let mut input = bars();
    input[4].high = 111.0;
    input[4].close = 110.0;
    for run in runs(source, &input[..6]) {
        let s = run.strategy.unwrap();
        assert!(s.diagnostics.is_empty());
        let fills: Vec<_> = s.trades.iter().map(|t| t.qty).collect();
        assert_eq!(fills, [0.01, 0.01, 0.02]);
        assert_eq!(s.position.last().unwrap().size, 0.0);
    }
}

#[test]
fn all_entry_exit_can_fill_once_for_each_originating_lot() {
    let source = r#"//@version=6
strategy("Reuse exit on new lots", pyramiding=3)
if bar_index == 0 or bar_index == 1 or bar_index == 5
    strategy.entry("E", strategy.long, qty=3)
if bar_index >= 2
    strategy.exit("Once", limit=50, qty=1)
plot(strategy.position_size)
"#;
    let bars = bars();
    for run in runs(source, &bars[..9]) {
        let s = run.strategy.unwrap();
        assert!(s.diagnostics.is_empty());
        // Two slices close the oldest lot in part. Both originating lots
        // have used the exit, even though the newer lot is untouched.
        let fills: Vec<_> = s
            .trades
            .iter()
            .map(|t| (t.entry_bar_index, t.exit_bar_index, t.qty))
            .collect();
        assert_eq!(fills, [(1, 3, 1.0), (1, 3, 1.0), (1, 6, 1.0)]);
        assert_eq!(s.position.last().unwrap().size, 6.0);
    }
}

#[test]
fn simultaneous_exits_preserve_fifo_with_a_separate_submission_order() {
    let mut input = bars();
    input[5].high = 110.0;
    input[5].close = 110.0;
    for (submit, expected) in [
        (2, vec![1.0, 1.0, 1.0, 4.0]),
        (3, vec![1.0, 2.0, 1.0, 2.0, 1.0]),
    ] {
        let source = format!(
            r#"//@version=6
strategy("Submission and allocation", pyramiding=3)
if bar_index == 0
    strategy.entry("C", strategy.long, qty=1)
if bar_index == 1
    strategy.entry("B", strategy.long, qty=2)
if bar_index == 2
    strategy.entry("A", strategy.long, qty=4)
if bar_index >= {submit}
    strategy.exit("X", limit=110, qty=10)
plot(strategy.position_size)
"#
        );
        for run in runs(&source, &input[..6]) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            assert_eq!(s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(), expected);
            assert!(
                s.trades
                    .windows(2)
                    .all(|w| w[0].entry_bar_index <= w[1].entry_bar_index)
            );
            assert_eq!(s.position.last().unwrap().size, 0.0);
        }
    }
}

#[test]
fn zero_opening_size_only_closes_an_opposite_position() {
    for version in 4..=6 {
        let source = format!(
            r#"//@version={version}
strategy("Zero reversal")
if bar_index == 0
    strategy.entry("Flat", strategy.short, qty=0)
if bar_index == 1
    strategy.entry("L", strategy.long, qty=2)
if bar_index == 2
    strategy.entry("Close", strategy.short, qty=0)
plot(strategy.position_size)
"#
        );
        for run in runs(&source, &bars()[..5]) {
            let s = run.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            assert_eq!(s.orders.len(), 2);
            assert_eq!(s.orders[1].id, "Close");
            assert_eq!(s.orders[1].qty, 2.0);
            assert_eq!(s.position.last().unwrap().size, 0.0);
        }
    }
}

#[test]
fn recalculated_exit_cannot_repeatedly_consume_the_same_crossing() {
    let source = r#"//@version=6
strategy("Partial stop", calc_on_order_fills=true)
if bar_index == 0
    strategy.entry("E", strategy.long, qty=4)
strategy.exit("Limit", "E", limit=200, qty_percent=50)
strategy.exit("Stop", "E", stop=95)
plot(strategy.position_size)
"#;
    let mut input = bars();
    input[1].low = 90.0;
    input[1].close = 92.0;
    let result = run_historical(&compile(source), &input[..2]).unwrap();
    let s = result.strategy.unwrap();
    assert!(s.diagnostics.is_empty());
    // Native v6 leaves the other half reserved for Limit. Recalculation
    // cannot re-arm the executed Stop on this trade, even on the next leg.
    assert_eq!(s.trades.len(), 1);
    assert_eq!(s.trades[0].qty, 2.0);
    assert_eq!(s.trades[0].exit_price, 95.0);
    assert_eq!(s.position.last().unwrap().size, 2.0);
}

#[test]
fn margin_call_invalidates_exits_attached_to_cancelled_entries() {
    let source = r#"//@version=6
strategy("Margin invalidates entry", initial_capital=165, margin_long=25, pyramiding=2)
if bar_index == 0
    strategy.entry("E", strategy.long, qty=100)
if bar_index == 2
    strategy.entry("N", strategy.long, qty=1, stop=7)
    strategy.exit("Stale", "N", limit=6)
if bar_index == 4
    strategy.entry("N", strategy.short, qty=2)
plot(strategy.position_size)
"#;
    for run in runs(source, &margin_bars(2.8, 2.8)) {
        let s = run.strategy.unwrap();
        assert!(s.diagnostics.is_empty());
        let ids: Vec<_> = s.orders.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["E", "Margin Call", "N"]);
        assert_eq!(s.position.last().unwrap().size, -2.0);
    }
}

// Gap to the liquidation price so no intrabar path choice can change the
// forced quantity. Submit X only once, before the margin call.
fn check_margin_exit(long: bool, full: bool) {
    let (side, opposite, capital, margin, limit, mark, liquidated, final_size) = match (long, full)
    {
        (true, true) => ("long", "short", 165, 25, 6, 2.8, 100.0, -2.0),
        (false, true) => ("short", "long", 340, 50, 2, 6.0, 100.0, 2.0),
        (true, false) => ("long", "short", 165, 25, 6, 3.0, 52.0, 0.0),
        (false, false) => ("short", "long", 340, 50, 2, 5.0, 16.0, 0.0),
    };
    let last = if full { mark } else { limit as f64 };
    let bars = margin_bars(mark, last);
    let next = if full {
        format!("if bar_index == 4\n    strategy.entry(\"N\", strategy.{opposite}, qty=2)")
    } else {
        String::new()
    };
    for version in [5, 6] {
        for binding in ["", ", \"E\""] {
            let source = format!(
                r#"//@version={version}
strategy("Margin exits", initial_capital={capital}, margin_{side}={margin})
if bar_index == 0
    strategy.entry("E", strategy.{side}, qty=100)
if bar_index == 2
    strategy.exit("X"{binding}, limit={limit})
{next}
plot(strategy.position_size)
"#
            );
            for run in runs(&source, &bars) {
                let s = run.strategy.unwrap();
                assert!(s.diagnostics.is_empty(), "{source}: {:?}", s.diagnostics);
                let orders: Vec<_> = s.orders.iter().map(|o| (o.id.as_str(), o.qty)).collect();
                let last_order = if full {
                    ("N", 2.0)
                } else {
                    ("X", 100.0 - liquidated)
                };
                assert_eq!(
                    orders,
                    [("E", 100.0), ("Margin Call", liquidated), last_order],
                    "{source}"
                );
                assert_eq!(s.trades.len(), if full { 1 } else { 2 }, "{source}");
                assert_eq!(s.position.last().unwrap().size, final_size, "{source}");
            }
        }
    }
}

#[test]
fn full_margin_call_does_not_attach_old_exits_to_a_new_position() {
    check_margin_exit(true, true);
    check_margin_exit(false, true);
}

#[test]
fn partial_margin_call_keeps_exits_for_the_surviving_quantity() {
    check_margin_exit(true, false);
    check_margin_exit(false, false);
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

#[test]
fn named_partial_exits_follow_each_new_lot_once_in_both_directions() {
    for (side, limit, sign) in [("long", 1, 1.), ("short", 1000, -1.)] {
        let script = format!(
            r#"//@version=5
strategy("Original lots",pyramiding=2)
if bar_index==0 or bar_index==2 or bar_index==4
    strategy.entry("A",strategy.{side},qty=bar_index==0?10:bar_index==2?8:12)
if bar_index>=1 and bar_index<6
    strategy.exit("P","A",qty_percent=10,limit={limit})
    strategy.exit("Q",qty_percent=50,limit={limit})
if bar_index==6
    strategy.close_all()
plot(strategy.opentrades)
"#
        );
        for result in runs(&script, &bars()[..8]) {
            let s = result.strategy.unwrap();
            assert!(s.diagnostics.is_empty());
            // The second entry's P and Q use 8 units as the percentage
            // basis. FIFO routes 4 units to the oldest trade. Both entries
            // still have unexited quantities, so the third order is blocked.
            assert_eq!(
                s.trades
                    .iter()
                    .map(|t| (t.entry_bar_index, t.exit_bar_index))
                    .collect::<Vec<_>>(),
                [(1, 2), (1, 2), (1, 3), (1, 3), (3, 3), (3, 7)]
            );
            for (t, q) in s.trades.iter().zip([1., 5., 0.8, 3.2, 0.8, 7.2]) {
                assert!((t.qty - sign * q).abs() < 1e-10, "{t:?}");
            }
            assert_eq!(result.plots[0].values[3], pine_runtime::PineValue::Int(1));
            assert_eq!(s.position.last().unwrap().size, 0.);
        }
    }
}

#[test]
fn a_named_exit_can_wait_for_a_later_matching_entry_until_cancelled() {
    for (entry, cancel, expected) in [("A", false, 2), ("A", true, 1), ("B", false, 1)] {
        let script = format!(
            r#"//@version=5
strategy("Wait for entry",pyramiding=2)
if bar_index==0
    strategy.entry("A",strategy.long,qty=10)
if bar_index==1
    strategy.exit("P","A",qty_percent=10,limit=1)
if bar_index==3 and {cancel}
    strategy.cancel("P")
if bar_index==4
    strategy.entry("{entry}",strategy.long,qty=8)
"#
        );
        for result in runs(&script, &bars()[..7]) {
            let s = result.strategy.unwrap();
            assert_eq!(s.trades.len(), expected);
            assert_eq!(s.trades[0].qty, 1.);
            if expected == 2 {
                assert_eq!(s.trades[1].exit_bar_index, 5);
                assert_eq!(s.trades[1].qty, 0.8);
            }
        }
    }
}

#[test]
fn a_direct_close_and_an_order_free_a_slot_that_two_partial_exits_keep() {
    for (close, position) in [
        (r#"strategy.close("A",qty=11)"#, 14.),
        (r#"strategy.order("M",strategy.short,qty=11)"#, 14.),
        (r#"strategy.exit("Q","A",qty=5,limit=1)"#, 8.),
        (r#"strategy.exit("Q","A",qty_percent=60,limit=1)"#, 7.2),
    ] {
        let script = format!(
            r#"//@version=5
strategy("Slots",pyramiding=2)
if bar_index==0 or bar_index==2
    strategy.entry("A",strategy.long,qty=bar_index==0?10:8)
if bar_index==3
    {close}
if bar_index==5
    strategy.entry("C",strategy.long,qty=7)
"#
        );
        for result in runs(&script, &bars()[..7]) {
            let s = result.strategy.unwrap();
            assert!(
                (s.position.last().unwrap().size - position).abs() < 1e-10,
                "{close}"
            );
        }
    }
}

#[test]
fn percentage_exits_reserved_before_or_after_an_add_use_both_original_sizes() {
    for before in [false, true] {
        let script = format!(
            r#"//@version=5
strategy("Same observation",pyramiding=2)
if bar_index==0
    strategy.entry("A",strategy.long,qty=10)
if bar_index==2
    if {before}
        strategy.exit("P","A",qty_percent=10,limit=1)
    strategy.entry("A",strategy.long,qty=8)
    if not {before}
        strategy.exit("P","A",qty_percent=10,limit=1)
if bar_index==4
    strategy.exit("Q",qty_percent=50,limit=1)
"#
        );
        for result in runs(&script, &bars()[..6]) {
            let s = result.strategy.unwrap();
            assert_eq!(s.trades.len(), 5);
            for (t, q) in s.trades.iter().zip([1., 0.8, 5., 3.2, 0.8]) {
                assert!((t.qty - q).abs() < 1e-10, "{t:?}");
            }
        }
    }
}
