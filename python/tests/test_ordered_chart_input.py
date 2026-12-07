"""Ordered chart snapshots on the indicator path (`chart_closed=`).

Event charts (bricks, ranges) can derive several bars from one source
timestamp. With closed flags the host supplies one snapshot in ordinal order:
equal timestamps stay distinct bars, confirmed rows form a prefix, and the
unconfirmed suffix executes as previews of this calculation only.
"""
import pine_compat
import pytest

T = 1_700_000_040_000

STATES = '''//@version=6
indicator("ordered")
plot(ta.sma(close, 2))
plot(time)
plot(bar_index)
plot(barstate.isconfirmed ? 1 : 0)
plot(barstate.islast ? 1 : 0)
plot(barstate.islastconfirmedhistory ? 1 : 0)
'''


def bar(close, time=T):
    return dict(time=time, open=close - 2, high=close, low=close - 2, close=close, volume=2)


def values(result):
    return [plot["values"] for plot in result["plots"]]


def test_capability_constants():
    assert pine_compat.ORDERED_CHART_INPUT_CONTRACT == "ordered-chart-input/1"
    assert pine_compat.EXTERNAL_ORDERED_CHART_SCHEMA_VERSION == 1
    assert pine_compat.EXTERNAL_CHART_EVENT_SCHEMA_VERSION == 1


def test_same_clock_rows_advance_history_and_keep_preview_states():
    bars = [bar(102), bar(104), bar(106)]
    result = pine_compat.run_script(STATES, bars, chart_closed=[True, False, False])
    assert values(result) == [[None, 103, 105], [T] * 3, [0, 1, 2], [1, 0, 0], [0, 0, 1], [1, 0, 0]]
    # A rewound snapshot is a fresh calculation; nothing carries over.
    rewound = pine_compat.run_script(STATES, [bar(102), bar(108)], chart_closed=[True, False])
    assert values(rewound)[0] == [None, 105]
    assert pine_compat.run_script(STATES, bars, chart_closed=[True, False, False]) == result


def test_requested_contexts_use_the_real_source_clock():
    source = '//@version=6\nindicator("context")\nplot(close)\nplot(request.security("BINANCE:ETHUSDT", "1", close))\n'
    request = [dict(time=t, open=c, high=c, low=c, close=c, volume=1)
               for t, c in [(T - 60_000, 77), (T, 88), (T + 60_000, 999)]]
    result = pine_compat.run_script(
        source, [bar(102), bar(104), bar(106)], chart_closed=[True] * 3,
        chart_symbol="BINANCE:BTCUSDT", chart_timeframe="1",
        request_bars={"BINANCE:ETHUSDT:1": request})
    assert values(result) == [[102, 104, 106], [88, 88, 88]]


def test_the_last_confirmed_row_is_counted_inside_the_calculation_window():
    source = STATES.replace('indicator("ordered")', 'indicator("window", calc_bars_count=3)')
    result = pine_compat.run_script(source, [bar(c) for c in (1, 2, 3, 4, 5)],
                                    chart_closed=[True, True, True, False, False])
    assert values(result)[3:] == [[1, 0, 0], [0, 0, 1], [1, 0, 0]]


def test_a_confirmed_increasing_snapshot_matches_an_ordinary_run():
    bars = [bar(100 + i % 3, T + i * 60_000) for i in range(6)]
    program = pine_compat.compile_script(STATES)
    assert program.run(bars, chart_closed=[True] * 6) == program.run(bars)


@pytest.mark.parametrize("bars,closed,clocks,message", [
    ([bar(1), bar(2)], [True], None, "must match"),
    ([bar(1), bar(2)], [True, True], [T], "must match"),
    ([bar(1), bar(2, T - 1)], [True, True], None, "nondecreasing"),
    ([bar(1), bar(2), bar(3)], [True, False, True], None, "cannot follow an unconfirmed"),
])
def test_invalid_snapshots_fail(bars, closed, clocks, message):
    with pytest.raises(ValueError, match=f"E_ORDERED_CHART_INPUT: .*{message}"):
        pine_compat.run_script(STATES, bars, chart_closed=closed, execution_times=clocks)


def test_strategies_need_external_accounts():
    with pytest.raises(ValueError, match="require external account execution"):
        pine_compat.run_script('//@version=6\nstrategy("s")\nplot(close)\n', [bar(1)], chart_closed=[True])
    program = pine_compat.compile_script('//@version=6\nstrategy("s")\nplot(close)\n')
    with pytest.raises(ValueError, match="close-only external execution"):
        program.run_external([bar(1)], [], ordered_chart=True, execution_passes=[])


def test_ordinary_runs_still_reject_repeated_times():
    with pytest.raises(ValueError, match="duplicate bar time"):
        pine_compat.run_script(STATES, [bar(1), bar(2)])
