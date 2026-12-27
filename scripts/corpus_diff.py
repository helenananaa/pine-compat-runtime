"""Run a local Pine source corpus with one CLI build, or compare two such runs.

`run` analyzes every `*.pine` file in a source directory, executes the
executable non-library scripts over fixed bars, and writes receipts plus
gzip-compressed full outputs into a new directory. The CLI and bars are copied
into that directory, so a run stays reproducible after the build tree changes.

`compare` reads two run directories and reports status transitions, first-error
changes, output sections that changed (with the first differing JSON path),
and slowdowns. Statuses reuse the saved-library retest categories.

The corpus stays local; no third-party Pine enters the repository. A run is a
default-input smoke workload over the supplied bars, not a Pine equivalence or
profitability claim.
"""

from __future__ import annotations

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import gzip
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import time

from retest_saved_strategy_library import category

RECEIPTS = "receipts.jsonl"
OUTPUTS = "outputs"
DIAGNOSTIC_SECTIONS = frozenset({"diagnostics", "strategy.diagnostics"})
TOOL_FAILURES = frozenset({"timeout", "invalid_output", "analysis_timeout", "analysis_invalid_output"})
COUNT_FIELDS = ("orders", "trades", "plots", "alerts")
MISSING = "<missing>"


def file_digest(path: Path) -> str:
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def value_digest(value) -> str:
    text = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:16]


def write_json(path: Path, value) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def sections(output: dict) -> dict:
    """Digest each top-level output field; strategy fields are split one level."""
    result = {}
    for key, value in output.items():
        if key == "strategy" and isinstance(value, dict):
            for sub, item in value.items():
                result[f"strategy.{sub}"] = value_digest(item)
        else:
            result[key] = value_digest(value)
    return result


def section_value(output: dict, section: str):
    if section.startswith("strategy."):
        strategy = output.get("strategy")
        return (strategy or {}).get(section.split(".", 1)[1], MISSING)
    return output.get(section, MISSING)


def is_number(value) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def first_difference(before, after, path: str = "$", tolerance: float = 0.0):
    """Return (path, before, after) for the first differing leaf, or None.

    Integer pairs, including millisecond timestamps, compare exactly. For
    floating values use relative tolerance (absolute below 1).
    """
    if is_number(before) and is_number(after):
        if before == after:
            return None
        if isinstance(before, int) and isinstance(after, int):
            return path, before, after
        if abs(before - after) <= tolerance * max(1.0, abs(before), abs(after)):
            return None
        return path, before, after
    if type(before) is not type(after):
        return path, before, after
    if isinstance(before, dict):
        for key in sorted(set(before) | set(after)):
            if key not in before or key not in after:
                return f"{path}.{key}", before.get(key, MISSING), after.get(key, MISSING)
            found = first_difference(before[key], after[key], f"{path}.{key}", tolerance)
            if found:
                return found
        return None
    if isinstance(before, list):
        for index, (left, right) in enumerate(zip(before, after)):
            found = first_difference(left, right, f"{path}[{index}]", tolerance)
            if found:
                return found
        if len(before) != len(after):
            return f"{path}.length", len(before), len(after)
        return None
    return None if before == after else (path, before, after)


def error_codes(diagnostics) -> list:
    return [d.get("code", "") for d in diagnostics if str(d.get("severity", "")).lower() == "error"]


def invoke(cli: Path, arguments: list, timeout: float):
    start = time.perf_counter()
    try:
        done = subprocess.run([str(cli), *arguments], capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return ({"tool_status": "timeout", "timeout_seconds": timeout,
                 "wall_seconds": round(time.perf_counter() - start, 4)}, {}, b"")
    result = {"tool_status": "completed", "exit_code": done.returncode,
              "stderr": done.stderr.decode("utf-8", errors="replace")[:2000],
              "wall_seconds": round(time.perf_counter() - start, 4),
              "stdout_sha256": hashlib.sha256(done.stdout).hexdigest(),
              "stdout_bytes": len(done.stdout)}
    try:
        output = json.loads(done.stdout)
        if not isinstance(output, dict):
            raise ValueError("output is not an object")
    except (ValueError, UnicodeDecodeError):
        result["tool_status"] = "invalid_output"
        output = {}
    return result, output, done.stdout


def percentile(values: list, fraction: float):
    if not values:
        return None
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(fraction * len(ordered)))]


