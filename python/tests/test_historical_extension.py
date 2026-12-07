"""A fixed history extended with newly closed bars equals one dataset of every bar.

Hosts that follow live bars keep a historical session and extend it as bars close
instead of executing the whole prefix again. Where the equality cannot hold, the
runtime refuses the extension before changing state, so a host rebuilds instead.
"""
from __future__ import annotations

import json
import math
from pathlib import Path

import pine_compat
import pytest

ROOT = Path(__file__).resolve().parents[2]
CHART = dict(chart_symbol="BINANCE:BTCUSDT", chart_timeframe="1")

SCRIPTS = {
    "market": '''//@version=6
strategy("Market", overlay=true, initial_capital=10000, default_qty_type=strategy.percent_of_equity, default_qty_value=50)
fast = ta.sma(close, 3)
slow = ta.sma(close, 8)
if ta.crossover(fast, slow)
    strategy.entry("L", strategy.long)
if ta.crossunder(fast, slow)
    strategy.close("L")
plot(fast)
''',
    "limits_stops_brackets": '''//@version=6
strategy("Orders", overlay=true, initial_capital=10000, pyramiding=2, default_qty_type=strategy.percent_of_equity, default_qty_value=20, commission_type=strategy.commission.percent, commission_value=0.05, slippage=2)
r = ta.rsi(close, 5)
if r < 35
    strategy.entry("L", strategy.long, limit=close - 0.3)
if r > 65
    strategy.entry("S", strategy.short, stop=close - 0.2)
strategy.exit("XL", "L", profit=80, loss=60)
strategy.exit("XS", "S", trail_points=50, trail_offset=20)
plot(r)
''',
    "orders_on_close": '''//@version=6
strategy("Close", overlay=true, initial_capital=10000, process_orders_on_close=true, default_qty_type=strategy.percent_of_equity, default_qty_value=30)
if ta.crossover(close, ta.ema(close, 9))
    strategy.entry("L", strategy.long)
if ta.crossunder(close, ta.ema(close, 9))
    strategy.entry("S", strategy.short)
plot(ta.ema(close, 9))
''',
    "every_history_tick": '''//@version=6
strategy("Ticks", overlay=true, initial_capital=10000, calc_on_every_history_tick=true, default_qty_type=strategy.percent_of_equity, default_qty_value=25)
if close > ta.sma(close, 6)
    strategy.entry("L", strategy.long, stop=high)
strategy.exit("XL", "L", profit=40, loss=40)
plot(close)
''',
    "indicator_state_drawings_alerts": '''//@version=6
indicator("State", overlay=true)
var count = 0
var line last = na
basis = ta.ema(close, 10)
if ta.cross(close, basis)
    count += 1
    label.new(bar_index, high, str.tostring(count))
    line.delete(last)
    last := line.new(bar_index - 1, basis[1], bar_index, basis)
    alert("cross " + str.tostring(count), alert.freq_once_per_bar_close)
plot(basis)
plot(count)
plotshape(ta.crossover(close, basis), style=shape.triangleup)
''',
}

# Each read makes an earlier bar depend on where the dataset ends.
HORIZON_READS = [
    "plot(last_bar_index)",
    "plot(last_bar_time)",
    "plot(barstate.islast ? 1 : 0)",
    "plot(barstate.islastconfirmedhistory ? 1 : 0)",
    "plot(chart.right_visible_bar_time)",
    "plot(session.islastbar ? 1 : 0)",
    "plot(session.islastbar_regular ? 1 : 0)",
    "f() =>\n    last_bar_index - bar_index\nplot(f())",
]


def _bars(count, seed=0):
    rows = []
    for index in range(count):
        close = 100 + 10 * math.sin((index + seed) / 7.0) + ((index * 7 + seed) % 5) * 0.3
        open_ = close - 0.5 if index % 2 else close + 0.5
        rows.append({"time": 1_700_000_000_000 + index * 60_000, "open": open_,
                     "high": max(open_, close) + 1, "low": min(open_, close) - 1,
                     "close": close, "volume": 10.0})
    return rows


def _session(program, bars, clocks):
    return program.historical_session(bars, execution_times=clocks, **CHART)


def _extended(program, bars, clocks, first, steps):
    session = _session(program, bars[:first], None if clocks is None else clocks[:first])
    output = session.advance(first)
    count = first
    for step in steps:
        session.extend(bars[count:count + step],
                       execution_times=None if clocks is None else clocks[count:count + step])
        count += step
        output = session.advance(count)
    assert count == len(bars) and session.cursor == count
    return output


@pytest.mark.parametrize("name", sorted(SCRIPTS))
@pytest.mark.parametrize("clocked", [False, True])
def test_extension_equals_the_complete_dataset(name, clocked):
    program = pine_compat.compile_script(SCRIPTS[name])
    assert program.history_extension_blocker is None
    bars = _bars(360, seed=len(name))
    clocks = [bar["time"] + 59_999 for bar in bars] if clocked else None
    complete = program.run(bars, execution_times=clocks, **CHART)
    if complete.get("strategy"):
        assert complete["strategy"]["trades"], "fixture must trade"
    assert _extended(program, bars, clocks, 240, [1] * 120) == complete
    assert _extended(program, bars, clocks, 60, [7, 50, 1, 2, 240]) == complete


