"""Replay the frozen 2026-12-12 ETHUSD comparison using local, unpublished inputs."""

import argparse
from collections import Counter
import csv
from datetime import datetime, timezone
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import subprocess
import sys


MANIFEST = Path(__file__).resolve().parents[1] / "docs/native_strategy_cohort_20261212.csv"
HIGH_DELTA = MANIFEST.with_name("native_high_delta_20261212.csv")
BARS_HASH = "685ce93fdb46a55973b41987b676f3864ce30a098a23addae166e71f7851f7f9"
OBSERVED_BARS_HASH = "4fdaf293e5ea5acb6cb6504597092fcb50e9c5a560254ecb24cbe6f9c9722310"


def checked(path, expected):
    if sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"Unexpected SHA-256 for {path}")
    return path


def fill(start, end, entry, exit_price, qty):
    return (start, end, round(entry, 8), round(exit_price, 8), round(qty, 8))


def native(path, *, amounts=False):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    trades = []
    profits = []
    position = 0.0
    for x, e in zip(rows[::2], rows[1::2], strict=True):
        side = {"Entry long": 1, "Entry short": -1}[e["Type"]]
        if x["Trade number"] != e["Trade number"] or x["Type"] != e["Type"].replace("Entry", "Exit"):
            raise ValueError(f"Unpaired trade in {path}")
        qty = float(e["Size (qty)"]) * side
        if e["Date and time"] > "2026-12-11":
            continue
        if x["Signal"] == "Open" or x["Date and time"] > "2026-12-11":
            position += qty
            continue
        trades.append(fill(e["Date and time"], x["Date and time"],
                           float(e["Price USD"]), float(x["Price USD"]), qty))
        if amounts:
            profits.append((float(x["Net PnL USD"]), float(x["Cumulative PnL USD"])))
    return (trades, position, profits) if amounts else (trades, position)


def displayed_usd(amount):
    """Empirical USD export model for these cohorts only. Keep ledger values intact."""
    def single(value):
        try:
            return struct.unpack("!f", struct.pack("!f", value))[0]
        except OverflowError:
            return math.copysign(math.inf, value)

    value = single(amount)
    if not math.isfinite(value):
        raise ValueError(f"Amount outside the observed export range: {amount}")
    # Find the shortest decimal precision that round-trips to the same binary32.
    for digits in range(1, 10):
        compact = float(format(value, f".{digits}g"))
        if single(compact) == value:
            # Observed exports retain a sub-cent value if rounding would erase it.
            return math.floor(compact * 100 + 0.5) / 100 or compact
    raise ValueError(f"Cannot represent amount: {amount}")


def compare_amounts(profits, trades):
    total = 0.0
    mismatches = [0, 0]
    raw_max = [0.0, 0.0]
    for expected, trade in zip(profits, trades, strict=True):
        total += trade["profit"]
        for i, value in enumerate((trade["profit"], total)):
            if not math.isfinite(expected[i]):
                raise ValueError("Non-finite native amount")
            mismatches[i] += abs(displayed_usd(value) - expected[i]) > 1e-7
            raw_max[i] = max(raw_max[i], abs(value - expected[i]))
    return mismatches + raw_max


def day(ms):
    return datetime.fromtimestamp(ms / 1000, timezone.utc).date().isoformat()


def compare(exe, bars, folder, row, *, amounts=False):
    case = row["case"]
    source = checked(folder / f"{case}.txt", row["normalized_sha256"])
    reference, size, *extra = native(
        checked(folder / f"{case}-native.csv", row["export_sha256"]), amounts=amounts
    )
    output = subprocess.check_output([
        exe, "run", source, "--bars", bars, "--chart-symbol", "COINBASE:ETHUSD",
        "--chart-currency", "USD", "--chart-timeframe", "1D", "--chart-price-grid", "1/100",
        "--chart-quantity-precision", "4", "--chart-point-value", "1",
    ], timeout=240)
    strategy = json.loads(output)["strategy"]
    actual = [
        fill(day(t["entryTime"]), day(t["exitTime"]), t["entryPrice"], t["exitPrice"], t["qty"])
        for t in strategy["trades"]
    ]
    prefix = next((i for i, (a, b) in enumerate(zip(reference, actual)) if a != b),
                  min(len(reference), len(actual)))
    overlap = (Counter(reference) & Counter(actual)).total()
    local_size = strategy["position"][-1]["size"] if strategy["position"] else 0
    result = [case, len(reference), len(actual), overlap, prefix, round(local_size - size, 8),
              len(strategy["diagnostics"])]
    if amounts:
        if prefix == len(reference) == len(actual):
            result.extend(compare_amounts(extra[0], strategy["trades"]))
        else:
            result.extend([""] * 4)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--high-delta", action="store_true", help="Use the 15-case #45 manifest.")
    parser.add_argument("--amounts", action="store_true",
                        help="Check USD export precision for fully aligned closed trades.")
    parser.add_argument(
        "--observed-bars", type=Path,
        help="Use the hash-verified Pine OHLC observations from #44 instead of the frozen chart CSV.",
    )
    args = parser.parse_args()
    if args.high_delta and not args.observed_bars:
        parser.error("--high-delta requires --observed-bars")
    bars = (checked(args.observed_bars, OBSERVED_BARS_HASH) if args.observed_bars
            else checked(args.folder / "daily.csv", BARS_HASH))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    columns = ["case", "native", "local", "matching", "prefix", "size_delta", "diagnostics"]
    if args.amounts:
        columns.extend(["net_mismatches", "cumulative_mismatches", "max_raw_net", "max_raw_cumulative"])
    writer.writerow(columns)
    manifest = HIGH_DELTA if args.high_delta else MANIFEST
    with manifest.open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream):
            writer.writerow(compare(args.binary.resolve(), bars, args.folder, row, amounts=args.amounts))


if __name__ == "__main__":
    main()
