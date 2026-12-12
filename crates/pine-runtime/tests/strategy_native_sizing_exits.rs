use pine_runtime::{Bar, ChartContext, HistoricalRuntime, RequestEnvironment, RuntimeResult};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn run(script: &str, candles: &[[f64; 4]]) -> RuntimeResult {
    let analysis = analyze_source(&SourceFile::new("sizing-exits.pine", script));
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
    let result = runtime.result();
    let strategy = result.strategy.as_ref().unwrap();
    assert!(
        strategy.diagnostics.is_empty(),
        "{:?}",
        strategy.diagnostics
    );
    result
}

#[test]
fn equity_budget_uses_the_price_expected_at_submission() {
    for (command, side, args, expected_price, qty) in [
        ("entry", "long", ", limit=80.009", 80., 31.2187),
        ("order", "short", ", limit=125", 125., 19.98),
        ("entry", "long", ", limit=120", 101., 24.975),
        ("order", "long", "", 101.09, 24.9525),
        ("entry", "short", ", stop=110", 100.91, 24.9975),
        ("entry", "long", ", qty=3, limit=80", 80., 3.),
    ] {
        let script = format!(
            "//@version=6\nstrategy(\"equity\", initial_capital=10000, default_qty_type=strategy.percent_of_equity, default_qty_value=25, commission_value=0.1, slippage=9)\nif bar_index == 0\n    strategy.{command}(\"E\", strategy.{side}{args})"
        );
        let s = run(&script, &[[100.; 4], [101., 130., 75., 100.]])
            .strategy
            .unwrap();
        assert_eq!(s.orders.len(), 1, "{script}");
        assert!(
            (s.orders[0].price - expected_price).abs() < 1e-8,
            "{script}"
        );
        assert!((s.orders[0].qty.abs() - qty).abs() < 1e-8, "{script}");
    }
}

#[test]
fn nonpositive_levels_do_not_create_negative_default_sizes() {
    for args in ["strategy.long, limit=-1", "strategy.short, stop=0"] {
        let script = format!(
            "//@version=6\nstrategy(\"signed\", default_qty_type=strategy.percent_of_equity, default_qty_value=50)\nif bar_index==0\n    strategy.entry(\"E\", {args})"
        );
        let result = run(&script, &[[100.; 4], [100., 110., 90., 101.]]);
        assert!(result.strategy.unwrap().orders.is_empty());
    }
}

#[test]
fn stop_limit_executable_on_activation_does_not_wait_for_a_retrace() {
    for (side, stop, limit) in [("long", 105., 108.), ("short", 95., 92.)] {
        let script = format!(
            "//@version=6\nstrategy(\"activation\",slippage=9)\nif bar_index==0\n    strategy.entry(\"E\",strategy.{side},stop={stop},limit={limit})"
        );
        let s = run(&script, &[[100.; 4], [100., 110., 91., 101.]])
            .strategy
            .unwrap();
        assert_eq!(s.orders.len(), 1);
        assert_eq!(s.orders[0].price, stop);
    }
}

#[test]
fn partial_profit_and_trail_reserve_distinct_shares_of_a_future_entry() {
    for version in [4, 6] {
        for (side, sign) in [("long", 1.), ("short", -1.)] {
            let script = format!(
                "//@version={version}\nstrategy(\"partial\")\nif bar_index==0\n    strategy.entry(\"E\", strategy.{side}, qty=8)\nstrategy.exit(\"first\", qty_percent=50, profit=100)\nstrategy.exit(\"rest\", trail_points=100, trail_offset=50.6)"
            );
            let s = run(&script, &[[100.; 4], [100., 103., 97., 100.]])
                .strategy
                .unwrap();
            assert_eq!(s.trades.len(), 2, "{script}");
            assert_eq!(s.trades[0].qty, 4. * sign);
            assert_eq!(s.trades[1].qty, 4. * sign);
            assert_eq!(s.trades[0].exit_price, 100. + sign);
            assert_eq!(s.trades[1].exit_price, 100. + 2.5 * sign);
        }
    }
}

#[test]
fn newly_placed_trail_arms_at_close_and_can_fill_at_the_next_open() {
    let s = run(
        "//@version=6\nstrategy(\"gap\")\nif bar_index==0\n    strategy.entry(\"E\",strategy.long)\nif bar_index==1\n    strategy.exit(\"X\",\"E\",stop=90,trail_points=100,trail_offset=50)",
        &[[100.;4], [100., 106., 99., 104.], [103., 110., 102., 105.]],
    ).strategy.unwrap();
    assert_eq!(s.trades.len(), 1);
    assert_eq!(s.trades[0].exit_bar_index, 2);
    assert_eq!(s.trades[0].exit_price, 103.);
}

