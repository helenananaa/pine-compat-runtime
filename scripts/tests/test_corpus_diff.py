from __future__ import annotations

import gzip
import json
import os
from pathlib import Path
from unittest.mock import patch
import shutil
import sys
import tempfile
import textwrap
import unittest


SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))

import corpus_diff  # noqa: E402


FAKE_CLI = textwrap.dedent('''\
    #!/usr/bin/env python3
    import json, sys, time
    VARIANT = "{variant}"
    args = sys.argv[1:]
    if args == ["--version"]:
        print("pine-compat fake-" + VARIANT)
        sys.exit(0)
    source = open(args[1], encoding="utf-8").read()
    if args[0] == "analyze":
        rejected = "REJECT" in source
        print(json.dumps({{"executable": not rejected,
                          "scriptMode": "library" if "LIBRARY" in source else "strategy",
                          "languageVersion": 5,
                          "diagnostics": [{{"code": "E_TEST", "severity": "error"}}] if rejected else []}}))
        sys.exit(0)
    after = VARIANT == "after"
    if after and "FAILS" in source:
        sys.stderr.write("runtime failed: boom\\n")
        sys.exit(1)
    if after and "SLOW" in source:
        time.sleep(0.6)
    trades = [{{"entry": 1, "exit": 3 if after and "CHANGES" in source else 2}}]
    last = 3.0000000000001 if after and "DRIFT" in source else 3
    diagnostics = [{{"code": "E_STRATEGY_PRICE", "severity": "warning"}}] if after and "DIAG" in source else []
    print(json.dumps({{"schemaVersion": 9, "plots": [{{"values": [1, 2, last]}}], "alerts": [], "diagnostics": [],
                      "strategy": {{"orders": [{{"id": "L"}}], "trades": trades, "diagnostics": diagnostics}}}}))
''')


