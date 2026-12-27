use super::*;

#[test]
fn inferred_path_cannot_reuse_the_open_for_a_new_market_close() {
    for recalculate in [false, true] {
        for immediate in [false, true] {
            let source = pine_syntax::SourceFile::new(
                "realtime-close.pine",
                format!(
                    r#"//@version=6
strategy("Opening close",calc_on_every_tick=true,calc_on_order_fills={recalculate})
if bar_index==0
    strategy.entry("L",strategy.long,qty=1)
if barstate.isrealtime and barstate.isnew
    strategy.close("L",immediately={immediate})
"#
                ),
            );
            let hir = analyze_source(&source).hir.unwrap();
            for (high, low, first) in [(108., 97., 97.), (102., 90., 102.)] {
                for inferred in [false, true] {
                    let mut runtime = RealtimeRuntime::new(&hir);
                    let open = Bar {
                        time: 120_000,
                        ..bar_volume(100., 0.)
                    };
                    let full = Bar {
                        time: open.time,
                        ..bar_ohlc(100., high, low, 101.)
                    };
                    let preview = runtime
                        .seed_open(
                            &[
                                bar(100.),
                                Bar {
                                    time: 60_000,
                                    ..bar(100.)
                                },
                                open,
                            ],
                            None,
                            true,
                        )
                        .unwrap();
                    assert_eq!(
                        preview.strategy.unwrap().trades.len(),
                        usize::from(immediate)
                    );
                    if inferred {
                        runtime.preview_inferred_ohlc(full, None).unwrap();
                    } else {
                        let observed = Bar {
                            time: open.time,
                            ..bar_ohlc(100., 100_f64.max(first), 100_f64.min(first), first)
                        };
                        runtime.update(BarUpdate::forming(observed)).unwrap();
                    }
                    let strategy = runtime
                        .update(BarUpdate::confirmed(full))
                        .unwrap()
                        .strategy
                        .unwrap();
                    assert_eq!(strategy.trades.len(), 1);
                    assert_eq!(
                        strategy.trades[0].exit_price,
                        if immediate { 100. } else { first },
                        "recalculate={recalculate} immediate={immediate} inferred={inferred}"
                    );
                }
            }
        }
    }
}

#[test]
fn realtime_market_orders_use_only_new_one_sided_extremes() {
    for direction in ["long", "short"] {
        for (high, low, close, expected) in [
            (106.0, 95.0, 101.0, 106.0),
            (105.0, 94.0, 99.0, 94.0),
            (105.0, 95.0, 101.0, 101.0),
            (106.0, 94.0, 101.0, 101.0),
        ] {
            let source = pine_syntax::SourceFile::new(
                "market-extreme.pine",
                format!(
                    r#"//@version=6
strategy("market", calc_on_every_tick=true)
varip int n = 0
if barstate.isrealtime
    n += 1
    if n == 1
        strategy.entry("T", strategy.{direction}, qty=1)
    if n == 2
        strategy.close("T")
plot(strategy.opentrades.entry_price(0))
plot(strategy.closedtrades.exit_price(0))
"#
                ),
            );
            let hir = analyze_source(&source).hir.unwrap();
            let mut runtime = RealtimeRuntime::new(&hir);
            runtime.update(BarUpdate::historical(bar(100.0))).unwrap();
            let mut first = bar_ohlc(100.0, 105.0, 95.0, 100.0);
            first.time = 60_000;
            runtime.update(BarUpdate::forming(first)).unwrap();
            let next = Bar {
                high,
                low,
                close,
                ..first
            };
            let entered = runtime.update(BarUpdate::forming(next)).unwrap();
            assert_eq!(entered.plots[0].values[0], PineValue::Na);
            assert_values_close(&entered.plots[0].values[1..], &[expected]);
            // Repeated cumulative extremes must not become new fill prices.
            let exited = runtime.update(BarUpdate::forming(next)).unwrap();
            assert_eq!(exited.plots[1].values[0], PineValue::Na);
            assert_values_close(&exited.plots[1].values[1..], &[close]);
        }
    }
}