#[test]
fn stop_with_trail_points_defaults_to_zero_offset_for_modern_scripts() {
    for version in [5, 6] {
        for offset in ["", ",trail_offset=0", ",trail_offset=float(na)"] {
            for (side, stop, expected) in [("long", 90, 100.04), ("short", 110, 99.96)] {
                let script = format!(
                    r#"//@version={version}
strategy("Zero offset", calc_on_order_fills=true)
if bar_index==0
    strategy.entry("A",strategy.{side},qty=1)
if strategy.position_size!=0
    strategy.exit("X","A",stop={stop},trail_points=3.4{offset})
"#
                );
                let s = run(&script, &[[100.; 4], [100., 102., 99., 101.]])
                    .strategy
                    .unwrap();
                assert_eq!(s.trades.len(), 1, "{script}");
                assert!((s.trades[0].exit_price - expected).abs() < 1e-8, "{script}");
            }
        }
    }
}

#[test]
fn zero_offset_activation_respects_the_near_integer_tick_boundary() {
    for (args, expected) in [
        ("stop=90,trail_points=20.00005", 100.20),
        ("stop=90,trail_points=17.0023", 100.18),
        ("stop=90,trail_points=0.00009", 100.00),
        ("stop=90,trail_points=0.1", 100.01),
        ("stop=90,profit=20.00005", 100.21),
    ] {
        let script = format!(
            r#"//@version=5
strategy("Tick distance",calc_on_order_fills=true)
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
if strategy.position_size>0
    strategy.exit("X","A",{args})
"#
        );
        let s = run(&script, &[[100.; 4], [100., 102., 99., 101.]])
            .strategy
            .unwrap();
        assert_eq!(s.trades.len(), 1, "{args}");
        assert!((s.trades[0].exit_price - expected).abs() < 1e-8, "{args}");
    }
}

#[test]
fn zero_offset_tolerance_is_measured_on_the_activation_price() {
    let source = r#"//@version=5
strategy("Activation grid",calc_on_order_fills=true)
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
if strategy.position_size>0
    strategy.exit("X","A",stop=90,trail_points=20.0001)
"#;
    for (entry, expected) in [(180.64, 180.85), (166.27, 166.47)] {
        let s = run(
            source,
            &[[entry; 4], [entry, entry + 2., entry - 1., entry]],
        )
        .strategy
        .unwrap();
        assert_eq!(s.trades.len(), 1);
        assert!((s.trades[0].exit_price - expected).abs() < 1e-8, "{entry}");
    }
}

#[test]
fn carried_zero_offset_exit_allows_open_reentry_unless_the_stop_ratchets() {
    let script = r#"//@version=5
strategy("Carried trail",calc_on_order_fills=true)
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
if bar_index==2
    strategy.exit("X","A",stop=90,trail_points=100)
if bar_index==3 and strategy.closedtrades==1
    strategy.entry("B",strategy.short,qty=1)
if strategy.position_size<0
    strategy.exit("Y","B",stop=80)
"#;
    for (open, entry, exit) in [(103., 103., 107.), (104., 104., 107.), (105., 107., 95.)] {
        let s = run(
            script,
            &[
                [100.; 4],
                [100.; 4],
                [100., 106., 99., 104.],
                [open, 107., 95., 102.],
            ],
        )
        .strategy
        .unwrap();
        assert_eq!(s.trades.len(), 2, "{open} {:?}", s.orders);
        assert_eq!(s.trades[0].exit_price, open);
        assert_eq!(
            (s.trades[1].entry_price, s.trades[1].exit_price),
            (entry, exit)
        );
    }
}

#[test]
fn combined_stop_and_gap_limit_fills_respect_the_price_grid() {
    let s = run(
        "//@version=6\nstrategy(\"stop\")\nif bar_index==0\n    strategy.entry(\"E\",strategy.long)\n    strategy.exit(\"X\",\"E\",stop=98.987,trail_points=500,trail_offset=30)",
        &[[100.;4], [100.,101.,97.,99.]],
    ).strategy.unwrap();
    assert_eq!(s.trades[0].exit_price, 98.98);
    let s = run(
        "//@version=6\nstrategy(\"gap\")\nif bar_index==0\n    strategy.entry(\"E\",strategy.long)\n    strategy.exit(\"X\",\"E\",limit=110)",
        &[[100.;4], [100.;4], [112.125;4]],
    ).strategy.unwrap();
    assert_eq!(s.trades[0].exit_price, 112.13);
}
