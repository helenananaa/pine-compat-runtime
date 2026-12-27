//! Reduced open-chart and fill timing controls. Each observed update is a
//! distinct feed event, even when the price repeats.
use pine_runtime::{Bar, BarUpdate, RealtimeRuntime, RuntimeResult, public_runtime_result_json};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn strategy(settings: &str, body: &str) -> RealtimeRuntime<'static> {
    let source = format!(
        r#"//@version=6
strategy("open orders", {settings})
varip int calls = 0
if barstate.isrealtime
    calls += 1
{body}
plot(calls)
plot(strategy.position_size)
plot(strategy.closedtrades)
plot(barstate.isnew ? 1 : 0)
plot(nz(strategy.position_size[1]))
"#
    );
    let analysis = analyze_source(&SourceFile::new("open.pine", &source));
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    RealtimeRuntime::from_program(analysis.hir.unwrap())
}

fn bar(index: i64, close: f64) -> Bar {
    Bar {
        time: index * 60_000,
        open: 100.,
        high: close.max(100.),
        low: close.min(100.),
        close,
        volume: 1.,
    }
}

fn elapsed(close: f64) -> Bar {
    Bar {
        high: 120.,
        low: 94.,
        ..bar(1, close)
    }
}

fn sample(snapshot: &RuntimeResult) -> Vec<f64> {
    snapshot
        .plots
        .iter()
        .map(|p| p.values.last().unwrap().as_f64().unwrap())
        .collect()
}

#[test]
fn only_preexisting_brackets_can_use_the_elapsed_range() {
    for carried in [true, false] {
        let when = if carried {
            "barstate.islastconfirmedhistory"
        } else {
            "barstate.isrealtime"
        };
        let mut rt = strategy(
            "calc_on_every_tick=true, calc_on_order_fills=true",
            &format!(
                r#"
if barstate.islastconfirmedhistory
    strategy.entry("L", strategy.long, qty=1)
if {when}
    strategy.exit("X", "L", stop=95, limit=115)"#
            ),
        );
        let first = rt
            .seed_open(&[bar(0, 100.), elapsed(106.)], None, false)
            .unwrap();
        let broker = first.strategy.as_ref().unwrap();
        assert_eq!(broker.orders[0].price, 100.);
        assert!(rt.confirmed_result().strategy.unwrap().orders.is_empty());
        if carried {
            assert_eq!(sample(&first), [1., 0., 1., 0., 0.]);
            assert_eq!(broker.trades[0].exit_price, 95.);
        } else {
            assert_eq!(sample(&first), [1., 1., 0., 0., 0.]);
            assert!(broker.trades.is_empty());
        }
        let second = rt.update(BarUpdate::forming(elapsed(107.))).unwrap();
        assert_eq!(sample(&second)[0], 2.);
        assert_eq!(second.strategy.unwrap().trades.len(), usize::from(carried));
        let end = rt.update(BarUpdate::confirmed(elapsed(115.))).unwrap();
        assert_eq!(sample(&end), [3., 0., 1., 0., 0.]);
        assert_eq!(
            end.strategy.unwrap().trades[0].exit_price,
            if carried { 95. } else { 115. }
        );
    }
}

#[test]
fn midbar_attachment_settles_earlier_fills_without_inventing_script_ticks() {
    for settings in ["calc_on_order_fills=true", "calc_on_order_fills=false"] {
        let mut rt = strategy(
            settings,
            r#"
if barstate.islastconfirmedhistory
    strategy.entry("L", strategy.long, stop=115, qty=1)"#,
        );
        let first = rt
            .seed_open(&[bar(0, 100.), elapsed(105.)], None, false)
            .unwrap();
        assert_eq!(first.plots[0].values.len(), 1);
        assert_eq!(first.strategy.unwrap().orders[0].price, 115.);
        let second = rt.update(BarUpdate::forming(elapsed(106.))).unwrap();
        assert_eq!(second.plots[0].values.len(), 1);
        let end = rt.update(BarUpdate::confirmed(elapsed(109.))).unwrap();
        assert_eq!(sample(&end), [1., 1., 0., 0., 0.]);
    }
    // An explicitly observed opening tick is point-priced.
    let mut rt = strategy(
        "calc_on_every_tick=true",
        r#"
if barstate.islastconfirmedhistory
    strategy.entry("L", strategy.long, stop=115, qty=1)"#,
    );
    let first = rt
        .seed_open(&[bar(0, 100.), elapsed(105.)], None, true)
        .unwrap();
    assert_eq!(sample(&first), [1., 0., 0., 1., 0.]);
    assert!(first.strategy.unwrap().orders.is_empty());
}