def write_run(root: Path, name: str, rows: list, **metadata) -> Path:
    directory = root / name
    directory.mkdir()
    base = {"label": name, "sources": len(rows), "completed_at": "done",
            "cli_version": "fake", "cli_sha256": "0" * 64, "bars_sha256": "b",
            "chart_symbol": "S", "chart_timeframe": "1"}
    corpus_diff.write_json(directory / "metadata.json", {**base, **metadata})
    (directory / corpus_diff.RECEIPTS).write_text(
        "".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
    return directory


def passed_row(source_id: str, wall: float = 0.1, file_sha: str = "f") -> dict:
    return {"id": source_id, "file_sha256": file_sha,
            "analysis": {"tool_status": "completed", "executable": True, "mode": "strategy", "error_codes": []},
            "runtime": {"tool_status": "completed", "exit_code": 0, "stderr": "", "status": "passed",
                        "wall_seconds": wall, "orders": 0, "trades": 0, "plots": 1, "alerts": 0,
                        "sections": {"plots": "p"}}}


class HelperTests(unittest.TestCase):
    def test_sections_split_strategy_fields(self):
        result = corpus_diff.sections({"plots": [1], "strategy": {"orders": [], "trades": [2]}, "x": None})
        self.assertEqual(set(result), {"plots", "strategy.orders", "strategy.trades", "x"})
        self.assertEqual(result["plots"], corpus_diff.value_digest([1]))
        indicator = corpus_diff.sections({"plots": [], "strategy": None})
        self.assertEqual(set(indicator), {"plots", "strategy"})

    def test_first_difference_reports_the_first_leaf(self):
        self.assertIsNone(corpus_diff.first_difference({"a": [1, {"b": 2}]}, {"a": [1, {"b": 2}]}))
        self.assertEqual(corpus_diff.first_difference({"a": [1, {"b": 2}]}, {"a": [1, {"b": 3}]}),
                         ("$.a[1].b", 2, 3))
        self.assertEqual(corpus_diff.first_difference([1, 2], [1, 2, 3]), ("$.length", 2, 3))
        self.assertEqual(corpus_diff.first_difference({"a": 1}, {"b": 1}),
                         ("$.a", 1, corpus_diff.MISSING))
        self.assertIsNone(corpus_diff.first_difference(1, 1.0))
        self.assertEqual(corpus_diff.first_difference(True, 1), ("$", True, 1))
        self.assertIsNone(corpus_diff.first_difference([1.0], [1.0 + 1e-12], tolerance=1e-9))
        self.assertEqual(corpus_diff.first_difference([1.0], [1.0 + 1e-12]), ("$[0]", 1.0, 1.0 + 1e-12))
        self.assertEqual(corpus_diff.first_difference([1e6], [1e6 + 1], tolerance=1e-9), ("$[0]", 1e6, 1e6 + 1))
        stamp = 1_600_000_000_000
        self.assertEqual(corpus_diff.first_difference(stamp, stamp + 1, tolerance=1e-9),
                         ("$", stamp, stamp + 1))

    def test_incomplete_or_changed_inputs_cannot_pass_a_gate(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            before = write_run(root, "before", [passed_row("a")])
            for name, rows in (("removed", []), ("added", [passed_row("a"), passed_row("b")]),
                               ("changed", [passed_row("a", file_sha="x")])):
                after = write_run(root, name, rows)
                self.assertEqual(corpus_diff.main(["compare", str(before), str(after), "--fail-on-regression"]), 1)
            for path in (write_run(root, "interrupted", [], completed_at=None),
                         write_run(root, "truncated", [], sources=1),
                         write_run(root, "duplicate", [passed_row("a"), passed_row("a")])):
                with self.assertRaises(ValueError):
                    corpus_diff.load_run(path)

    def test_retiming_is_explicit_and_checks_the_recorded_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "a.pine"
            source.write_bytes(b"fixture")
            digest = corpus_diff.file_digest(source)
            before, after = [
                write_run(root, name, [passed_row("a", wall, digest)], sources_dir=str(root),
                          cli="fake", cli_sha256=digest, bars_sha256=digest)
                for name, wall in (("before", .1), ("after", 1.0))
            ]
            for directory in (before, after):
                for file in ("fake", "bars.csv"):
                    shutil.copyfile(source, directory / file)
            with patch.object(corpus_diff, "best_wall", return_value=.1) as timer:
                self.assertEqual(len(corpus_diff.compare_runs(before, after)["slowdowns"]), 1)
                timer.assert_not_called()
                self.assertFalse(corpus_diff.compare_runs(before, after, recheck_repeats=1)["slowdowns"])
                self.assertEqual(timer.call_count, 2)
                for file in (source, before / "fake", before / "bars.csv"):
                    file.write_bytes(b"different")
                    report = corpus_diff.compare_runs(before, after, recheck_repeats=1)
                    self.assertIsNone(report["slowdowns"][0]["recheck"])
                    file.write_bytes(b"fixture")
                self.assertEqual(timer.call_count, 2)

    def test_float_noise_does_not_hide_a_new_diagnostic(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs = []
            for i, name in enumerate(("before", "after")):
                obj = {"plots": [1.0 + i * 1e-12], "diagnostics": [{"code": "W_NEW"}] if i else []}
                row = passed_row("a")
                row["runtime"].update(sections=corpus_diff.sections(obj),
                                      diagnostic_codes=["W_NEW"] if i else [])
                directory = write_run(Path(tmp), name, [row])
                (directory / "outputs").mkdir()
                with gzip.open(directory / "outputs/a.json.gz", "wt", encoding="utf-8") as handle:
                    json.dump(obj, handle)
                runs.append(directory)
            report = corpus_diff.compare_runs(*runs)
            self.assertEqual(report["numeric_only_changes"], [])
            self.assertEqual(report["output_changes"], [])
            self.assertEqual(report["diagnostics_only_changes"][0]["diagnostic_codes"]["after"], ["W_NEW"])

    def test_compare_flags_inputs_sources_and_slowdowns(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            before = write_run(root, "before", [passed_row("a", 0.1), passed_row("b"), passed_row("c")])
            after = write_run(root, "after", [passed_row("a", 0.5), passed_row("b", file_sha="g"),
                                               passed_row("d")], bars_sha256="other")
            report = corpus_diff.compare_runs(before, after)
            self.assertEqual(report["configuration_mismatches"], ["bars_sha256"])
            self.assertEqual(report["sources"]["changed_content"], ["b"])
            self.assertEqual(report["sources"]["only_before"], ["c"])
            self.assertEqual(report["sources"]["only_after"], ["d"])
            self.assertEqual(report["sources"]["compared"], 1)
            self.assertEqual([s["id"] for s in report["slowdowns"]], ["a"])
            self.assertEqual(corpus_diff.main(["compare", str(before), str(after), "--fail-on-regression"]), 1)


@unittest.skipIf(os.name == "nt", "the fake CLI is a POSIX script")
class EndToEndTests(unittest.TestCase):
    def run_variant(self, root: Path, variant: str) -> Path:
        cli = root / f"fake-{variant}"
        cli.write_text(FAKE_CLI.format(variant=variant), encoding="utf-8")
        cli.chmod(0o755)
        out = root / f"run-{variant}"
        code = corpus_diff.main(["run", "--sources", str(root / "sources"), "--bars", str(root / "bars.csv"),
                                 "--cli", str(cli), "--out", str(out), "--label", variant, "--workers", "2"])
        self.assertEqual(code, 0)
        return out

    def test_run_and_compare(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            sources = root / "sources"
            sources.mkdir()
            for name, text in {"same": "plot", "changes": "CHANGES", "diag": "DIAG", "fails": "FAILS",
                               "reject": "REJECT", "lib": "LIBRARY", "drift": "DRIFT", "slow": "SLOW"}.items():
                (sources / f"{name}.pine").write_text(text, encoding="utf-8")
            (root / "bars.csv").write_text("time,open,high,low,close,volume\n", encoding="utf-8")
            before = self.run_variant(root, "before")
            after = self.run_variant(root, "after")

            summary = json.loads((before / "summary.json").read_text(encoding="utf-8"))
            self.assertEqual(summary["status_counts"],
                             {"analysis_rejected": 1, "not_run": 1, "runtime_passed": 6})
            self.assertEqual(summary["first_error_counts"], {"E_TEST": 1})
            with gzip.open(before / "outputs" / "same.json.gz", "rb") as handle:
                self.assertEqual(json.loads(handle.read())["schemaVersion"], 9)
            self.assertEqual(json.loads((after / "metadata.json").read_text())["cli_version"],
                             "pine-compat fake-after")

            report = corpus_diff.compare_runs(before, after, recheck_repeats=3)
            self.assertEqual(report["transitions"], {"runtime_passed -> runtime_rejected_other": 1})
            self.assertEqual(report["regressions"]["runtime_pass_lost"], ["fails"])
            self.assertEqual(report["regressions"]["newly_rejected"], [])
            [change] = report["output_changes"]
            self.assertEqual(change["id"], "changes")
            self.assertEqual(change["sections"], ["strategy.trades"])
            self.assertEqual(change["first_difference"],
                             {"path": "$.strategy.trades[0].exit", "before": "2", "after": "3"})
            self.assertEqual([e["id"] for e in report["numeric_only_changes"]], ["drift"])
            exact = corpus_diff.compare_runs(before, after, tolerance=0, recheck_repeats=0)
            self.assertEqual([e["id"] for e in exact["output_changes"]], ["changes", "drift"])
            self.assertEqual([e["id"] for e in report["slowdowns"]], ["slow"])
            self.assertGreaterEqual(report["slowdowns"][0]["recheck"]["after_seconds"], 0.6)
            [diag] = report["diagnostics_only_changes"]
            self.assertEqual(diag["diagnostic_codes"], {"before": [], "after": ["E_STRATEGY_PRICE"]})

            inflated = root / "run-inflated"
            shutil.copytree(before, inflated)
            rows = [json.loads(line) for line in (inflated / corpus_diff.RECEIPTS).read_text().splitlines()]
            for row in rows:
                if row["id"] == "same":
                    row["runtime"]["wall_seconds"] = 5.0
            (inflated / corpus_diff.RECEIPTS).write_text("".join(json.dumps(r) + "\n" for r in rows))
            noisy = corpus_diff.compare_runs(before, inflated, recheck_repeats=3)
            self.assertEqual(noisy["slowdown_candidates"], 1)
            self.assertEqual(noisy["slowdowns"], [])
            self.assertEqual(len(corpus_diff.compare_runs(before, inflated, recheck_repeats=0)["slowdowns"]), 1)

            ignored = corpus_diff.compare_runs(before, after, ignore=["strategy.trades"], recheck_repeats=0)
            self.assertEqual(ignored["output_changes"], [])

            markdown = root / "report.md"
            code = corpus_diff.main(["compare", str(before), str(after), "--markdown", str(markdown),
                                     "--json", str(root / "report.json"), "--fail-on-regression"])
            self.assertEqual(code, 1)
            text = markdown.read_text(encoding="utf-8")
            self.assertIn("runtime_pass_lost: 1 (fails)", text)
            self.assertIn("`$.strategy.trades[0].exit`: 2 → 3", text)
            self.assertIn("Numeric changes within the float tolerance: 1.", text)
            self.assertEqual(corpus_diff.main(["compare", str(before), str(before), "--fail-on-regression"]), 0)


if __name__ == "__main__":
    unittest.main()
