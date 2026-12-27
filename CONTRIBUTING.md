# Contributing

This project is a clean-room Pine-compatible indicator and strategy runtime
for an explicitly supported subset. The core owns deterministic Pine semantics;
hosts own data acquisition, services, persistence and application policy. See
[AGENTS.md](AGENTS.md) for the architectural boundary.

## Rules

- Do not copy TradingView source code, private APIs, proprietary data, UI, icons,
  branding, or error text.
- Prefer original fixtures written for this project.
- Include license and source metadata for non-original fixtures.
- Unsupported language behavior must produce diagnostics instead of panics.
- Keep host-specific adapters outside the core runtime crates.

## Development

Use Rust 1.95+, Python 3.10+, Node.js, the `wasm32-unknown-unknown`
Rust target, and `maturin>=1.13,<2.0` plus pytest. Before submitting runtime
or binding changes, run the complete gate:

```bash
scripts/verify.sh
```

It covers formatting, clippy, workspace and tool tests, source structure,
host parity, actual generated WASM/Node execution, and a freshly built wheel
installed into a disposable test environment. `cargo check` alone does not
qualify the JavaScript module or installed Python extension. Documentation-only
changes can use focused source, example and link checks instead.

Windows contributors can run the equivalent full gate with:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1 -Python python
```

### Remote checks

On a machine that should not build the workspace, push a branch and open a
pull request (a draft is enough): CI runs the complete Linux and Windows gates
on every pull request update. Pushes outside a pull request only run CI on
`main`; `gh workflow run ci.yml --ref <branch>` runs it manually.

While iterating, the **Quick check** workflow runs a chosen subset on one
runner and restores the dependency cache written by CI on `main`:

```bash
gh workflow run quick.yml --ref my-branch \
  -f cargo="-p pine-runtime --test standard_ohlc" \
  -f pytest="python/tests/test_realtime_session.py" \
  -f os=ubuntu-latest -f lint=true -f wasm=false
```

An empty `cargo` or `pytest` value skips that step. Quick check is not a
release gate; the pull request still needs the complete CI result.

Python binding changes should also be checked in an active virtual environment
where the extension module can be installed:

```bash
python -m pip install "maturin>=1.13,<2.0" pytest
maturin develop --manifest-path crates/pine-python/Cargo.toml
python -m pytest python/tests
```

### Corpus differential runs

Runtime or semantic changes that can alter script results should also be
checked against a local script corpus. `scripts/corpus_diff.py` runs every
`*.pine` file in a directory with one CLI build and compares two such runs.
The corpus stays outside the repository; never commit third-party sources.

```bash
cargo build --locked --release -p pine-cli
python scripts/corpus_diff.py run --sources <corpus-dir> --bars <bars.csv> \
  --cli target/release/pine-compat --out <runs>/main-<sha> --label "main <sha>"
# Build the branch, then run it into its own new directory.
python scripts/corpus_diff.py compare <runs>/main-<sha> <runs>/branch-<sha> \
  --markdown diff.md --json diff.json --fail-on-regression
```

`run` copies the CLI and bars into the new output directory and stores
receipts, a digest per output section and the gzip-compressed full output of
each executed script. `compare` reports status transitions, regressions (newly
rejected sources, lost passes, new timeouts or invalid output), output changes
with the first differing JSON path, and diagnostics-only changes. Numeric
changes within a relative `--float-tolerance` (default `1e-9`) are counted
separately. Integer pairs such as timestamps always compare exactly. Pass
`--float-tolerance 0` for an exact check. The regression gate also rejects
missing, added or edited sources and incomplete runs. Parallel timings are
noisy. For trusted local runs, `compare --recheck 3` executes both saved CLIs
sequentially to verify slowdown candidates against the original inputs.
By default comparison only reads the saved results. Pass
`--ignore strategy.diagnostics` to leave broker
diagnostics out of the output comparison. A changed output is not necessarily
a regression: explain each one in the pull request. A run is a default-input
smoke workload over the supplied bars, not evidence of Pine equivalence.

## Module Ownership

New code should go to the crate and module that owns the behavior:

- `pine-syntax`: source files, lexer, parser, AST, and syntax diagnostics.
- `pine-builtins`: semantic signatures, built-in constants, namespace registry
  data, and shared return specifications.
- `pine-ir`: host-neutral HIR and shared intermediate model contracts.
- `pine-sema`: compatibility reports, resolver/scope rules, type acceptance,
  call validation, HIR lowering, and semantic history requirements.
- `pine-runtime`: bar execution, runtime values/storage, built-in execution,
  output collection, profiling, retention, and realtime update behavior.
- `pine-cli`, `pine-python`, and `pine-wasm`: thin host adapters only.

Built-in additions must move through all applicable owners in one change:

- semantic signature or constant metadata in `pine-builtins`
- type, argument, or unsupported-feature validation in `pine-sema` when needed
- runtime implementation in `pine-runtime`
- fixture coverage under `tests/fixtures`
- conformance metadata in `tests/fixtures/conformance.tsv` when capability
  reporting changes

Keep cross-crate behavior fixtures in `tests/fixtures`. Keep small edge-case
tests near the module that owns private helper behavior.

## Source Size Guardrail

`python3 scripts/check_structure.py` checks production Rust source files before
the binding checks in `scripts/verify.sh`. The default limits are:

- Facade files such as crate-root `lib.rs` and declaration-only `mod.rs`: 300
  lines.
- Model/helper modules: 800 lines.
- Implementation modules: 1,500 lines.

Large table-heavy files must be listed in the script allowlist with an owner,
reason, and split plan. Do not widen production visibility just to move tests;
prefer module-local tests, `pub(super)`, or `pub(crate)` only when there is a
real internal API boundary.