#[test]
fn inferred_preview_orders_bracket_crossings_without_replaying_the_open() {
    let source = pine_syntax::SourceFile::new(
        "bracket.pine",
        r#"//@version=5
strategy("Bracket")
if bar_index==0
    strategy.entry("A",strategy.long,qty=1)
    strategy.exit("X","A",stop=95,limit=105)
plot(strategy.closedtrades)
"#,
    );
    let hir = analyze_source(&source).hir.unwrap();
    for (high, low, expected) in [(106., 90., 105.), (110., 94., 95.), (106., 94., 95.)] {
        let open = Bar {
            time: 60_000,
            ..bar_volume(100., 0.)
        };
        let full = Bar {
            time: open.time,
            ..bar_ohlc(100., high, low, 100.)
        };
        for inferred in [false, true] {
            let mut runtime = RealtimeRuntime::new(&hir);
            runtime.update(BarUpdate::historical(bar(100.))).unwrap();
            assert!(runtime.preview_inferred_ohlc(full, None).is_err());
            runtime.update(BarUpdate::forming(open)).unwrap();
            let revision = runtime.revision();
            assert!(
                runtime
                    .preview_inferred_ohlc(
                        Bar {
                            time: 120_000,
                            ..full
                        },
                        None
                    )
                    .is_err()
            );
            assert_eq!(runtime.revision(), revision);
            if inferred {
                runtime.preview_inferred_ohlc(full, None).unwrap();
                let preview = runtime.result().strategy.unwrap();
                assert_eq!(preview.trades.len(), 1);
                assert_eq!(preview.trades[0].exit_price, expected);
                assert!(runtime.preview_inferred_ohlc(full, None).is_err());
            } else {
                // An actual feed did not observe either side of this bracket.
                runtime.update(BarUpdate::forming(full)).unwrap();
            }
            assert_eq!(runtime.revision(), revision + 1);
            assert!(
                runtime
                    .confirmed_result()
                    .strategy
                    .unwrap()
                    .orders
                    .is_empty()
            );
            let result = runtime.update(BarUpdate::confirmed(full)).unwrap();
            let broker = result.strategy.unwrap();
            assert_eq!(broker.orders.len(), 1 + usize::from(inferred));
            assert_eq!(broker.trades.len(), usize::from(inferred));
            assert_eq!(
                broker.position.last().unwrap().size,
                if inferred { 0. } else { 1. }
            );
        }
    }
}

#[test]
fn inferred_preview_respects_the_stop_repriced_by_the_opening_script() {
    for recalc in [false, true] {
        let source = pine_syntax::SourceFile::new(
            "repriced.pine",
            format!(
                r#"//@version=5
strategy("Reprice",calc_on_every_tick=true,calc_on_order_fills={recalc})
if bar_index==0
    strategy.entry("L",strategy.long,qty=1)
if strategy.position_size>0
    strategy.exit("X","L",stop=close-3)
plot(strategy.closedtrades)
"#
            ),
        );
        let hir = analyze_source(&source).hir.unwrap();
        let mut runtime = RealtimeRuntime::new(&hir);
        runtime.update(BarUpdate::historical(bar(100.))).unwrap();
        runtime
            .update(BarUpdate::historical(Bar {
                time: 60_000,
                ..bar(100.)
            }))
            .unwrap();
        let open = Bar {
            time: 120_000,
            ..bar_volume(102., 0.)
        };
        let full = Bar {
            time: open.time,
            ..bar_ohlc(102., 103., 96., 102.)
        };
        runtime.update(BarUpdate::forming(open)).unwrap();
        runtime.preview_inferred_ohlc(full, None).unwrap();
        let result = runtime.update(BarUpdate::confirmed(full)).unwrap();
        let broker = result.strategy.unwrap();
        assert_eq!(broker.trades.len(), 1);
        assert_eq!(broker.trades[0].exit_price, 99.);
        assert_values_close(&result.plots[0].values[2..], &[1.]);
    }
}
