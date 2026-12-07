"""Frozen candle grids expressed as host bar calendars.

Hosts with their own candle grids (a provider's daily cut in another timezone,
DST-shortened windows) supply each window as a calendar interval. Everything
that depends on bar boundaries then follows those windows, and a timeframe or
time the host did not freeze fails instead of falling back to continuous UTC.
"""
import pine_compat
import pytest

DAY = 86_400_000
HOUR = 3_600_000

# Irregular, contiguous daily windows: the third window opens an hour early.
WINDOWS = [(0, DAY), (DAY, 2 * DAY - HOUR), (2 * DAY - HOUR, 3 * DAY - HOUR),
           (3 * DAY - HOUR, 4 * DAY - HOUR)]
LABELS = [0, DAY, 2 * DAY, 3 * DAY]
TWO_DAYS = [(0, 2 * DAY - HOUR, DAY), (2 * DAY - HOUR, 4 * DAY - HOUR, 3 * DAY)]
BARS = [dict(time=open_, open=1, high=2, low=0, close=1, volume=1) for open_, _ in WINDOWS]


def calendar(symbol, timezone, streams):
    return dict(schemaVersion=1, symbols=[dict(symbol=symbol, timezone=timezone, timeframes=[
        dict(timeframe=timeframe,
             intervals=[dict(open=o, close=c, tradingDay=d) for o, c, d in intervals])
        for timeframe, intervals in streams.items()
    ])])


def options(daily=None):
    daily = [(o, c, d) for (o, c), d in zip(WINDOWS, LABELS)] if daily is None else daily
    # Request streams are keyed by the literal timeframe a script requests
    # ("D" here), unlike calendars, which treat "D" and "1D" as one timeframe.
    return dict(chart_symbol="TEST", chart_timeframe="1D", request_bars={
        "TEST:D": BARS,
        "$barCalendars": calendar("TEST", "Etc/UTC", {"D": daily, "2D": TWO_DAYS}),
    })


def test_windows_govern_close_cross_period_requests_and_changes():
    result = pine_compat.run_script('''//@version=6
indicator("windows")
plot(time_close)
plot(time_close("D"))
plot(time_close("2D"))
plot(request.security(syminfo.tickerid, "D", time_close))
plot(timeframe.change("2D") ? 1 : 0)
plot(time_tradingday)
''', BARS, **options())
    ends = [end for _, end in WINDOWS]
    assert [plot["values"] for plot in result["plots"]] == [
        ends,
        ends,
        [2 * DAY - HOUR] * 2 + [4 * DAY - HOUR] * 2,
        ends,
        [0, 0, 1, 0],
        LABELS,
    ]


@pytest.mark.parametrize("expr", ['time_close("3D")', 'timeframe.change("3D") ? 1 : 0'])
def test_a_timeframe_the_host_did_not_freeze_fails_instead_of_using_utc(expr):
    with pytest.raises(ValueError, match="missing bar calendar timeframe"):
        pine_compat.run_script(f'//@version=6\nindicator("missing")\nplot({expr})\n',
                               BARS, **options())


def test_a_chart_bar_outside_the_frozen_windows_fails():
    daily = [(o, c, d) for (o, c), d in zip(WINDOWS[:2], LABELS[:2])]
    with pytest.raises(ValueError, match="missing bar calendar coverage"):
        pine_compat.run_script('//@version=6\nindicator("missing")\nplot(time_close)\n',
                               BARS, **options(daily))


def test_realtime_replacement_and_confirmation_match_batch():
    source = '//@version=6\nindicator("stream")\nplot(time_close)\nplot(ta.sma(close, 2))\n'
    session = pine_compat.create_realtime_session(source, **options())
    session.seed(BARS[:1])
    session.update_forming({**BARS[1], "close": 2})
    session.update_forming(BARS[1])
    session.update_confirmed(BARS[1])
    for bar in BARS[2:]:
        session.update_confirmed(bar)
    assert session.result()["plots"] == pine_compat.run_script(source, BARS, **options())["plots"]


def test_a_daily_grid_cut_in_another_timezone():
    # Daily candles cut at 00:00 Asia/Shanghai (16:00 UTC), weeks from Monday.
    base = 1_704_067_200_000  # 2024-01-01T00:00:00Z, a Monday
    cut = base - 8 * HOUR
    daily = [(cut + i * DAY, cut + (i + 1) * DAY, base + i * DAY) for i in range(14)]
    weekly = [(cut, cut + 7 * DAY, base + 6 * DAY), (cut + 7 * DAY, cut + 14 * DAY, base + 13 * DAY)]
    bars = [dict(time=cut + i * DAY, open=1, high=2, low=0, close=1, volume=1) for i in range(10)]
    result = pine_compat.run_script('''//@version=6
indicator("shanghai")
plot(time_close - time)
plot(dayofmonth)
plot(dayofweek)
plot(time_tradingday)
plot(timeframe.change("W") ? 1 : 0)
plot(time_close("W"))
plot(syminfo.timezone == "Asia/Shanghai" ? 1 : 0)
''', bars, chart_symbol="BINANCE:BTCUSDT", chart_timeframe="1D", request_bars={
        "$barCalendars": calendar("BINANCE:BTCUSDT", "Asia/Shanghai", {"D": daily, "W": weekly}),
    })
    assert [plot["values"] for plot in result["plots"]] == [
        [DAY] * 10,
        list(range(1, 11)),
        [2, 3, 4, 5, 6, 7, 1, 2, 3, 4],
        [base + i * DAY for i in range(10)],
        [0] * 7 + [1, 0, 0],
        [cut + 7 * DAY] * 7 + [cut + 14 * DAY] * 3,
        [1] * 10,
    ]
