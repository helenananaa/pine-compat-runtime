"""An open chart already has a last row when its historical prefix executes."""
import pytest
import pine_compat


SOURCE = """//@version=6
indicator("Chart endpoint")
plot(last_bar_index)
plot(barstate.islast ? 1 : 0)
plot(barstate.islastconfirmedhistory ? 1 : 0)
plot(barstate.isnew ? 1 : 0)
plot(timenow)
plot(close)
"""


def bar(n, price):
    return dict(time=n * 60_000, open=price, high=price, low=price, close=price, volume=1)


def test_open_seed_separates_history_and_replaces_only_the_live_row():
    session = pine_compat.create_realtime_session(SOURCE)
    bars = [bar(1, 10), bar(2, 20), bar(3, 30)]
    for bad in [1, "false", []]:
        with pytest.raises(ValueError, match="opening_update must be a bool"):
            session.seed_open(bars, opening_update=bad)
    with pytest.raises(ValueError, match="timestamp count"):
        session.seed_open(bars, execution_times=[10, 20])
    assert not session.is_seeded
    first = session.seed_open(bars, execution_times=[10, 20, 30], opening_update=False)
    assert session.confirmed_bars == 2
    assert session.forming_time == 180_000
    assert [p["values"] for p in first["plots"]] == [
        [2, 2, 2], [0, 0, 1], [0, 1, 0], [1, 1, 0], [10, 20, 30], [10, 20, 30]
    ]
    assert session.confirmed_result()["plots"][-1]["values"] == [10, 20]
    with pytest.raises(ValueError, match="already been seeded"):
        session.seed_open_state(bars)
    replica = session.replica()
    replica.apply(session.apply_forming(bar(3, 31), execution_time=35))
    replica.apply(session.apply_confirmed(bar(3, 32), execution_time=40))
    assert replica.result() == session.result() == session.confirmed_result()
    assert session.result()["plots"][-1]["values"] == [10, 20, 32]
    assert first["plots"][-1]["values"] == [10, 20, 30]


def test_open_seed_state_failure_leaves_a_fresh_session():
    session = pine_compat.create_realtime_session(SOURCE)
    with pytest.raises(ValueError, match="forming bar"):
        session.seed_open_state([])
    with pytest.raises(ValueError, match="execution timestamp"):
        session.seed_open_state([bar(0, 10)])
    assert not session.is_seeded
    assert session.seed_open_state([bar(0, 10)], execution_times=[20]) is None
    assert session.confirmed_bars == 0
    assert session.result()["plots"][3]["values"] == [1]


def test_attached_strategy_prices_and_script_state_across_immediate_close():
    code = """//@version=6
strategy("Attach")
varip int passes = 0
if barstate.islastconfirmedhistory
    strategy.entry("A", strategy.long, qty=1)
if barstate.isrealtime
    passes += 1
    if passes == 1
        strategy.close("A", immediately=true)
plot(passes)
plot(strategy.position_size)
plot(strategy.closedtrades)
"""
    compiled = pine_compat.compile_script(code).with_strategy_properties(
        calc_on_every_tick=True, calc_on_order_fills=True
    )
    live = compiled.realtime_session()
    tick = dict(bar(1, 100), high=120, low=94, close=106)
    first = live.seed_open([bar(0, 100), tick], opening_update=False)
    assert [p["values"][-1] for p in first["plots"]] == [1, 1, 0]
    trade, = first["strategy"]["trades"]
    assert (trade["entryPrice"], trade["exitPrice"]) == (100, 106)
    assert live.confirmed_result()["strategy"]["trades"] == []
    replica = live.replica()
    for change, passes in [(live.apply_forming, 2), (live.apply_confirmed, 3)]:
        replica.apply(change(tick))
        assert replica.result() == live.result()
        assert [p["values"][-1] for p in live.result()["plots"]] == [passes, 0, 1]
    assert live.confirmed_result()["strategy"]["trades"] == [trade]
