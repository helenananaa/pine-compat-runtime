import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import compare_native_daily_cohort as cohort


class NativeDailyCohortTest(unittest.TestCase):
    def test_export_precision(self):
        for amount, expected in [
            (-3231687.137645563, -3231687.2),
            (0.005, 0.01),
            (-0.005, -0.005),
            (-0.015, -0.01),
            (-0.035, -0.04),
            (0.000125, 0.000125),
        ]:
            with self.subTest(amount=amount):
                self.assertEqual(cohort.displayed_usd(amount), expected)
        for value in [float("nan"), float("inf"), 1e100]:
            with self.assertRaises(ValueError):
                cohort.displayed_usd(value)

    def test_cumulative_uses_unrounded_profit(self):
        trades = [{"profit": 0.006}, {"profit": 0.006}]
        result = cohort.compare_amounts([(0.01, 0.01), (0.01, 0.01)], trades)
        self.assertEqual(result[:2], [0, 0])
        self.assertAlmostEqual(result[2], 0.004)
        self.assertAlmostEqual(result[3], 0.004)
        self.assertEqual(cohort.compare_amounts([(0, 0), (0.01, 0)], trades)[:2], [1, 2])
        self.assertEqual(cohort.compare_amounts([], []), [0, 0, 0, 0])
        with self.assertRaises(ValueError):
            cohort.compare_amounts([], trades)

    def test_cutoff_and_misaligned_amounts(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            source = folder / "sample.txt"
            source.write_bytes(b"sample")
            export = folder / "sample-native.csv"
            export.write_text(
                "Trade number,Type,Date and time,Signal,Size (qty),Price USD,Net PnL USD,Cumulative PnL USD\n"
                "1,Exit long,2026-12-11,X,1,102,2,2\n"
                "1,Entry long,2026-12-10,L,1,100,2,2\n"
                "2,Exit short,2026-12-12,X,2,98,4,6\n"
                "2,Entry short,2026-12-11,S,2,100,4,6\n", encoding="utf-8"
            )
            row = dict(case="sample", normalized_sha256=cohort.sha256(source.read_bytes()).hexdigest(),
                       export_sha256=cohort.sha256(export.read_bytes()).hexdigest())
            expected = [("2026-12-10", "2026-12-11", 100, 102, 1)]
            self.assertEqual(cohort.native(export), (expected, -2))
            self.assertEqual(cohort.native(export, amounts=True), (expected, -2, [(2, 2)]))
            output = json.dumps(dict(strategy=dict(trades=[], position=[], diagnostics=[])))
            with patch.object(cohort.subprocess, "check_output", return_value=output):
                args = ("binary", "bars", folder, row)
                self.assertEqual(cohort.compare(*args), ["sample", 1, 0, 0, 0, 2, 0])
                self.assertEqual(cohort.compare(*args, amounts=True)[-4:], [""] * 4)
                export.write_bytes(b"changed")
                with self.assertRaises(ValueError):
                    cohort.compare(*args)