@pytest.mark.parametrize("read", HORIZON_READS)
def test_reads_of_the_horizon_refuse_extension_and_keep_the_session(read):
    program = pine_compat.compile_script(f'//@version=6\nindicator("Horizon")\n{read}\n')
    assert "dataset ends" in program.history_extension_blocker
    bars = _bars(20)
    session = _session(program, bars[:10], None)
    session.advance(10)
    with pytest.raises(ValueError, match="E_HISTORY_EXTENSION_UNSUPPORTED: the script reads"):
        session.extend(bars[10:])
    assert session.cursor == 10
    assert session.advance(10) == program.run(bars[:10], **CHART)


def test_calc_bars_count_and_requests_refuse_extension():
    window = pine_compat.compile_script('//@version=6\nindicator("Window", calc_bars_count=5)\nplot(close)\n')
    assert "calc_bars_count" in window.history_extension_blocker
    unlimited = pine_compat.compile_script('//@version=6\nindicator("All", calc_bars_count=0)\nplot(close)\n')
    assert unlimited.history_extension_blocker is None

    requested = pine_compat.compile_script('''//@version=6
indicator("Requested")
plot(request.security("OTHER", "1", close))
''')
    assert "requested data" in requested.history_extension_blocker
    bars = _bars(12)
    supplied = {"OTHER:1": [dict(bar, close=bar["close"] + 1) for bar in bars]}
    session = requested.historical_session(bars[:8], request_bars=supplied, **CHART)
    session.advance(8)
    with pytest.raises(ValueError, match="E_HISTORY_EXTENSION_UNSUPPORTED: requested data"):
        session.extend(bars[8:])
    assert session.cursor == 8


def test_frozen_session_inputs_refuse_extension():
    strategy = '''//@version=6
strategy("Windows")
if bar_index == 1
    strategy.entry("L", strategy.long, qty=1)
plot(strategy.position_size)
'''
    program = pine_compat.compile_script(strategy)
    bars = _bars(6)
    windows = {"schemaVersion": 1,
               "bars": [{"barIndex": i, "windowId": "day", "tradingDayId": "day"} for i in range(4)]}
    session = program.historical_session(bars[:4], session_windows=windows, **CHART)
    session.advance(4)
    with pytest.raises(ValueError, match="E_HISTORY_EXTENSION_UNSUPPORTED: session windows"):
        session.extend(bars[4:])

    fixtures = ROOT / "tests/fixtures/runtime"
    magnified = pine_compat.compile_script((fixtures / "strategy_use_bar_magnifier_gap.pine").read_text())
    magnifier = json.loads((fixtures / "strategy_use_bar_magnifier_gap.json").read_text())
    chart = [{"time": 1000, "open": 10, "high": 10, "low": 10, "close": 10, "volume": 1},
             {"time": 2000, "open": 10, "high": 12, "low": 8, "close": 11, "volume": 1}]
    session = magnified.historical_session(chart, magnifier_bars=magnifier)
    session.advance(2)
    with pytest.raises(ValueError, match="E_HISTORY_EXTENSION_UNSUPPORTED: Bar Magnifier"):
        session.extend([{"time": 3000, "open": 11, "high": 12, "low": 10, "close": 11, "volume": 1}])
    assert session.advance(2) == magnified.run(chart, magnifier_bars=magnifier)


def test_extension_is_strict_and_rejections_keep_the_session():
    program = pine_compat.compile_script(SCRIPTS["market"])
    bars = _bars(30)
    session = _session(program, bars[:10], None)
    with pytest.raises(ValueError, match="reach its horizon"):
        session.extend(bars[10:12])
    session.advance(10)
    with pytest.raises(ValueError, match="requires new bars"):
        session.extend([])
    with pytest.raises(ValueError, match="increasing time order"):
        session.extend(bars[9:12])
    with pytest.raises(ValueError, match="sorted"):
        session.extend([bars[11], bars[10]])
    with pytest.raises(ValueError, match="execution_times"):
        session.extend(bars[10:12], execution_times=[1, 2])
    clocked = _session(program, bars[:10], [bar["time"] + 59_999 for bar in bars[:10]])
    clocked.advance(10)
    with pytest.raises(ValueError, match="execution_times"):
        clocked.extend(bars[10:12])
    with pytest.raises(ValueError, match="execution timestamp count"):
        clocked.extend(bars[10:12], execution_times=[bars[10]["time"] + 59_999])
    session.extend(bars[10:12])
    assert session.advance(12) == program.run(bars[:12], **CHART)


def test_a_fork_keeps_its_own_horizon():
    program = pine_compat.compile_script(SCRIPTS["market"])
    bars = _bars(40)
    session = _session(program, bars[:20], None)
    session.advance(20)
    fork = session.fork()
    session.extend(bars[20:])
    assert session.advance(40) == program.run(bars, **CHART)
    with pytest.raises(ValueError, match="outside forward range"):
        fork.advance(21)
    assert fork.cursor == 20
    fork.extend(bars[20:30])
    assert fork.advance(30) == program.run(bars[:30], **CHART)
