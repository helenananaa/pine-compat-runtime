"""Host-selected strategy properties on independent program handles."""
import math
import pytest
import pine_compat


SOURCE = """//@version=6
strategy("Starting equity", initial_capital=1000, default_qty_type=strategy.percent_of_equity, default_qty_value=10)
if bar_index == 0
    strategy.entry("L", strategy.long)
plot(strategy.initial_capital)
plot(strategy.equity)
"""

BARS = [
    dict(time=i * 60_000, open=p, high=p, low=p, close=p, volume=10)
    for i, p in enumerate([10, 20])
]


def test_host_properties_are_scoped_to_a_new_program_and_its_sessions():
    original = pine_compat.compile_script(SOURCE)
    before = original.realtime_session()
    custom = original.with_strategy_properties(
        initial_capital=2500, calc_on_every_tick=True, calc_on_order_fills=True,
        process_orders_on_close=True,
    )
    contract = custom.host_requirements()["execution"]
    for key in ("calcOnEveryTick", "calcOnOrderFills", "processOrdersOnClose"):
        assert contract[key] is True
        assert original.host_requirements()["execution"][key] is False
    result = custom.run(BARS)
    assert result["plots"][0]["values"] == [2500, 2500]
    assert result["plots"][1]["values"][-1] == 2750
    assert result["strategy"]["orders"][0]["qty"] == 25
    assert before.seed(BARS) == original.run(BARS)
    assert original.run(BARS)["strategy"]["orders"][0]["qty"] == 10
    live = custom.realtime_session()
    assert live.seed(BARS) == result
    assert live.replay(BARS) == result
    changed = custom.with_strategy_properties(calc_on_every_tick=False)
    assert changed.host_requirements()["execution"]["calcOnEveryTick"] is False
    assert changed.host_requirements()["execution"]["calcOnOrderFills"] is True
    assert changed.run(BARS)["plots"][0]["values"] == [2500, 2500]


@pytest.mark.parametrize("value", [0, -1, math.inf, math.nan, "1000", True])
def test_invalid_properties_leave_the_original_usable(value):
    original = pine_compat.compile_script(SOURCE)
    with pytest.raises(ValueError):
        original.with_strategy_properties(initial_capital=value)
    assert original.run(BARS)["plots"][0]["values"][0] == 1000


def test_properties_validate_boolean_flags_and_require_a_strategy():
    original = pine_compat.compile_script(SOURCE)
    for option in ("calc_on_every_tick", "calc_on_order_fills", "process_orders_on_close"):
        with pytest.raises(ValueError, match="must be a bool"):
            original.with_strategy_properties(**{option: 1})
    indicator = pine_compat.compile_script('//@version=6\nindicator("i")\nplot(close)')
    with pytest.raises(ValueError, match="require a strategy"):
        indicator.with_strategy_properties(initial_capital=12)
