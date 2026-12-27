"""Check one simple trading rule under 64 combinations of realtime settings.

Run with an installed pine_compat wheel. Optional --cli and --wasm arguments
also exercise an executable and a generated Node module on the same cases.
"""
from __future__ import annotations

import argparse
import csv
import itertools
import json
from pathlib import Path
import subprocess
import tempfile

import pine_compat


SOURCE = """//@version=6
strategy("Timing", initial_capital=1000, calc_on_every_tick=true, calc_on_order_fills=true, process_orders_on_close=true)
varip int passes = 0
if barstate.isrealtime
    passes += 1
    if bar_index % 2 == 0 and strategy.position_size == 0
        strategy.entry("L", strategy.long, qty=1)
    if bar_index % 2 == 1 and strategy.position_size > 0
        strategy.close("L", immediately=IMMEDIATE)
    if timenow % 10 == 9
        runtime.error("rejected event")
plot(passes)
plot(strategy.position_size)
plot(strategy.closedtrades)
plot(timenow)
plot(barstate.isnew ? 1 : 0)
plot(barstate.isconfirmed ? 1 : 0)
plot(strategy.initial_capital)
"""


def bar(index):
    price = 100 + index
    return dict(time=index * 60_000, open=price, high=price, low=price, close=price, volume=1)


def observations(join_midbar):
    for index in range(2, 10):
        current = bar(index)
        price = current["open"]
        joined = index == 2 and join_midbar
        start = (1, 4, -2) if joined else (0, 0, 0)
        # Include a repeated price, both single-sided expansions and a
        # two-sided expansion. The high and low are cumulative.
        path = [start, (2, 4, 0), (2, 4, 0), (-2, 0, -3), (0, 5, -4), (1, 0, 0)]
        for i, (close, high, low) in enumerate(path):
            current = dict(current, close=price + close, high=max(current["high"], price + high),
                           low=min(current["low"], price + low), volume=10 + i)
            yield dict(kind="confirmed" if i == 5 else "forming", bar=current,
                       openingUpdate=i == 0 and not joined,
                       executionTime=current["time"] + 10_000 * (i + 1))
    yield dict(kind="confirmed", bar=bar(10), executionTime=660_000, openingUpdate=False)


