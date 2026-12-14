use pine_runtime::{Bar, ChartContext, HistoricalRuntime, RequestEnvironment, RuntimeResult};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn run(source: &str, candles: &[[f64; 4]]) -> RuntimeResult {
    let analysis = analyze_source(&SourceFile::new("market-batch.pine", source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let program = analysis.hir.unwrap();
    let chart = ChartContext::default()
        .with_price_grid(1, 100)
        .unwrap()
        .with_quantity_precision(4)
        .unwrap();
    let mut runtime = HistoricalRuntime::with_request_environment(
        &program,
        RequestEnvironment::default().for_chart(chart),
    );
    for (i, &[open, high, low, close]) in candles.iter().enumerate() {
        runtime
            .append_bar(Bar {
                time: 1_700_000_000_000 + i as i64 * 60_000,
                open,
                high,
                low,
                close,
                volume: 100.,
            })
            .unwrap();
    }
    runtime.result()
}

#[test]
fn a_queued_reversal_allows_a_return_to_the_original_side() {
    for recalc in [false, true] {
        let script = format!(
            r#"//@version=5
strategy("Pair", pyramiding=1, calc_on_order_fills={recalc})
if bar_index==0 or bar_index==2
    strategy.entry("L",strategy.long,qty=2)
    strategy.entry("S",strategy.short,qty=2)
if bar_index==4
    strategy.close_all()
"#
        );
        let s = run(&script, &[[100.; 4]; 6]).strategy.unwrap();
        assert_eq!(s.trades.len(), 4);
        assert_eq!(
            s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
            [2., -2., 2., -2.]
        );
        assert_eq!(s.trades[2].entry_bar_index, 3);
        assert_eq!(s.trades[2].exit_bar_index, 3);
    }
}

#[test]
fn cancelled_reversal_does_not_bypass_fill_time_pyramiding() {
    let s = run(
        r#"//@version=5
strategy("Cancel",pyramiding=1)
if bar_index==0
    strategy.entry("L",strategy.long,qty=2)
if bar_index==1
    strategy.entry("S",strategy.short,qty=2)
    strategy.entry("again",strategy.long,qty=3)
    strategy.cancel("S")
"#,
        &[[100.; 4]; 4],
    )
    .strategy
    .unwrap();
    assert_eq!(s.orders.len(), 1);
    assert_eq!(s.position.last().unwrap().size, 2.);
}

#[test]
fn named_full_close_releases_a_slot_but_partial_close_does_not() {
    let s = run(
        r#"//@version=5
strategy("Replace",pyramiding=1)
if bar_index==0
    strategy.entry("A",strategy.long,qty=2)
if bar_index==1
    strategy.close("A")
    strategy.entry("B",strategy.long,qty=3)
if bar_index==2
    strategy.close("B",qty_percent=50)
    strategy.entry("C",strategy.long,qty=4)
if bar_index==3
    strategy.close_all()
"#,
        &[[100.; 4]; 5],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades.len(), 3);
    assert_eq!(s.trades[0].id, "A");
    for t in &s.trades[1..] {
        assert_eq!(t.id, "B");
        assert_eq!(t.qty, 1.5);
    }
}

#[test]
fn simultaneous_market_matches_are_buy_first_but_keep_the_net_position() {
    for (command, net) in [("entry", 3.), ("order", 1.)] {
        let script = format!(
            r#"//@version=5
strategy("Sides",slippage=5)
if bar_index==0
    strategy.{command}("S",strategy.short,qty=2)
    strategy.{command}("L",strategy.long,qty=3)
plot(strategy.closedtrades.entry_id(0)=="L" and strategy.closedtrades.exit_id(0)=="S"?1:0)
"#
        );
        let result = run(&script, &[[100.; 4]; 3]);
        let s = result.strategy.unwrap();
        assert_eq!(s.trades.len(), 1);
        let t = &s.trades[0];
        assert_eq!(t.id, "L");
        assert_eq!(t.qty, 2.);
        assert_eq!(t.entry_price, 100.05);
        assert_eq!(t.exit_price, 99.95);
        assert!((t.profit + 0.2).abs() < 1e-8);
        assert_eq!(result.plots[0].values[1].as_f64(), Some(1.));
        assert_eq!(s.position.last().unwrap().size, net);
    }
}

#[test]
fn a_short_from_an_earlier_observation_keeps_its_direction() {
    let s = run(
        r#"//@version=5
strategy("Separate")
if bar_index==0
    strategy.entry("S",strategy.short,qty=2)
if bar_index==1
    strategy.entry("L",strategy.long,qty=3)
"#,
        &[[100.; 4]; 3],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades[0].qty, -2.);
    assert_eq!(s.trades[0].id, "S");
}

#[test]
fn stop_limit_activation_and_equity_sizing_share_the_tick_grid() {
    for (side, stop, limit, price) in [
        ("long", 100.001, 110., 100.01),
        ("short", 99.999, 90., 99.99),
    ] {
        let script = format!(
            r#"//@version=5
strategy("Ticks",initial_capital=10000,default_qty_type=strategy.percent_of_equity,default_qty_value=25)
if bar_index==0
    strategy.entry("E",strategy.{side},stop={stop},limit={limit})
"#
        );
        let s = run(&script, &[[100.; 4], [100., 102., 98., 100.]])
            .strategy
            .unwrap();
        assert!((s.orders[0].price - price).abs() < 1e-8);
        assert_eq!(
            s.orders[0].qty.abs(),
            (2500.0_f64 / price * 10000.).floor() / 10000.
        );
    }
}

#[test]
fn only_a_crossed_stop_survives_the_round_trip_at_the_open() {
    for (open, closed, size) in [(100., 2, -1.), (106., 3, 0.)] {
        let mut candles = [[100.; 4]; 4];
        candles[3] = [open, 110., 98., 100.];
        let s = run(
            r#"//@version=5
strategy("Round trip")
if bar_index==0
    strategy.entry("S",strategy.short)
if bar_index==2
    strategy.entry("L",strategy.long)
    strategy.entry("S",strategy.short)
    strategy.exit("X","S",stop=105)
"#,
            &candles,
        )
        .strategy
        .unwrap();
        assert_eq!(s.trades.len(), closed);
        assert!(s.trades.iter().all(|t| t.exit_price == open));
        assert_eq!(s.position.last().unwrap().size, size);
    }
}

#[test]
fn open_fill_recalculation_can_reverse_at_the_same_mark() {
    let s = run(
        r#"//@version=6
strategy("Reverse", calc_on_order_fills=true)
if bar_index==0
    strategy.entry("L",strategy.long)
if bar_index==1 and strategy.position_size>0
    strategy.entry("S",strategy.short)
"#,
        &[[100.; 4], [100., 107., 98., 104.]],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades.len(), 1);
    assert_eq!(s.trades[0].exit_price, 100.);
    assert_eq!(s.position.last().unwrap().size, -1.);
}

#[test]
fn standalone_stops_activate_at_the_first_reachable_tick() {
    for function in ["entry", "order"] {
        for (side, threshold, price) in [("long", 100.001, 100.01), ("short", 99.999, 99.99)] {
            let script = format!(
                r#"//@version=5
strategy("Grid")
if bar_index==0
    strategy.{function}("E",strategy.{side},stop={threshold})
"#
            );
            let s = run(&script, &[[100.; 4], [100., 102., 98., 100.]])
                .strategy
                .unwrap();
            assert_eq!(s.orders.len(), 1);
            assert!((s.orders[0].price - price).abs() < 1e-9);
        }
    }
}

#[test]
fn partial_exit_ids_and_percentages_belong_to_each_entry_instance() {
    let s = run(
        r#"//@version=6
strategy("Partial")
if bar_index==0 or bar_index==6
    strategy.entry("L",strategy.long,qty=100)
if strategy.position_size>0
    strategy.exit("P","L",qty_percent=20,limit=1)
    if bar_index%6>=3
        strategy.exit("Q","L",qty_percent=10,limit=1)
if bar_index%6==5
    strategy.close_all()
"#,
        &[[100.; 4]; 13],
    )
    .strategy
    .unwrap();
    assert_eq!(
        s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
        [20., 10., 70., 20., 10., 70.]
    );
}

#[test]
fn a_different_exit_can_consume_a_later_path_leg() {
    let s = run(
        r#"//@version=6
strategy("Second leg",calc_on_order_fills=true)
if bar_index==0
    strategy.entry("L",strategy.long,qty=4)
if strategy.position_size==4
    strategy.exit("First","L",qty=2,stop=95)
if strategy.position_size==2
    strategy.exit("Second","L",qty=1,stop=95)
"#,
        &[[100.; 4], [100., 102., 90., 92.]],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades.len(), 2);
    assert_eq!(s.trades[0].exit_price, 95.);
    assert_eq!(s.trades[1].exit_price, 90.);
}

#[test]
fn percentage_exits_truncate_after_scaling_the_original_lots() {
    for (side, sign, limit) in [("long", 1., 1), ("short", -1., 200)] {
        for (qty, part, rest) in [
            (12.7959, 1.2795, 8.9574),
            (12.796, 1.2796, 8.9572),
            (12.7961, 1.2796, 8.9573),
            (12.7969, 1.2796, 8.9581),
            (12.797, 1.2797, 8.9579),
        ] {
            let source = format!(
                r#"//@version=5
strategy("Percentage boundary")
if bar_index==0
    strategy.entry("A",strategy.{side},qty={qty})
if bar_index==1
    strategy.exit("P1","A",limit={limit},qty_percent=10)
    strategy.exit("P2","A",limit={limit},qty_percent=10)
    strategy.exit("P3","A",limit={limit},qty_percent=10)
if bar_index==2
    strategy.close_all()
"#
            );
            let s = run(&source, &[[100.; 4]; 4]).strategy.unwrap();
            assert_eq!(
                s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
                [part, part, part, rest].map(|q| q * sign),
                "{side} {qty}"
            );
            assert_eq!(s.position.last().unwrap().size, 0.);
        }
    }
}

#[test]
fn full_split_leaves_no_trade_for_a_later_close() {
    for (side, sign, limit) in [("long", 1., 1), ("short", -1., 200)] {
        let source = format!(
            r#"//@version=5
strategy("Split")
if bar_index==0
    strategy.entry("A",strategy.{side},qty=1)
if bar_index==1
    strategy.exit("A1","A",limit={limit},qty_percent=50)
    strategy.exit("A2","A",limit={limit},qty_percent=30)
    strategy.exit("A3","A",limit={limit},qty_percent=20)
if bar_index==3
    strategy.close_all()
"#
        );
        let s = run(&source, &[[100.; 4]; 5]).strategy.unwrap();
        assert_eq!(s.position.last().unwrap().bar_index, 2);
        assert_eq!(s.position.last().unwrap().size, 0.);
        assert_eq!(s.orders.len(), 4);
        assert_eq!(
            s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
            [0.5 * sign, 0.3 * sign, 0.2 * sign]
        );
    }
}

#[test]
fn omitted_from_entry_keeps_the_original_percentage_basis() {
    let s = run(
        r#"//@version=5
strategy("Original lot")
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
if bar_index==1
    strategy.exit("X","A",limit=1,qty_percent=10)
if bar_index==3
    strategy.exit("Y",limit=1,qty_percent=50)
if bar_index==4
    strategy.close_all()
"#,
        &[[100.; 4]; 6],
    )
    .strategy
    .unwrap();
    assert_eq!(
        s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
        [0.1, 0.5, 0.4]
    );
}

#[test]
fn aggregate_close_consumes_the_last_lot_on_the_configured_grid() {
    for rule in ["FIFO", "ANY"] {
        let script = format!(
            r#"//@version=5
strategy("Two lots", pyramiding=2, close_entries_rule="{rule}")
if bar_index==0
    strategy.entry("A",strategy.long,qty=0.1235)
if bar_index==1
    strategy.entry("A",strategy.long,qty=0.1389)
if bar_index>=2
    strategy.close("A")
"#
        );
        let s = run(&script, &[[100.; 4]; 5]).strategy.unwrap();
        assert_eq!(
            s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
            [0.1235, 0.1389]
        );
        assert_eq!(s.position.last().unwrap().size, 0.);
        assert_eq!(s.position.last().unwrap().bar_index, 3);
    }
}

#[test]
fn split_exit_preserves_one_remaining_contract_step() {
    let s = run(
        r#"//@version=5
strategy("Remaining step")
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
if bar_index==1
    strategy.exit("X","A",limit=1,qty_percent=50)
    strategy.exit("Y","A",limit=1,qty_percent=49.99)
if bar_index==3
    strategy.close_all()
"#,
        &[[100.; 4]; 5],
    )
    .strategy
    .unwrap();
    assert_eq!(
        s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
        [0.5, 0.4999, 0.0001]
    );
}

#[test]
fn named_grid_exits_keep_their_owners_after_fifo_consumes_older_entries() {
    // The low is visited before the close. All four limits fill on the
    // way down. Three targets fill on the way up, leaving A's target
    // active even though the public ledger only shows D.
    let s = run(
        r#"//@version=3
strategy("Four grid orders")
if bar_index==0
    strategy.order("A",strategy.long,qty=1,limit=95.009)
    strategy.order("B",strategy.long,qty=1,limit=90.009)
    strategy.order("C",strategy.long,qty=1,limit=85.009)
    strategy.order("D",strategy.long,qty=1,limit=80.009)
    strategy.exit("XA","A",qty=1,limit=105)
    strategy.exit("XB","B",qty=1,limit=95)
    strategy.exit("XC","C",qty=1,limit=90)
    strategy.exit("XD","D",qty=1,limit=85.001)
if bar_index==1
    strategy.exit("XA","A",qty=1,limit=105)
    strategy.exit("XD","D",qty=1,limit=85.001)
"#,
        &[[100.; 4], [100., 100., 78., 98.], [98., 106., 97., 105.]],
    )
    .strategy
    .unwrap();
    assert!(s.diagnostics.is_empty());
    assert_eq!(
        s.orders.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
        ["A", "B", "C", "D", "XD", "XC", "XB", "XA"]
    );
    assert_eq!(
        s.trades
            .iter()
            .map(|t| (t.id.as_str(), t.entry_price, t.exit_price, t.exit_bar_index))
            .collect::<Vec<_>>(),
        [
            ("A", 95., 85.01, 1),
            ("B", 90., 90., 1),
            ("C", 85., 95., 1),
            ("D", 80., 105., 2)
        ]
    );
    assert_eq!(s.position.last().unwrap().size, 0.);
}

#[test]
fn reentry_at_the_first_extreme_waits_for_the_second_to_exit() {
    for trigger in ["stop=120", "limit=80", "stop=120, limit=125"] {
        let source = format!(
            r#"//@version=5
strategy("Reentry", calc_on_order_fills=true)
if bar_index==0 or bar_index==1
    strategy.entry("A",strategy.long,qty=1)
if bar_index==1 and strategy.position_size>0
    strategy.exit("X","A",{trigger})
"#
        );
        let s = run(&source, &[[100.; 4], [100., 115., 95., 105.]])
            .strategy
            .unwrap();
        assert_eq!(
            s.trades
                .iter()
                .map(|t| (t.entry_price, t.exit_price))
                .collect::<Vec<_>>(),
            [(100., 100.), (95., 115.)],
            "{trigger}"
        );
    }
}

#[test]
fn opening_reversal_cannot_reuse_the_open_or_the_first_leg_for_a_new_stop() {
    let source = r#"//@version=5
strategy("Reversal", calc_on_order_fills=true)
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
if bar_index==1
    strategy.entry("B",strategy.short,qty=1)
    if strategy.position_size<0
        strategy.exit("X","B",stop=105)
"#;
    let s = run(source, &[[100.; 4], [100., 110., 80., 108.], [107.; 4]])
        .strategy
        .unwrap();
    assert_eq!(
        s.trades
            .iter()
            .map(|t| (t.entry_price, t.exit_price, t.exit_bar_index))
            .collect::<Vec<_>>(),
        [(100., 100., 1), (100., 110., 1), (80., 107., 2)]
    );
}

#[test]
fn a_price_entry_filled_at_the_open_can_still_exit_on_the_first_leg() {
    for (trigger, expected) in [("stop=97", 97.), ("stop=120", 100.)] {
        let source = format!(
            r#"//@version=5
strategy("Opening limit", calc_on_order_fills=true)
if bar_index==0
    strategy.entry("A",strategy.long,qty=1,limit=200)
if strategy.position_size>0
    strategy.exit("X","A",{trigger})
"#
        );
        let s = run(&source, &[[104.; 4], [100., 115., 95., 105.]])
            .strategy
            .unwrap();
        assert_eq!(s.trades.len(), 1);
        assert_eq!(
            (s.trades[0].entry_price, s.trades[0].exit_price),
            (100., expected)
        );
    }
}

#[test]
fn historical_close_fills_do_not_repeat_the_closing_script() {
    for version in [5, 6] {
        let script = format!(
            r#"//@version={version}
strategy("Closing fill", calc_on_order_fills=true, process_orders_on_close=true)
if bar_index==0
    strategy.entry("L", strategy.long, qty=1)
if strategy.position_size>0
    strategy.exit("X", "L", stop=high+1)
    strategy.close("L")
plot(strategy.position_size)
plot(strategy.closedtrades)
"#
        );
        let result = run(&script, &[[100.; 4], [99., 102., 94., 97.], [95.; 4]]);
        let s = result.strategy.unwrap();
        assert_eq!(s.orders.len(), 2);
        assert_eq!(s.orders[1].id, "Close entry(s) order L");
        assert_eq!(
            (s.trades[0].entry_price, s.trades[0].exit_price),
            (100., 97.)
        );
        assert_eq!(s.position[0].size, 1.);
        assert_eq!(s.position[1].size, 0.);
        for (plot, expected) in result.plots.iter().zip([[0., 1., 0.], [0., 0., 1.]]) {
            assert_eq!(
                plot.values
                    .iter()
                    .map(|v| v.as_f64().unwrap())
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
}

#[test]
fn pending_close_from_a_fill_pass_does_not_release_a_slot_before_resubmission() {
    for close_first in [false, true] {
        let entry = r#"strategy.entry("S",strategy.short,qty=1)"#;
        let close = r#"strategy.close("S")"#;
        let (first, second) = if close_first {
            (close, entry)
        } else {
            (entry, close)
        };
        let script = format!(
            r#"//@version=5
strategy("Pass order",calc_on_order_fills=true,process_orders_on_close=true)
if bar_index==0
    strategy.entry("L",strategy.long,qty=1)
    strategy.exit("X","L",stop=95)
if bar_index==1
    {first}
    {second}
"#
        );
        let s = run(&script, &[[100.; 4], [100., 103., 90., 96.], [98.; 4]])
            .strategy
            .unwrap();
        assert_eq!(s.trades.len(), 2, "{script} {:?}", s.orders);
        assert_eq!(
            (s.trades[0].entry_price, s.trades[0].exit_price),
            (100., 95.)
        );
        assert_eq!(
            (s.trades[1].entry_price, s.trades[1].exit_price),
            (90., 96.)
        );
        assert_eq!(
            s.position.last().unwrap().size,
            if close_first { -1. } else { 0. }
        );
        assert_eq!(s.orders.len(), if close_first { 5 } else { 4 });
    }
}

#[test]
fn a_closing_reversal_owns_the_exit_only_if_submitted_before_the_named_close() {
    for (old, new) in [("long", "short"), ("short", "long")] {
        let entry = format!(r#"strategy.entry("B",strategy.{new},qty=2)"#);
        let close = r#"strategy.close("A")"#;
        for entry_first in [true, false] {
            let (first, second) = if entry_first {
                (entry.as_str(), close)
            } else {
                (close, entry.as_str())
            };
            let source = format!(
                r#"//@version=5
strategy("Closing reversal",calc_on_order_fills=true,process_orders_on_close=true)
if bar_index==0
    strategy.entry("A",strategy.{old},qty=1)
if bar_index==1
    {first}
    {second}
"#
            );
            let s = run(&source, &[[100.; 4], [101.; 4]]).strategy.unwrap();
            assert_eq!(s.trades.len(), 1);
            assert_eq!(s.position.last().unwrap().size.abs(), 2.);
            let orders = s
                .orders
                .iter()
                .map(|o| (o.id.as_str(), o.qty))
                .collect::<Vec<_>>();
            if entry_first {
                assert_eq!(orders, [("A", 1.), ("B", 3.)]);
            } else {
                assert_eq!(
                    orders,
                    [("A", 1.), ("Close entry(s) order A", 1.), ("B", 2.)]
                );
            }
        }
    }
}

#[test]
fn standalone_order_limits_use_the_same_grid_as_entry_limits() {
    for (direction, limit, expected) in [("long", 99.999, 99.99), ("short", 100.001, 100.01)] {
        let source = format!(
            r#"//@version=5
strategy("Order limit")
if bar_index==0
    strategy.order("L",strategy.{direction},qty=1,limit={limit})
"#
        );
        let s = run(&source, &[[100.; 4], [100., 101., 99., 100.]])
            .strategy
            .unwrap();
        assert_eq!(s.orders.len(), 1);
        assert_eq!(s.orders[0].price, expected);
    }
}

#[test]
fn order_reversal_reserves_percentages_of_the_grid_remainder() {
    let s = run(
        r#"//@version=6
strategy("Reverse")
if bar_index == 0
    strategy.order("Seed", strategy.short, qty=0.1499)
if bar_index == 1
    strategy.order("Add", strategy.long, qty=0.3641)
    strategy.exit("Half", "Add", profit=10, qty_percent=50)
    strategy.exit("Rest", "Add", profit=25, loss=30, qty_percent=100)
"#,
        &[[100.; 4], [100.; 4], [101., 101.5, 101., 101.25]],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades.len(), 3);
    assert_eq!(s.trades[0].qty, -0.1499);
    assert_eq!(s.trades[1].qty, 0.1071);
    assert_eq!(s.trades[2].qty, 0.1071);
    assert_eq!(s.trades[1].exit_price, 101.1);
    assert_eq!(s.trades[2].exit_price, 101.25);
}

#[test]
fn order_reduction_waits_for_the_matching_open_before_arming_a_stop() {
    let s = run(
        r#"//@version=6
strategy("Reduce and reverse")
if bar_index == 0
    strategy.order("Seed", strategy.short, qty=3)
if bar_index == 1
    strategy.order("Add", strategy.long, qty=2)
    strategy.exit("Stop", "Add", loss=50)
if bar_index == 2
    strategy.order("Add", strategy.long, qty=4)
"#,
        &[
            [100.; 4],
            [100.; 4],
            [101., 103., 99., 100.],
            [98., 98., 97., 97.],
        ],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades.len(), 3);
    assert_eq!((s.trades[0].qty, s.trades[0].exit_price), (-2., 101.));
    assert_eq!((s.trades[1].qty, s.trades[1].exit_price), (-1., 98.));
    assert_eq!((s.trades[2].qty, s.trades[2].exit_price), (3., 97.5));
}

#[test]
fn same_id_order_targets_survive_fifo_consumption_of_the_original_trade() {
    let s = run(
        r#"//@version=6
strategy("Order lots")
if bar_index == 0
    strategy.order("A", strategy.short, qty=2)
if bar_index == 1
    strategy.order("A", strategy.short, qty=6)
    strategy.exit("Half", "A", profit=50, qty_percent=50)
    strategy.exit("Rest", "A", profit=300, loss=400)
"#,
        &[
            [100.; 4],
            [100.; 4],
            [102., 102., 99., 99.],
            [99., 99., 97., 97.],
        ],
    )
    .strategy
    .unwrap();
    // The newer target closes two units of the old trade and one of the
    // new one. The old target can still release its own single unit.
    assert_eq!(
        s.trades
            .iter()
            .map(|t| (t.entry_price, t.exit_price, t.qty))
            .collect::<Vec<_>>(),
        [
            (100., 101.5, -2.),
            (102., 101.5, -1.),
            (102., 99.5, -1.),
            (102., 99., -3.),
            (102., 97., -1.)
        ]
    );
}

#[test]
fn legacy_order_uses_the_nearer_profit_before_deferring_the_exit() {
    let s = run(
        r#"//@version=4
strategy("Legacy order")
if bar_index == 0
    strategy.order("A", strategy.long, qty=1)
    strategy.exit("Target", "A", profit=100, trail_points=50)
"#,
        &[[100.; 4], [101., 102., 101., 102.]],
    )
    .strategy
    .unwrap();
    assert_eq!(s.trades.len(), 1);
    assert_eq!(s.trades[0].exit_price, 101.5);
}

#[test]
fn reversing_market_order_reduces_oca_peer_by_the_full_fill() {
    let s = run(
        r#"//@version=6
strategy("OCA on reversal")
if bar_index == 0
    strategy.order("Seed", strategy.short, qty=2)
if bar_index == 1
    strategy.order("A", strategy.long, qty=3, oca_name="g", oca_type=strategy.oca.reduce)
    strategy.order("B", strategy.long, qty=2, limit=99, oca_name="g", oca_type=strategy.oca.reduce)
    strategy.exit("Profit", "A", profit=100)
"#,
        &[
            [100.; 4],
            [100.; 4],
            [100., 100., 98., 99.],
            [100., 101., 100., 101.],
        ],
    )
    .strategy
    .unwrap();
    assert_eq!(
        s.orders
            .iter()
            .map(|o| (o.id.as_str(), o.qty))
            .collect::<Vec<_>>(),
        [("Seed", 2.), ("A", 3.), ("Profit", 1.)]
    );
}

#[test]
fn competing_stops_keep_the_submitted_reversal_size_and_its_protection() {
    for (exit_first, size, closing_sizes) in [
        (false, 2, vec![2., -3., -2.]),
        (false, 1, vec![2., -3., -1.]),
        (true, 2, vec![2., -5.]),
        (true, 1, vec![1., 1., -4.]),
    ] {
        let entry = r#"strategy.entry("B", strategy.short, qty=3, stop=99)"#;
        let exit = format!(r#"strategy.exit("X", "A", qty={size}, stop=99)"#);
        let (first, second) = if exit_first {
            (exit.as_str(), entry)
        } else {
            (entry, exit.as_str())
        };
        let script = format!(
            r#"//@version=6
strategy("Paired stops")
if bar_index == 0
    strategy.entry("A", strategy.long, qty=2)
if bar_index == 1
    {first}
    {second}
    strategy.exit("Y", "B", profit=50)
if bar_index == 2
    strategy.close_all()
"#
        );
        let s = run(
            &script,
            &[[100.; 4], [100.; 4], [100., 100., 98., 98.], [97.; 4]],
        )
        .strategy
        .unwrap();
        assert_eq!(
            s.trades.iter().map(|t| t.qty).collect::<Vec<_>>(),
            closing_sizes
        );
        assert_eq!(
            s.trades[if exit_first && size == 1 { 2 } else { 1 }].exit_price,
            98.5
        );
        if !exit_first {
            assert_eq!(s.trades.last().unwrap().id, "X");
        }
    }
}

#[test]
fn a_gap_through_both_stops_prioritizes_the_level_nearest_the_open() {
    for (open, first, qty) in [(100., "B", 3.), (103., "X", 5.)] {
        let script = r#"//@version=3
strategy("Two stops")
if cum(1)==1
    strategy.entry("A", strategy.short, qty=2)
if cum(1)==2
    strategy.entry("B", strategy.long, qty=3, stop=101)
    strategy.exit("X", "A", stop=102)
    strategy.exit("Y", "B", profit=25)
"#;
        let s = run(script, &[[100.; 4], [100.; 4], [open, 104., open, 104.]])
            .strategy
            .unwrap();
        assert_eq!(s.orders[1].id, first);
        assert_eq!(s.trades[1].qty, qty);
        assert_eq!(s.trades[1].exit_price, open.max(101.) + 0.25);
    }
}
