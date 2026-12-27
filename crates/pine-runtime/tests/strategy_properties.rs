use pine_runtime::{
    Bar, BarUpdate, HistoricalRuntime, PreparedProgram, RealtimeRuntime, StrategyProperties,
    host_requirements,
};
use pine_sema::analyze_source;
use pine_syntax::SourceFile;

fn strategy() -> PreparedProgram {
    let input = SourceFile::new(
        "settings.pine",
        r#"//@version=6
strategy("Settings", initial_capital=1000, default_qty_type=strategy.percent_of_equity, default_qty_value=10)
if bar_index == 0
    strategy.entry("L", strategy.long)
plot(strategy.initial_capital)
plot(strategy.equity)
"#,
    );
    PreparedProgram::new(analyze_source(&input).hir.unwrap())
}

fn bar(i: i64, p: f64) -> Bar {
    Bar {
        time: i * 60_000,
        open: p,
        high: p,
        low: p,
        close: p,
        volume: 1.,
    }
}

#[test]
fn configured_program_is_independent_and_sizing_uses_the_new_balance() {
    let original = strategy();
    let mut running = RealtimeRuntime::from_prepared(&original);
    let properties=StrategyProperties::from_json(r#"{"initialCapital":2500,"calcOnEveryTick":true,"calcOnOrderFills":true,"processOrdersOnClose":true}"#).unwrap();
    let custom = original.with_strategy_properties(properties).unwrap();
    let contract = host_requirements(custom.hir());
    assert!(
        contract.execution.calc_on_every_tick
            && contract.execution.calc_on_order_fills
            && contract.execution.process_orders_on_close
    );
    let reset = custom
        .with_strategy_properties(StrategyProperties {
            calc_on_every_tick: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(!host_requirements(reset.hir()).execution.calc_on_every_tick);
    assert!(host_requirements(custom.hir()).execution.calc_on_every_tick);
    assert_eq!(reset.hir().strategy_settings.initial_capital, 2500.);
    let mut history = HistoricalRuntime::from_prepared(&custom);
    let bars = [bar(0, 10.), bar(1, 20.)];
    history.append_bars(&bars).unwrap();
    let result = history.result();
    let order = &result.strategy.as_ref().unwrap().orders[0];
    assert_eq!((order.bar_index, order.price, order.qty), (0, 10., 25.));
    assert_eq!(result.plots[0].values[0].as_f64(), Some(2500.));
    assert_eq!(result.plots[1].values[1].as_f64(), Some(2750.));
    let mut live = RealtimeRuntime::from_prepared(&custom);
    assert_eq!(live.seed_historical(&bars).unwrap(), result);
    live.update(BarUpdate::forming(bar(2, 15.))).unwrap();
    assert_eq!(live.replay_historical(&bars).unwrap(), result);
    let old = running.seed_historical(&bars).unwrap();
    assert_eq!(old.plots[0].values[0].as_f64(), Some(1000.));
    let old_order = &old.strategy.as_ref().unwrap().orders[0];
    // The original order sizes at the placement mark of 10, before the gap.
    assert_eq!(
        (old_order.bar_index, old_order.price, old_order.qty),
        (1, 20., 10.)
    );
}

#[test]
fn rejects_invalid_values_and_indicator_targets_without_mutation() {
    let original = strategy();
    let mut hir = original.hir().clone();
    for value in [0., -1., f64::INFINITY, f64::NAN] {
        let properties = StrategyProperties {
            initial_capital: Some(value),
            calc_on_every_tick: Some(true),
            ..Default::default()
        };
        assert!(properties.apply_to(&mut hir).is_err());
        assert_eq!(hir.strategy_settings, original.hir().strategy_settings);
    }
    for json in [
        "[]",
        r#"{"initialCapital":false}"#,
        r#"{"calcOnEveryTick":1}"#,
        r#"{"processOrdersOnClose":null}"#,
        r#"{"initialCapial":1000}"#,
        r#"{"initialCapital":0}"#,
        r#"{"calcOnOrderFills":true,"calcOnOrderFills":false}"#,
    ] {
        assert!(StrategyProperties::from_json(json).is_err(), "{json}");
    }
    let mut indicator = analyze_source(&SourceFile::new(
        "i.pine",
        "//@version=6\nindicator(\"i\")\nplot(close)",
    ))
    .hir
    .unwrap();
    assert!(
        StrategyProperties::default()
            .apply_to(&mut indicator)
            .is_err()
    );
}