def expected(events, properties, immediate):
    """Ledger for one unit, no fees, no pyramiding and at most one pending order."""
    size = closed = passes = 0
    pending = previous = None
    settled_after_pass = False
    prices = []
    visible = [0, 0, 0, 120_000, 1, 1, properties["initialCapital"]]
    for event in events:
        row = event["bar"]
        confirmed = event["kind"] == "confirmed"
        filled = pending is not None
        if filled:
            price = row["close"]
            if previous and previous["time"] == row["time"]:
                higher = row["high"] > previous["high"]
                lower = row["low"] < previous["low"]
                if higher != lower:
                    price = row["high"] if higher else row["low"]
            prices.append(price)
            size, pending = pending, None
            closed += int(size == 0)
        previous = row
        callback = properties["calcOnOrderFills"] and (filled or settled_after_pass)
        run = confirmed or properties["calcOnEveryTick"] or callback
        settled_after_pass = False
        if run:
            passes += 1
            visible = [passes, size, closed, event["executionTime"], int(event["openingUpdate"]),
                       int(confirmed), properties["initialCapital"]]
            target = int((row["time"] // 60_000) % 2 == 0)
            if target != size:
                if (target == 0 and immediate) or (confirmed and properties["processOrdersOnClose"]):
                    prices.append(row["close"])
                    size = target
                    closed += int(size == 0)
                    settled_after_pass = True
                else:
                    pending = target
        yield dict(visible=visible, prices=prices.copy(), size=size, closed=closed,
                   retry=run and (confirmed or filled))


def cases():
    for ticks, fills, settle, immediate, midbar, capital in itertools.product([False, True], repeat=6):
        properties = dict(initialCapital=100_000 if capital else 25_000, calcOnEveryTick=ticks,
                          calcOnOrderFills=fills, processOrdersOnClose=settle)
        events = list(observations(midbar))
        yield dict(source=SOURCE.replace("IMMEDIATE", str(immediate).lower()), properties=properties,
                   history=[bar(0), bar(1)], clocks=[60_000, 120_000], events=events,
                   expected=list(expected(events, properties, immediate)))


def check(result, reference):
    broker = result["strategy"]
    assert [p["values"][-1] for p in result["plots"]] == reference["visible"]
    assert [o["price"] for o in broker["orders"]] == reference["prices"]
    assert len(broker["trades"]) == reference["closed"]
    assert (broker["position"][-1]["size"] if broker["position"] else 0) == reference["size"]


def replay(case):
    settings = case["properties"]
    session = pine_compat.compile_script(case["source"]).with_strategy_properties(
        initial_capital=settings["initialCapital"], calc_on_every_tick=settings["calcOnEveryTick"],
        calc_on_order_fills=settings["calcOnOrderFills"],
        process_orders_on_close=settings["processOrdersOnClose"],
    ).realtime_session()
    first = case["events"][0]
    snapshot = session.seed_open(
        [*case["history"], first["bar"]], opening_update=first["openingUpdate"],
        execution_times=[*case["clocks"], first["executionTime"]],
    )
    replica = session.replica()
    check(snapshot, case["expected"][0])
    for i, event in enumerate(case["events"][1:], 1):
        apply = session.apply_forming if event["kind"] == "forming" else session.apply_confirmed
        reference = case["expected"][i]
        now = event["executionTime"]
        opening = event["openingUpdate"]
        if reference["retry"]:
            try:
                apply(event["bar"], execution_time=now - 1, opening_update=opening)
            except ValueError as error:
                assert "rejected event" in str(error)
            else:
                raise AssertionError("the intentional script error was missed")
            assert session.revision == i and session.result() == snapshot
        replica.apply(apply(event["bar"], execution_time=now, opening_update=opening))
        snapshot = session.result()
        assert session.revision == i + 1 and replica.result() == snapshot
        check(snapshot, reference)
    assert session.confirmed_bars == 11 and session.confirmed_result() == snapshot


def replay_cli(binary, case):
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        with (work / "history.csv").open("w", newline="", encoding="utf-8") as stream:
            out = csv.DictWriter(stream, fieldnames=list(case["history"][0]))
            out.writeheader()
            out.writerows(case["history"])
        (work / "clocks.txt").write_text("\n".join(map(str, case["clocks"])), encoding="utf-8")
        (work / "trade.pine").write_text(case["source"], encoding="utf-8")
        (work / "props.json").write_text(json.dumps(case["properties"]), encoding="utf-8")
        trace = dict(schemaVersion=1, updates=case["events"])
        (work / "events.json").write_text(json.dumps(trace), encoding="utf-8")
        output = subprocess.check_output([
            binary, "run-realtime-updates", "trade.pine", "--bars", "history.csv",
            "--execution-times", "clocks.txt", "--updates", "events.json",
            "--strategy-properties", "props.json",
        ], cwd=work)
        check(json.loads(output), case["expected"][-1])


def main():
    if not __debug__:
        raise SystemExit("Run this example with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, help="path to the pine-compat executable")
    parser.add_argument("--wasm", type=Path, help="path to the generated pine_wasm.js")
    args = parser.parse_args()
    matrix = list(cases())
    for case in matrix:
        replay(case)
        if args.cli:
            replay_cli(args.cli.resolve(), case)
    if args.wasm:
        runner = Path(__file__).with_suffix(".cjs")
        subprocess.run(["node", runner, args.wasm.resolve()], input=json.dumps(matrix).encode(), check=True)
    events = sum(len(case["events"]) for case in matrix)
    retries = sum(row["retry"] for case in matrix for row in case["expected"])
    assert (len(matrix), events, retries) == (64, 3136, 832)
    print(f"Python passed {len(matrix)} cases, {events} updates and {retries} failed attempts followed by retries")
    if args.cli:
        print("CLI matched all 64 final states")


if __name__ == "__main__":
    main()
