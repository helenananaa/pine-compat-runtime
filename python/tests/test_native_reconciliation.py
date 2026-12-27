"""Small, self-contained release checks through the installed Python binding."""

import pine_compat
import pytest


def bars(*prices):
    return [
        dict(time=i * 60_000, open=o, high=h, low=l, close=c, volume=1)
        for i, (o, h, l, c) in enumerate(prices)
    ]


def test_hma_eight_first_value_uses_two_bar_smoothing():
    source = """//@version=5
indicator("HMA warmup")
plot(ta.hma(close, 8))
"""
    series = bars(*[(p, p, p, p) for p in range(1, 11)])
    values = pine_compat.run_script(source, series)["plots"][0]["values"]
    assert values[:8] == [None] * 8
    assert values[8:] == pytest.approx([9.0, 10.0])


@pytest.mark.parametrize("attached,expected", [(True, (1, 93)), (False, (2, 98))])
def test_relative_exit_eligibility_after_a_price_fill(attached, expected):
    early = 'strategy.exit("XB", "B", profit=300)' if attached else ""
    source = f"""//@version=5
strategy("Order observations", pyramiding=3, calc_on_order_fills=true)
if bar_index == 0
    strategy.entry("A", strategy.long, qty=1, limit=96)
if bar_index == 1 and strategy.opentrades == 1 and strategy.closedtrades == 0
    strategy.entry("B", strategy.long, qty=2, limit=94)
    {early}
if bar_index == 1 and strategy.opentrades == 2
    strategy.exit("XB", "B", profit=300)
"""
    data = bars((100, 100, 100, 100), (100, 102, 90, 98), (98, 98, 98, 98))
    chart = {"$chart": {"minMove": 1, "priceScale": 100}}
    strategy = pine_compat.compile_script(source).run(data, request_bars=chart)["strategy"]
    assert strategy["diagnostics"] == []
    assert [t["entryPrice"] for t in strategy["trades"]] == [96, 90]
    assert [(t["exitBarIndex"], t["exitPrice"]) for t in strategy["trades"]] == [expected] * 2


def test_separate_close_preserves_the_resting_reversal_quantity():
    source = """//@version=5
strategy("Resting reversal")
if bar_index == 0
    strategy.entry("Old", strategy.short, qty=2)
if bar_index == 1
    strategy.entry("New", strategy.long, qty=3, stop=11, limit=12)
    strategy.close("Old")
"""
    data = bars(*([(10, 10, 10, 10)] * 3 + [(11, 11, 11, 11)]))
    strategy = pine_compat.run_script(source, data)["strategy"]
    assert strategy["diagnostics"] == []
    assert strategy["position"][-1]["size"] == 5