def summarize(rows: list) -> dict:
    walls = [r["runtime"]["wall_seconds"] for r in rows if "wall_seconds" in r.get("runtime", {})]
    first_errors = Counter(r["analysis"]["error_codes"][0] for r in rows
                           if category(r) == "analysis_rejected" and r["analysis"].get("error_codes"))
    return {"sources": len(rows),
            "status_counts": dict(sorted(Counter(category(r) for r in rows).items())),
            "compile_accepted": sum(bool(r["analysis"].get("executable")) for r in rows),
            "tool_failures": sum(category(r) in TOOL_FAILURES for r in rows),
            "first_error_counts": dict(first_errors.most_common(40)),
            "runtime_wall_seconds": {"total": round(sum(walls), 3),
                                     "median": percentile(walls, 0.5),
                                     "p95": percentile(walls, 0.95),
                                     "max": max(walls, default=None)}}


def command_run(args) -> int:
    sources = sorted(args.sources.glob("*.pine"))[: args.limit or None]
    if not sources:
        raise SystemExit(f"no *.pine files in {args.sources}")
    if len({p.stem for p in sources}) != len(sources):
        raise SystemExit("source file stems must be unique")
    args.out.mkdir(parents=True, exist_ok=False)
    (args.out / OUTPUTS).mkdir()
    cli = args.out / args.cli.name
    shutil.copy2(args.cli, cli)
    bars = args.out / "bars.csv"
    shutil.copyfile(args.bars, bars)
    cli_sha = file_digest(cli)
    metadata = {"tool": "corpus_diff", "label": args.label,
                "started_at": datetime.now(timezone.utc).isoformat(),
                "cli": cli.name, "cli_sha256": cli_sha,
                "cli_version": subprocess.check_output([str(cli), "--version"], text=True).strip(),
                "bars_sha256": file_digest(bars), "chart_symbol": args.chart_symbol,
                "chart_timeframe": args.chart_timeframe, "sources_dir": str(args.sources.resolve()),
                "sources": len(sources), "workers": args.workers,
                "analysis_timeout_seconds": args.analysis_timeout,
                "runtime_timeout_seconds": args.runtime_timeout,
                "keep_outputs": not args.no_outputs, "tool_sha256": file_digest(Path(__file__)),
                "python": platform.python_version(), "platform": platform.platform()}
    write_json(args.out / "metadata.json", metadata)

    def process(path: Path) -> dict:
        row = {"id": path.stem, "file": path.name, "file_sha256": file_digest(path)}
        analysis, report, _ = invoke(cli, ["analyze", str(path), "--format", "json"], args.analysis_timeout)
        analysis.update(executable=bool(report.get("executable")), mode=report.get("scriptMode"),
                        version=report.get("languageVersion"),
                        error_codes=error_codes(report.get("diagnostics", [])))
        row["analysis"] = analysis
        if analysis["tool_status"] != "completed" or not analysis["executable"] or analysis["mode"] == "library":
            return row
        runtime, output, stdout = invoke(cli, ["run", str(path), "--bars", str(bars),
                                               "--chart-symbol", args.chart_symbol,
                                               "--chart-timeframe", args.chart_timeframe],
                                         args.runtime_timeout)
        strategy = output.get("strategy") or {}
        diagnostics = output.get("diagnostics", []) + strategy.get("diagnostics", [])
        runtime.update({"orders": len(strategy.get("orders", [])), "trades": len(strategy.get("trades", [])),
                        "plots": len(output.get("plots", [])), "alerts": len(output.get("alerts", [])),
                        "error_codes": error_codes(diagnostics),
                        "diagnostic_codes": sorted({d.get("code", "") for d in diagnostics} - {""})})
        completed = runtime["tool_status"] == "completed"
        runtime["status"] = ("passed" if completed and runtime["exit_code"] == 0 and not runtime["error_codes"]
                             else "failed" if completed else runtime["tool_status"])
        if output:
            runtime["sections"] = sections(output)
            if not args.no_outputs:
                with gzip.open(args.out / OUTPUTS / f"{path.stem}.json.gz", "wb") as handle:
                    handle.write(stdout)
        row["runtime"] = runtime
        return row

    rows, start = [], time.perf_counter()
    with ThreadPoolExecutor(max_workers=args.workers) as pool, \
            (args.out / RECEIPTS).open("x", encoding="utf-8") as log:
        for count, row in enumerate(pool.map(process, sources), 1):
            rows.append(row)
            log.write(json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n")
            if count % 500 == 0 or count == len(sources):
                print(json.dumps({"completed": count, "total": len(sources),
                                  "elapsed_seconds": round(time.perf_counter() - start, 1)}), flush=True)
    if file_digest(cli) != cli_sha or file_digest(bars) != metadata["bars_sha256"]:
        raise SystemExit("CLI or bars copy changed during the run")
    metadata["completed_at"] = datetime.now(timezone.utc).isoformat()
    metadata["elapsed_seconds"] = round(time.perf_counter() - start, 1)
    write_json(args.out / "metadata.json", metadata)
    summary = summarize(rows)
    write_json(args.out / "summary.json", summary)
    print(json.dumps({k: summary[k] for k in ("status_counts", "compile_accepted", "tool_failures")}))
    return 0


def load_run(directory: Path):
    metadata = json.loads((directory / "metadata.json").read_text(encoding="utf-8"))
    rows = {}
    with (directory / RECEIPTS).open(encoding="utf-8") as handle:
        for line in handle:
            row = json.loads(line)
            if not row["id"] or Path(row["id"]).name != row["id"] or row["id"] in {".", ".."}:
                raise ValueError(f"invalid source id in {directory}")
            if row["id"] in rows:
                raise ValueError(f"duplicate receipt in {directory}: {row['id']}")
            rows[row["id"]] = row
    if metadata.get("sources") != len(rows) or not metadata.get("completed_at"):
        raise ValueError(f"incomplete run: {directory}")
    return metadata, rows


def load_output(directory: Path, source_id: str):
    path = directory / OUTPUTS / f"{source_id}.json.gz"
    if not path.is_file():
        return None
    with gzip.open(path, "rb") as handle:
        return json.loads(handle.read())


def first_error(row: dict):
    codes = row["analysis"].get("error_codes") or []
    return codes[0] if codes else None


def counts(row: dict) -> dict:
    runtime = row.get("runtime", {})
    return {k: runtime[k] for k in COUNT_FIELDS if k in runtime}


def best_wall(cli: Path, arguments: list, repeats: int, timeout: float):
    walls = []
    for _ in range(repeats):
        result, _, _ = invoke(cli, arguments, timeout)
        if result["tool_status"] != "completed" or result["exit_code"] != 0:
            return None
        walls.append(result["wall_seconds"])
    return min(walls)


def recheck(source: Path, source_sha: str, runs, repeats: int) -> dict | None:
    """Time one source sequentially with each run's own CLI and bars."""
    timings = {}
    if not source.is_file() or file_digest(source) != source_sha:
        return None
    for side, directory, metadata in runs:
        cli = directory / metadata.get("cli", "")
        bars = directory / "bars.csv"
        if (not cli.is_file() or cli.resolve().parent != directory.resolve()
                or file_digest(cli) != metadata["cli_sha256"]
                or not bars.is_file() or file_digest(bars) != metadata["bars_sha256"]):
            return None
        arguments = ["run", str(source), "--bars", str(directory / "bars.csv"),
                     "--chart-symbol", metadata["chart_symbol"], "--chart-timeframe", metadata["chart_timeframe"]]
        timeout = 4 * metadata.get("runtime_timeout_seconds", 8)
        wall = best_wall(cli, arguments, repeats, timeout)
        if wall is None:
            return None
        timings[f"{side}_seconds"] = wall
    return {"repeats": repeats, **timings}


def compare_runs(before_dir: Path, after_dir: Path, *, ignore=(), tolerance=1e-9, details=None,
                 slow_ratio=2.0, slow_min_seconds=0.25, recheck_repeats=0) -> dict:
    before_meta, before = load_run(before_dir)
    after_meta, after = load_run(after_dir)
    ignored = frozenset(ignore)
    mismatched = [k for k in ("bars_sha256", "chart_symbol", "chart_timeframe",
                              "analysis_timeout_seconds", "runtime_timeout_seconds")
                  if before_meta.get(k) != after_meta.get(k)]
    changed_sources = sorted(i for i in set(before) & set(after)
                             if before[i]["file_sha256"] != after[i]["file_sha256"])
    common = sorted(set(before) & set(after) - set(changed_sources))
    transitions, status_changes, first_error_changes = Counter(), [], []
    output_changes, diagnostics_only, slowdowns = [], [], []
    for source_id in common:
        old, new = before[source_id], after[source_id]
        old_status, new_status = category(old), category(new)
        if old_status != new_status:
            transitions[f"{old_status} -> {new_status}"] += 1
            status_changes.append({"id": source_id, "before": old_status, "after": new_status,
                                   "before_first_error": first_error(old), "after_first_error": first_error(new),
                                   "after_stderr": new.get("runtime", {}).get("stderr", "").strip()[:200]})
        elif old_status == "analysis_rejected" and first_error(old) != first_error(new):
            first_error_changes.append({"id": source_id, "before": first_error(old), "after": first_error(new)})
        old_sections = old.get("runtime", {}).get("sections")
        new_sections = new.get("runtime", {}).get("sections")
        if old_sections is not None and new_sections is not None:
            changed = sorted(k for k in set(old_sections) | set(new_sections)
                             if old_sections.get(k) != new_sections.get(k) and k not in ignored)
            if changed:
                entry = {"id": source_id, "sections": changed}
                if counts(old) != counts(new):
                    entry["counts"] = {"before": counts(old), "after": counts(new)}
                if all(k in DIAGNOSTIC_SECTIONS for k in changed):
                    entry["diagnostic_codes"] = {"before": old["runtime"].get("diagnostic_codes", []),
                                                 "after": new["runtime"].get("diagnostic_codes", [])}
                    diagnostics_only.append(entry)
                else:
                    output_changes.append(entry)
        old_wall = old.get("runtime", {}).get("wall_seconds")
        new_wall = new.get("runtime", {}).get("wall_seconds")
        if old_wall and new_wall and new_wall > old_wall * slow_ratio and new_wall - old_wall >= slow_min_seconds:
            slowdowns.append({"id": source_id, "before_seconds": old_wall, "after_seconds": new_wall})
    numeric_only = []
    for entry in output_changes[:details]:
        old_output = load_output(before_dir, entry["id"])
        new_output = load_output(after_dir, entry["id"])
        if old_output is None or new_output is None:
            continue
        for section in (k for k in entry["sections"] if k not in DIAGNOSTIC_SECTIONS):
            found = first_difference(section_value(old_output, section), section_value(new_output, section),
                                     f"$.{section}", tolerance)
            if found:
                entry["first_difference"] = {"path": found[0], "before": clip(found[1]),
                                             "after": clip(found[2])}
                break
        else:
            if DIAGNOSTIC_SECTIONS.intersection(entry["sections"]):
                entry["diagnostic_codes"] = {"before": before[entry["id"]]["runtime"].get("diagnostic_codes", []),
                                             "after": after[entry["id"]]["runtime"].get("diagnostic_codes", [])}
                diagnostics_only.append(entry)
            else:
                numeric_only.append(entry)
    classified = {entry["id"] for entry in numeric_only + diagnostics_only}
    output_changes = [entry for entry in output_changes if entry["id"] not in classified]
    candidates, slowdowns = slowdowns, []
    runs = (("before", before_dir, before_meta), ("after", after_dir, after_meta))
    for entry in candidates:
        if recheck_repeats > 0:
            source = Path(after_meta.get("sources_dir", "")) / (entry["id"] + ".pine")
            entry["recheck"] = recheck(source, after[entry["id"]]["file_sha256"], runs, recheck_repeats)
            timed = entry["recheck"]
            if timed and not (timed["after_seconds"] > timed["before_seconds"] * slow_ratio
                              and timed["after_seconds"] - timed["before_seconds"] >= slow_min_seconds):
                continue
        slowdowns.append(entry)
    regressions = {
        "newly_rejected": [c["id"] for c in status_changes if c["before"] != "analysis_rejected"
                           and c["after"] == "analysis_rejected"],
        "runtime_pass_lost": [c["id"] for c in status_changes if c["before"] == "runtime_passed"],
        "new_tool_failures": [c["id"] for c in status_changes if c["after"] in TOOL_FAILURES],
    }
    slowdowns.sort(key=lambda s: s["after_seconds"] / s["before_seconds"], reverse=True)
    return {"before": describe(before_dir, before_meta, before), "after": describe(after_dir, after_meta, after),
            "configuration_mismatches": mismatched,
            "sources": {"compared": len(common), "changed_content": changed_sources,
                        "only_before": sorted(set(before) - set(after)),
                        "only_after": sorted(set(after) - set(before))},
            "ignored_sections": sorted(ignored), "float_tolerance": tolerance,
            "transitions": dict(transitions.most_common()),
            "regressions": regressions, "status_changes": status_changes,
            "first_error_changes": first_error_changes, "output_changes": output_changes,
            "numeric_only_changes": numeric_only, "diagnostics_only_changes": diagnostics_only,
            "slowdowns": slowdowns, "slowdown_candidates": len(candidates),
            "slowdown_rule": {"ratio": slow_ratio, "min_seconds": slow_min_seconds,
                              "recheck_repeats": recheck_repeats}}


def clip(value, limit: int = 160) -> str:
    text = value if isinstance(value, str) else json.dumps(value, ensure_ascii=False, sort_keys=True)
    return text if len(text) <= limit else text[: limit - 3] + "..."


def describe(directory: Path, metadata: dict, rows: dict) -> dict:
    summary = summarize(list(rows.values()))
    return {"dir": str(directory), "label": metadata.get("label"), "cli_version": metadata.get("cli_version"),
            "cli_sha256": metadata.get("cli_sha256"), **{k: summary[k] for k in
            ("sources", "status_counts", "compile_accepted", "tool_failures", "runtime_wall_seconds")}}


def markdown(report: dict, limit: int = 100) -> str:
    before, after = report["before"], report["after"]
    lines = ["# Corpus diff", "",
             f"- Before: {before['label'] or before['dir']} ({before['cli_version']}, CLI `{before['cli_sha256'][:12]}`)",
             f"- After: {after['label'] or after['dir']} ({after['cli_version']}, CLI `{after['cli_sha256'][:12]}`)",
             f"- Compared sources: {report['sources']['compared']}; changed source text: "
             f"{len(report['sources']['changed_content'])}; ignored sections: "
             f"{', '.join(report['ignored_sections']) or 'none'}; float tolerance: {report['float_tolerance']}"]
    if report["configuration_mismatches"]:
        lines.append(f"- **Configuration differs:** {', '.join(report['configuration_mismatches'])}")
    for key in ("only_before", "only_after"):
        if report["sources"][key]:
            lines.append(f"- {key}: {len(report['sources'][key])}")
    lines += ["", "| Status | Before | After |", "| --- | ---: | ---: |"]
    for status in sorted(set(before["status_counts"]) | set(after["status_counts"])):
        lines.append(f"| {status} | {before['status_counts'].get(status, 0)} | {after['status_counts'].get(status, 0)} |")
    lines.append(f"| compile accepted | {before['compile_accepted']} | {after['compile_accepted']} |")
    lines.append(f"| runtime wall total (s) | {before['runtime_wall_seconds']['total']} | "
                 f"{after['runtime_wall_seconds']['total']} |")
    regressions = report["regressions"]
    lines += ["", "## Regressions", ""]
    for name, ids in regressions.items():
        lines.append(f"- {name}: {len(ids)}" + (f" ({', '.join(i[:12] for i in ids[:20])})" if ids else ""))
    if report["transitions"]:
        lines += ["", "## Status transitions", "", "| Transition | Sources |", "| --- | ---: |"]
        lines += [f"| {name} | {count} |" for name, count in report["transitions"].items()]
    lines += ["", f"## Output changes: {len(report['output_changes'])}", "",
              f"Numeric changes within the float tolerance: {len(report['numeric_only_changes'])}. "
              f"Diagnostics-only changes: {len(report['diagnostics_only_changes'])}. "
              f"First-error changes among rejected sources: {len(report['first_error_changes'])}.", ""]
    if report["output_changes"]:
        lines += ["| Source | Sections | First difference |", "| --- | --- | --- |"]
        for entry in report["output_changes"][:limit]:
            diff = entry.get("first_difference")
            text = f"`{diff['path']}`: {diff['before']} → {diff['after']}" if diff else ""
            text = text.replace("|", "/").replace("\n", " ")
            lines.append(f"| {entry['id'][:12]} | {', '.join(entry['sections'])} | {text} |")
        if len(report["output_changes"]) > limit:
            lines.append(f"\n{len(report['output_changes']) - limit} more in the JSON report.")
    rule = report["slowdown_rule"]
    lines += ["", f"## Slowdowns: {len(report['slowdowns'])}", "",
              f"{report['slowdown_candidates']} candidates were slower by {rule['ratio']}x and "
              f"{rule['min_seconds']}s in the runs. Sequential timing repeats requested per CLI: "
              f"{rule['recheck_repeats']} (best time shown when available).", ""]
    for entry in report["slowdowns"][:20]:
        timed = entry.get("recheck") or {}
        old_time = timed.get("before_seconds", entry["before_seconds"])
        new_time = timed.get("after_seconds", entry["after_seconds"])
        note = "" if timed else " (not retimed)"
        lines.append(f"- {entry['id'][:12]}: {old_time}s → {new_time}s{note}")
    return "\n".join(lines) + "\n"


def command_compare(args) -> int:
    report = compare_runs(args.before, args.after, ignore=args.ignore, tolerance=args.float_tolerance,
                          details=args.details, slow_ratio=args.slow_ratio,
                          slow_min_seconds=args.slow_min_seconds, recheck_repeats=args.recheck)
    if args.json:
        write_json(args.json, report)
    if args.markdown:
        args.markdown.write_text(markdown(report), encoding="utf-8")
    regressions = {k: len(v) for k, v in report["regressions"].items()}
    print(json.dumps({"transitions": report["transitions"], "regressions": regressions,
                      "sources": {k: len(v) if isinstance(v, list) else v for k, v in report["sources"].items()},
                      "output_changes": len(report["output_changes"]),
                      "numeric_only_changes": len(report["numeric_only_changes"]),
                      "diagnostics_only_changes": len(report["diagnostics_only_changes"]),
                      "slowdowns": len(report["slowdowns"]),
                      "configuration_mismatches": report["configuration_mismatches"]}, ensure_ascii=False))
    source_changes = any(report["sources"][k] for k in ("only_before", "only_after", "changed_content"))
    failed = any(regressions.values()) or report["configuration_mismatches"] or source_changes
    return 1 if args.fail_on_regression and failed else 0


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = root.add_subparsers(dest="command", required=True)
    run = commands.add_parser("run", help="run one CLI over a source directory")
    run.add_argument("--sources", type=Path, required=True, help="directory of *.pine files")
    run.add_argument("--bars", type=Path, required=True)
    run.add_argument("--cli", type=Path, required=True, help="pine-compat executable to copy and run")
    run.add_argument("--out", type=Path, required=True, help="new output directory")
    run.add_argument("--label", default=None, help="free text, such as the commit the CLI was built from")
    run.add_argument("--chart-symbol", default="V-BTC-SPOT")
    run.add_argument("--chart-timeframe", default="1")
    run.add_argument("--workers", type=int, default=8)
    run.add_argument("--analysis-timeout", type=float, default=15)
    run.add_argument("--runtime-timeout", type=float, default=8)
    run.add_argument("--limit", type=int, default=0, help="run only the first N sources (0 runs all)")
    run.add_argument("--no-outputs", action="store_true", help="keep section digests but not full outputs")
    run.set_defaults(handler=command_run)
    compare = commands.add_parser("compare", help="compare two run directories")
    compare.add_argument("before", type=Path)
    compare.add_argument("after", type=Path)
    compare.add_argument("--json", type=Path, help="write the full report here")
    compare.add_argument("--markdown", type=Path, help="write a readable summary here")
    compare.add_argument("--ignore", action="append", default=[],
                         help="output section to ignore, such as strategy.diagnostics (repeatable)")
    compare.add_argument("--float-tolerance", type=float, default=1e-9,
                         help="relative tolerance; changes within it are reported separately (0 compares exactly)")
    compare.add_argument("--details", type=int, default=None,
                         help="locate the first difference for at most N changed sources (default all)")
    compare.add_argument("--slow-ratio", type=float, default=2.0)
    compare.add_argument("--slow-min-seconds", type=float, default=0.25)
    compare.add_argument("--recheck", type=int, default=0,
                         help="execute both saved CLIs N times per slowdown candidate (trusted runs only, default off)")
    compare.add_argument("--fail-on-regression", action="store_true",
                         help="exit 1 on newly rejected sources, lost passes, new tool failures or mismatched inputs")
    compare.set_defaults(handler=command_compare)
    return root


def main(argv=None) -> int:
    args = parser().parse_args(argv)
    return args.handler(args)


if __name__ == "__main__":
    sys.exit(main())
