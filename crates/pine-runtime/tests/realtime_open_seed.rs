use pine_runtime::{
    Bar, BarUpdate, OutputRetention, RealtimeRuntime, RuntimeResult, public_runtime_result_json,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn compile(text: &str) -> pine_ir::HirProgram {
    let analysis = analyze_source(&SourceFile::new("open-seed.pine", text));
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    analysis.hir.unwrap()
}

fn bar(index: i64, price: f64) -> Bar {
    Bar {
        time: index * 60_000,
        open: price,
        high: price,
        low: price,
        close: price,
        volume: 1.0,
    }
}

fn values(result: &RuntimeResult, plot: usize) -> Vec<f64> {
    result.plots[plot]
        .values
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect()
}

#[test]
fn open_endpoint_and_historical_boundary_are_distinct() {
    let program = compile(
        r#"//@version=6
indicator("Open endpoint")
plot(barstate.islast ? 1 : 0)
plot(barstate.islastconfirmedhistory ? 1 : 0)
plot(last_bar_index)
plot(last_bar_time)
plot(chart.right_visible_bar_time)
plot(barstate.isnew ? 1 : 0)
plot(barstate.isconfirmed ? 1 : 0)
plot(barstate.islastconfirmedhistory[1] ? 1 : 0)
plot(close)
"#,
    );
    let bars = [bar(0, 10.), bar(1, 20.), bar(2, 30.)];
    let mut rt = RealtimeRuntime::new(&program);
    let live = rt.seed_open(&bars, None, true).unwrap();
    assert_eq!(rt.revision(), 1);
    assert!(rt.last_changes().is_none());
    assert_eq!(rt.confirmed_bar_count(), 2);
    assert_eq!(rt.forming_bar_time(), Some(120_000));
    assert_eq!(values(&live, 0), [0., 0., 1.]);
    assert_eq!(values(&live, 1), [0., 1., 0.]);
    assert_eq!(values(&live, 2), [2.; 3]);
    assert_eq!(values(&live, 3), [120_000.; 3]);
    assert_eq!(values(&live, 4), [120_000.; 3]);
    assert_eq!(values(&live, 5), [1.; 3]);
    assert_eq!(values(&live, 6), [1., 1., 0.]);
    assert_eq!(values(&live, 7), [0., 0., 1.]);
    assert_eq!(values(&rt.confirmed_result(), 8), [10., 20.]);
    let mut replica = rt.replica();
    for update in [
        BarUpdate::forming(bar(2, 35.)),
        BarUpdate::confirmed(bar(2, 40.)),
    ] {
        replica.apply(&rt.apply_update(update).unwrap()).unwrap();
        assert_eq!(
            public_runtime_result_json(replica.result()),
            public_runtime_result_json(&rt.result())
        );
    }
    let end = rt.confirmed_result();
    assert_eq!(values(&end, 5), [1., 1., 0.]);
    assert_eq!(values(&end, 6), [1.; 3]);
    assert_eq!(values(&end, 8), [10., 20., 40.]);
    let mut discovered = RealtimeRuntime::new(&program);
    discovered.seed_historical(&bars[..2]).unwrap();
    assert_eq!(values(&discovered.confirmed_result(), 0), [0., 1.]);
    assert_eq!(values(&discovered.confirmed_result(), 2), [1., 1.]);
}

#[test]
fn requested_history_uses_its_own_endpoint_on_an_open_chart() {
    use pine_runtime::{
        ChartContext, InMemoryRequestDataProvider, RequestEnvironment, RequestKey, RequestTimeframe,
    };
    use std::sync::Arc;
    let program = compile(
        r#"//@version=6
indicator("Independent endpoints")
plot(barstate.islast ? 1 : 0)
plot(barstate.islastconfirmedhistory ? 1 : 0)
plot(request.security("B", "1", barstate.islast ? 1 : 0))
plot(request.security("B", "1", barstate.islastconfirmedhistory ? 1 : 0))
"#,
    );
    let tf = RequestTimeframe::parse("1").unwrap();
    let mut data = InMemoryRequestDataProvider::new();
    data.insert(
        RequestKey::new("B", tf.clone()),
        vec![bar(0, 20.), bar(1, 21.)],
    )
    .unwrap();
    let env = RequestEnvironment::new(ChartContext::new("A", tf), Arc::new(data));
    let mut rt = RealtimeRuntime::with_request_environment(&program, env);
    let first = rt
        .seed_open(
            &[bar(0, 10.), bar(1, 11.), bar(2, 12.), bar(3, 13.)],
            None,
            true,
        )
        .unwrap();
    let end = rt.update(BarUpdate::confirmed(bar(3, 14.))).unwrap();
    for result in [first, end] {
        assert_eq!(values(&result, 0), [0., 0., 0., 1.]);
        assert_eq!(values(&result, 1), [0., 0., 1., 0.]);
        assert_eq!(values(&result, 2), [0., 1., 1., 1.]);
        assert_eq!(values(&result, 3), [0., 1., 1., 1.]);
    }
}

#[test]
fn open_window_counts_the_live_row_and_preserves_clock_offsets() {
    for count in [1, 2, 3, 5] {
        let program = compile(&format!(
            "//@version=6\nindicator(\"Window\",calc_bars_count={count})\nplot(timenow)\nplot(last_bar_index)\nplot(barstate.isnew?1:0)\nplot(bar_index)\nplot(barstate.islastconfirmedhistory?1:0)"
        ));
        let mut rt = RealtimeRuntime::new(&program);
        let bars = [bar(0, 10.), bar(1, 20.), bar(2, 30.)];
        let clocks = [10, 11, 12];
        rt.seed_open_without_output(&bars, Some(&clocks), false)
            .unwrap();
        let n = count.min(3);
        let result = rt.result();
        assert_eq!(values(&result, 0), [10., 11., 12.][3 - n..]);
        assert_eq!(values(&result, 1), vec![(n - 1) as f64; n]);
        assert_eq!(values(&result, 2), [1., 1., 0.][3 - n..]);
        assert_eq!(values(&result, 3), [0., 1., 2.][..n]);
        assert_eq!(values(&result, 4), [0., 1., 0.][3 - n..]);
        assert_eq!(rt.confirmed_bar_count(), 2);
        assert!(rt.update(BarUpdate::confirmed(bars[2])).is_err());
        let end = rt
            .update_with_execution_time(BarUpdate::confirmed(bars[2]), 13)
            .unwrap();
        assert_eq!(values(&end, 0), [10., 11., 13.][3 - n..]);
    }
}

#[test]
fn failed_seed_is_atomic_and_cannot_overwrite_a_live_session() {
    let program = compile(
        r#"//@version=6
indicator("Atomic")
varip int calls = 0
calls += 1
if close < 0
    runtime.error("invalid")
plot(calls)
plot(barstate.isfirst ? 1 : 0)
"#,
    );
    let mut rt = RealtimeRuntime::new(&program)
        .with_output_retention(OutputRetention::keep_confirmed_bars(1));
    let baseline = public_runtime_result_json(&rt.result());
    for input in [
        &[][..],
        &[bar(0, 10.), bar(0, 11.)],
        &[bar(0, -1.), bar(1, 10.)],
        &[bar(0, 10.), bar(1, -1.)],
    ] {
        assert!(rt.seed_open(input, None, true).is_err());
        assert_eq!(rt.revision(), 0);
        assert_eq!(public_runtime_result_json(&rt.result()), baseline);
    }
    assert!(rt.seed_open(&[bar(1, 10.)], Some(&[]), true).is_err());
    let only = rt.seed_open(&[bar(1, 10.)], None, true).unwrap();
    assert_eq!(values(&only, 0), [1.]);
    assert_eq!(values(&only, 1), [1.]);
    assert!(rt.seed_open(&[bar(2, 20.)], None, true).is_err());
    let end = rt.update(BarUpdate::confirmed(bar(1, 12.))).unwrap();
    assert_eq!(values(&end, 0), [2.]);
    assert!(rt.seed_open(&[bar(2, 20.)], None, true).is_err());
    assert_eq!(rt.revision(), 2);
    assert_eq!(
        rt.output_retention(),
        OutputRetention::keep_confirmed_bars(1)
    );
}

#[test]
fn strategy_uses_known_chart_length_without_an_early_last_bar_order() {
    let program = compile(
        r#"//@version=6
strategy("Last trade")
if bar_index == last_bar_index - 2
    strategy.entry("L",strategy.long,qty=1)
if barstate.islast
    strategy.close_all()
plot(strategy.position_size)
"#,
    );
    let bars = [bar(0, 10.), bar(1, 20.), bar(2, 30.), bar(3, 40.)];
    let mut rt = RealtimeRuntime::new(&program);
    rt.seed_open(&bars, None, true).unwrap();
    let result = rt.update(BarUpdate::confirmed(bars[3])).unwrap();
    let broker = result.strategy.unwrap();
    assert_eq!(broker.orders.len(), 1);
    assert_eq!(broker.orders[0].bar_index, 2);
    assert!(broker.trades.is_empty());
    assert_eq!(broker.position.last().unwrap().size, 1.);
}