#[test]
fn immediate_close_settles_now_and_is_visible_to_pine_on_the_next_tick() {
    for after_fill in [2, 3] {
        for immediate in [true, false] {
            let mut rt = strategy(
                "calc_on_every_tick=true, calc_on_order_fills=true",
                &format!(
                    r#"
if calls == 1
    strategy.entry("A", strategy.long, qty=1)
if calls == {after_fill}
    strategy.close("A", immediately={immediate})
if calls == {after_fill}+1 and strategy.position_size == 0
    strategy.entry("B", strategy.long, qty=2)"#
                ),
            );
            let seed = rt
                .seed_open(&[bar(0, 100.), elapsed(103.)], None, false)
                .unwrap();
            assert_eq!(sample(&seed), [1., 0., 0., 0., 0.]);
            for i in 2..=after_fill {
                let pass = rt
                    .update(BarUpdate::forming(elapsed(102. + f64::from(i))))
                    .unwrap();
                assert_eq!(sample(&pass), [f64::from(i), 1., 0., 0., 0.]);
                assert_eq!(
                    pass.strategy.unwrap().trades.len(),
                    usize::from(immediate && i == after_fill)
                );
            }
            let next = rt.update(BarUpdate::forming(elapsed(108.))).unwrap();
            assert_eq!(sample(&next), [f64::from(after_fill + 1), 0., 1., 0., 0.]);
            let trade = &next.strategy.as_ref().unwrap().trades[0];
            assert_eq!(trade.entry_price, 104.);
            assert_eq!(
                trade.exit_price,
                if immediate {
                    102. + f64::from(after_fill)
                } else {
                    108.
                }
            );
            let end = rt.update(BarUpdate::confirmed(elapsed(108.))).unwrap();
            assert_eq!(sample(&end), [f64::from(after_fill + 2), 2., 1., 0., 0.]);
            assert_eq!(end.strategy.unwrap().orders.len(), 3);
        }
    }
}

#[test]
fn fill_only_callback_survives_failure_and_replica_replay() {
    let mut rt = strategy(
        "calc_on_order_fills=true",
        r#"
if barstate.islastconfirmedhistory
    strategy.entry("A", strategy.long, qty=1)
if barstate.isrealtime and strategy.position_size > 0
    strategy.close_all(immediately=true)
if calls == 2 and close == 101
    runtime.error("reject")"#,
    );
    let first = rt
        .seed_open(&[bar(0, 100.), bar(1, 100.)], None, true)
        .unwrap();
    assert_eq!(sample(&first), [1., 1., 0., 1., 0.]);
    assert_eq!(first.strategy.as_ref().unwrap().trades[0].exit_price, 100.);
    let mut replica = rt.replica();
    assert!(rt.apply_update(BarUpdate::forming(bar(1, 101.))).is_err());
    assert_eq!(rt.revision(), 1);
    assert_eq!(
        public_runtime_result_json(&rt.result()),
        public_runtime_result_json(&first)
    );
    for (tick, calls) in [
        (BarUpdate::forming(bar(1, 102.)), 2.),
        (BarUpdate::forming(bar(1, 103.)), 2.),
        (BarUpdate::confirmed(bar(1, 104.)), 3.),
    ] {
        replica.apply(&rt.apply_update(tick).unwrap()).unwrap();
        assert_eq!(sample(replica.result()), [calls, 0., 1., 0., 0.]);
        assert_eq!(
            public_runtime_result_json(replica.result()),
            public_runtime_result_json(&rt.result())
        );
    }
}

#[test]
fn closing_settlement_recalculates_on_next_bar_once() {
    let mut rt = strategy(
        "calc_on_order_fills=true, process_orders_on_close=true",
        r#"
if barstate.isrealtime and barstate.isconfirmed and bar_index == 1
    strategy.entry("A", strategy.long, qty=1)"#,
    );
    rt.seed_open(&[bar(0, 100.), bar(1, 100.)], None, true)
        .unwrap();
    let close = rt.update(BarUpdate::confirmed(bar(1, 101.))).unwrap();
    assert_eq!(sample(&close), [1., 0., 0., 0., 0.]);
    assert_eq!(close.strategy.unwrap().orders[0].price, 101.);
    let open = rt.update(BarUpdate::forming(bar(2, 100.))).unwrap();
    assert_eq!(sample(&open)[..4], [2., 1., 0., 1.]);
    let tick = rt.update(BarUpdate::forming(bar(2, 102.))).unwrap();
    assert_eq!(sample(&open), sample(&tick));
    let end = rt.update(BarUpdate::confirmed(bar(2, 103.))).unwrap();
    assert_eq!(sample(&end)[..4], [3., 1., 0., 0.]);
}
