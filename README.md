# Pine Compat Runtime

**Run Pine-style indicators and strategies on your own market data — locally,
deterministically, and from the host you already use.**

[![Latest release](https://img.shields.io/github/v/release/helenananaa/pine-compat-runtime?display_name=tag&sort=semver)](https://github.com/helenananaa/pine-compat-runtime/releases/latest)
[![CI](https://github.com/helenananaa/pine-compat-runtime/actions/workflows/ci.yml/badge.svg)](https://github.com/helenananaa/pine-compat-runtime/actions/workflows/ci.yml)
[![Wheels](https://github.com/helenananaa/pine-compat-runtime/actions/workflows/wheels.yml/badge.svg)](https://github.com/helenananaa/pine-compat-runtime/actions/workflows/wheels.yml)
[![Python 3.10+](https://img.shields.io/badge/Python-3.10%2B-3776AB?logo=python&logoColor=white)](https://github.com/helenananaa/pine-compat-runtime/releases/latest)
[![Rust 1.95+](https://img.shields.io/badge/Rust-1.95%2B-000000?logo=rust&logoColor=white)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Pine Compat Runtime is a clean-room, open-source runtime for an executable
Pine-compatible subset. Feed it source code and OHLCV bars; get structured,
host-neutral results for plots, drawings, alerts, orders, trades, positions,
and equity.

It is built for charting products, research tools, notebooks, backtesting
workflows, and anyone who wants Pine-style execution without coupling their
application to a charting service.

> [!NOTE]
> This project is not affiliated with, endorsed by, or sponsored by
> TradingView. It implements a tested compatibility subset and does not claim
> full Pine Script compatibility.

## Why Pine Compat Runtime?

- **Bring your own data.** Run over CSV bars or in-memory OHLCV records. The
  core does not fetch symbols, read host files, or make network requests.
- **Embed it anywhere.** Use the Rust core, CLI, Python extension, or thin WASM
  API without reimplementing Pine execution semantics in your host.
- **Get useful output, not screenshots.** Results are versioned, JSON-ready
  structures that a chart, notebook, API, or test suite can consume directly.
- **Model time series correctly.** Historical references, persistent state,
  stateful call sites, incremental append, and realtime forming-bar rollback
  are runtime concepts rather than host-side approximations.
- **Know what will run.** Unsupported features become source-spanned
  diagnostics and compatibility reports instead of silent partial execution.
- **Trust claims you can test.** The compatibility matrix is backed by
  executable fixtures, cross-host parity checks, and a single release gate.

## Quick Start

The downloads below are the stable `v0.5.0` release. See
[interface acceptance](docs/HOST_INTERFACES_ACCEPTANCE_20261007.md),
[migration and limits](docs/STABLE_MIGRATION.md),
[delivery surfaces](docs/DELIVERY_SURFACES.md), and
[the delivery ledger](docs/DELIVERY_ROADMAP.md).

Release assets contain optimized Python wheels for ordinary GIL-enabled
CPython 3.10+ on glibc Linux x86-64, Windows x86-64, and macOS arm64/x86-64,
a manifest, and SHA-256
checksums. Rust, CLI and WASM can be built from the tag. Compatibility is
qualified for the named Pine subset.

Version 0.5.0 lets you load a chart partway through a live bar, replay
observed updates and match chart strategy settings without editing Pine.
Try the [four-update example](docs/REALTIME_MODEL.md#replaying-recorded-observations).
See the [release notes](docs/releases/v0.5.0.md),
[qualification results](docs/qualifications/v0.5.0.md) and
[realtime comparisons](docs/qualifications/v0.5.0-realtime.md).
Existing output schemas are unchanged.
See [Releasing Binary Wheels](docs/RELEASING.md) for the wheel matrix.

Linux x86-64:

```bash
python -m pip install \
  "https://github.com/helenananaa/pine-compat-runtime/releases/download/v0.5.0/pine_compat_runtime-0.5.0-cp310-abi3-manylinux_2_17_x86_64.manylinux2014_x86_64.whl"
```

Windows x86-64:

```powershell
py -m pip install "https://github.com/helenananaa/pine-compat-runtime/releases/download/v0.5.0/pine_compat_runtime-0.5.0-cp310-abi3-win_amd64.whl"
```

macOS Apple Silicon or Intel (automatically selects the matching wheel):

```bash
# Requires GitHub CLI; download wheels into dist/ first.
gh release download v0.5.0 --repo helenananaa/pine-compat-runtime --pattern '*.whl' --dir dist
python3 -m pip install --no-index --find-links dist pine-compat-runtime==0.5.0
```

Then run an indicator directly from Python:

```python
import pine_compat

source = """//@version=6
indicator("SMA demo")
avg = ta.sma(close, 3)
plot(avg, "SMA 3")
"""

bars = [
    {"time": i, "open": close, "high": close, "low": close,
     "close": close, "volume": 100.0}
    for i, close in enumerate([10.0, 11.0, 12.0, 13.0])
]

result = pine_compat.run_script(source, bars)
print(result["plots"][0]["values"])
# [None, None, 11.0, 12.0]
```

That same result can include chart annotations, drawing snapshots, alerts, and
partial strategy broker output — all without requiring a chart UI.

## What Works Today

The current source tree provides a broad indicator runtime and a deliberately
bounded strategy runtime. Features below describe the `v0.5.0` source and current release wheels.

| Area | Current executable subset |
| --- | --- |
| Language | fixture-backed v1-v6 declarations, series and history, bounded v1/v2 declaration graphs, `var`/partial `varip`, functions, tuples, `if`, `switch`, partial `for`/`while`, strings, UDTs, and host-provided pure library imports |
| Indicators | Common `ta.*`, selected `math.*`/`str.*`, inputs, plots, colors, alerts, drawing objects, tables, typed collections, fixture-backed `request.security`, and the documented executable Pine v1-v4 legacy-indicator subsets including `security` |
| Execution | Deterministic historical runs, guarded history, input overrides, explicit `timenow` execution clocks, incremental append, and realtime forming-bar rollback |
| Strategies | Partial side-aware long and short entries, orders, closes, cancellations, stop/limit/bracket/trailing exits, quantity reservations, positions, trades, and equity snapshots |
| Outputs | Versioned plots, shapes, bars, candles, fills, labels, lines, line fills, polylines, boxes, tables, alerts, diagnostics, and strategy results |
| Hosts | Rust workspace, `pine-compat` CLI, `pine_compat` Python module, and `wasm-bindgen` API |

Legacy indicator compatibility is released by source version, not as one broad
backwards-compatibility promise:

| Source profile | Maturity | Current claim |
| --- | --- | --- |
| Pine v4 indicators | Preview | Direct execution for the conformance-listed declaration, input, alias, output, expression, session, and `security` subsets |
| Pine v3 indicators | Preview | Direct execution for the conformance-listed pre-v4 declaration, input/output, alias, metadata, `na`, and same-context `security` subsets |
| Pine v2 indicators | Experimental | Direct execution for the focused declaration graph, conversion, basic indicator, and historical-lookahead `security` subsets |
| implicit Pine v1 indicators | Experimental | Direct execution for the focused v1/v2 shared `study`/input/average/plot subset |

These labels reflect evidence breadth: the fixed original seed corpus contains
only 12 v4, 7 v3, 2 v2, and 1 v1 eligible indicators. All currently pass, but
none reaches the provisional 50-script stable-profile evidence gate. Legacy
strategies are excluded from every profile.

Support is intentionally feature-specific. Before adopting a script corpus,
use the analyzer or the executable compatibility matrix rather than assuming
language-wide compatibility:

```bash
cargo run -p pine-cli -- matrix
cargo run -p pine-cli -- matrix --format json
```

The matrix in [`tests/fixtures/conformance.tsv`](tests/fixtures/conformance.tsv)
and its referenced fixtures are the source of truth. See
[Language Scope](docs/LANGUAGE_SCOPE.md) for the detailed boundary and
[Conformance](docs/CONFORMANCE.md) for how claims are accepted.

## Choose Your Integration

| Surface | Best for | Entry point |
| --- | --- | --- |
| Python | notebooks, research services, data pipelines, application plugins | `run_script(...)`, reusable `Program`, or persistent `RealtimeSession` |
| CLI | shell workflows, fixtures, compatibility checks, JSON generation | `pine-compat run`, `run-incremental`, `run-realtime-history`, `run-realtime-forming`, `run-realtime-updates`, `analyze`, `requirements`, `fmt-ast`, and `matrix` |
| Rust | native applications and deeper runtime embedding | workspace crates under [`crates/`](crates), [embedding walkthrough](docs/RUST_EMBEDDING.md) |
| WASM | browser, Node.js, and sandboxed JavaScript hosts | `compileScript`, `analyzeScript`, `runScriptCsv`, `Program.runCsv`, and `Program.realtimeSession` |

### Python

Compile once and reuse a program across data sets or input configurations:

```python
import pine_compat

source = '''//@version=6
indicator("Configurable SMA")
length = input.int(20, "Length")
plot(ta.sma(close, length))
'''

report = pine_compat.analyze_script(source)
length_id = report["inputs"][0]["callSiteId"]
program = pine_compat.compile_script(source)

result = program.run(bars, input_overrides={length_id: 50})
```

Inspect the compiled program's potential host inputs before supplying data.

```python
requirements = program.host_requirements()
```

This reports chart/account assumptions, requested contexts, execution-clock
usage and optional Magnifier/session-window fallbacks. The inventory may
include conditional reads. CLI `pine-compat requirements` and
WASM `Program.hostRequirements()` expose the same versioned contract. See
[host input discovery](docs/HOST_REQUIREMENTS.md).

When a chart already has an open bar, include it in the initial load.
The last closed bar is then `islastconfirmedhistory` and the live bar is
`islast`. In this strategy example the host joins after the opening tick.

```python
strategy = pine_compat.compile_script('''//@version=6
strategy("Open chart")
if barstate.islastconfirmedhistory
    strategy.entry("A", strategy.long, qty=1)
plot(strategy.position_size)
''')
configured = strategy.with_strategy_properties(
    initial_capital=100_000, calc_on_every_tick=True
)
confirmed_bars = bars[:-1]
forming_bar = dict(bars[-1], high=14.0, close=13.5, volume=50)
replacement_forming_bar = dict(forming_bar, close=13.75, volume=75)
closed_bar = dict(forming_bar, close=14.0, volume=100)
session = configured.realtime_session()
preview = session.seed_open([*confirmed_bars, forming_bar], opening_update=False)
assert preview["strategy"]["orders"][0]["price"] == forming_bar["open"]
confirmed = session.update_confirmed(closed_bar)
```

If the stream begins with closed bars and the host learns of a new bar
later, seed the closed history once. Replace the live bar as ticks arrive
and commit that same timestamp at the close.

```python
session = program.realtime_session(input_overrides={length_id: 50})
snapshot = session.seed(confirmed_bars)
preview = session.update_forming(forming_bar)
preview = session.update_forming(replacement_forming_bar)
confirmed = session.update_confirmed(closed_bar)
```

`update_forming` / `update_confirmed` still return a complete snapshot. To avoid constructing a complete returned snapshot on every tick, use the same lifecycle and consume this-update changes:

```python
session = program.realtime_session(input_overrides={length_id: 50})
session.seed(confirmed_bars)
replica = session.replica()
changes = session.apply_forming(forming_bar)
replica.apply(changes)
# Request a complete Python dictionary only when needed.
visible = replica.result()
assert visible == session.result()
```

`apply_forming` / `apply_confirmed` return changes schema 4: series append or
current-bar replace, drawing add/modify/delete, order/fill/alert identity,
preview vs confirmed visibility, base/current revisions, and `retainedFrom`.
A replica ignores an identical retransmission and rejects stale or missing
revisions. Complete results remain runtime schema 9.

Native Rust callers can borrow the committed delta with `apply_update_ref`
or `apply_request_update_ref` (and the context/execution-time variants) until
their next mutable operation on the runtime. Existing owned APIs still return
independent changes. Python and WASM encode the borrowed cache into independent
public values without an intermediate owned Rust copy.

Limit retained display output with `session.set_output_retention(256)`;
`None` removes the limit for future updates. This does not prune input bars,
compute history, script collections or script-readable broker records.
Increasing the window cannot restore discarded output; replay and reset the
replica to rebuild it. Full `result()` calls still materialize retained results.

An optional `session.set_valuewhen_limit(100_000)` bounds logical `ta.valuewhen`
events across call sites and requested evaluators. `None` restores the default
unlimited aggregate allowance. This limit preserves script state and rejects
updates that exceed the allowance; it does not prune events or bound heap bytes.
See [execution limits](docs/EXECUTION_LIMITS.md) for the Rust/WASM APIs, counters,
request accounting, and failure contract.

For live requested contexts, supply bars through
`session.apply_request_forming(symbol, timeframe, bar)` and
`session.apply_request_confirmed(symbol, timeframe, bar)` before the chart
update that consumes them. Data acquisition and feed ordering belong to the
host. See [Realtime Model](docs/REALTIME_MODEL.md) for lifecycle and recovery,
and [streaming expansion](docs/STREAMING_EXPANSION_AUDIT.md) for measured scope.

To correct confirmed history from time `T`, call `session.correct(T, suffix)` (Rust `correct_historical`, WASM `correct`). The session keeps bars with `time < T` and replays that prefix plus the suffix. `session.replay(...)` still replaces the entire confirmed list. Forming state is discarded. Replicas must `reset` from `stream_snapshot()`; neither operation is a linear change.

Sessions accept `seed(bars, execution_times=[...])` and
`update_forming`/`update_confirmed(..., execution_time=...)` for scripts reading
`timenow`. The clock is supplied by the host; it is never read from the machine
inside the core.

On individual forming or confirmed updates, `opening_update=False` sets the
opening flag for a single observation. For the one-time handling of orders
active before attachment, see [joining a live bar](docs/REALTIME_MODEL.md#joining-a-live-bar).

`update_forming` rolls ordinary `var` state back to the last confirmed bar and
preserves `varip` state across replacements. The session rejects updates before
seeding, regressive confirmed timestamps, and a forming/confirmed timestamp
mismatch. `REALTIME_SESSION_SCHEMA_VERSION` versions this lifecycle contract.

Python can also inject deterministic requested bars and exact-key library
sources:

```python
execution_times = [1700000000101 + index for index in range(len(bars))]
result = pine_compat.run_script(
    source,
    bars,
    request_bars={"NYSE:IBM:5": requested_bars},
    library_sources={"user/lib/1": library_source},
    chart_symbol="NASDAQ:AAPL",
    chart_timeframe="1",
    execution_times=execution_times,
)
```

Hosts can also freeze price grids, quantity precision and quote currencies for
requested symbols through [`$symbolMetadata`](docs/SYMBOL_METADATA_INPUT.md).

Pass one `execution_times` value per bar only when the script can reach
`timenow`; the runtime does not infer it from bar timestamps or wall-clock time.

Legacy indicators use their source version automatically; no host flag is
needed. The same analysis schema reports the selected dialect and any
translation/emulation evidence before execution:

```python
legacy = '''//@version=4
study("Legacy SMA")
length = input(20, "Length", input.integer)
plot(sma(close, length))
'''
report = pine_compat.analyze_script(legacy)
assert report["dialect"] == "v4" and report["executable"]
result = pine_compat.run_script(legacy, bars)
```

The returned `executable` flag proves that this source is admitted by the
implemented subset; it does not upgrade the whole v4 language profile beyond
preview.

### CLI

Run a script against CSV OHLCV data and receive normalized JSON:

```bash
cargo run --release -p pine-cli -- run \
  tests/fixtures/runtime/macd.pine \
  --bars tests/fixtures/runtime/bars.csv
```

Replay [ordered observations](docs/REALTIME_MODEL.md#replaying-recorded-observations)
using the included history, clocks and chart settings.

```bash
d=docs/examples/realtime
cargo run --locked --release -p pine-cli -- run-realtime-updates "$d/orders.pine" \
  --bars "$d/history.csv" --execution-times "$d/clocks.txt" \
  --updates "$d/updates.json" --strategy-properties "$d/properties.json"
```

Analyze without executing, or inject host-owned request and library data.

```bash
cargo run -p pine-cli -- analyze script.pine
cargo run -p pine-cli -- analyze script.pine --format json

cargo run -p pine-cli -- run script.pine --bars bars.csv \
  --execution-times execution-times.txt \
  --chart-symbol NASDAQ:AAPL --chart-timeframe 1 \
  --request-bars NYSE:IBM:5=ibm-5m.csv \
  --library-source user/lib/1=lib.pine
```

### WASM

The optional `pine-wasm` crate exposes thin, deterministic bindings for
compile, analysis, CSV execution, request-bar injection, library-source
injection, and a persistent realtime session (`Program.realtimeSession()`,
`applyForming` / `applyConfirmed`, `replica()`). Build and exercise the real
generated JavaScript module with:

```bash
rustup target add wasm32-unknown-unknown
scripts/check_wasm_node.sh
```

For `timenow`, pass `{"$executionTimes":[...]}` in the request-host JSON used
by a `*WithRequestBars` entry point, including compiled `Program` runs.
If the last CSV row is already forming, use `session.seedOpen(barsCsv,
JSON.stringify({openingUpdate: false}))` for mid-bar attachment.
With a CSV of closed bars only, seed the history once and apply JSON bars.

```js
const session = program.realtimeSession();
session.seed(barsCsv);
const replica = session.replica();
const changes = JSON.parse(session.applyForming(barJson));
replica.apply(JSON.stringify(changes));
```

See [Architecture](docs/ARCHITECTURE.md) for the host boundary and
[Execution Semantics](docs/EXECUTION_SEMANTICS.md) for historical and realtime
behavior.

## Honest Compatibility

The stable `0.5.0` release retains the documented executable Pine subset.
Current boundaries include:

- the strategy broker model is still a partial side-aware long/short subset;
- `request.*` support is limited and all requested data must be supplied by the
  host;
- library resolution is exact-key and host-provided — there is no remote
  registry lookup;
- collection, drawing, alert, UDT, method, and import support is intentionally
  limited to fixture-backed shapes;
- Pine v4/v3 legacy-indicator profiles are previews and Pine v2/v1 profiles are
  experimental because the authorized release corpus is small and has no
  external reference-output oracle;
- Pine v1-v4 strategies have measured partial compatibility slices;
  lower-timeframe legacy `security`, and non-empty or dynamic
  whole-program `study(resolution=...)` execution remain out of scope; the
  exact Pine v4 `resolution=""` form inherits the host chart context;
- unsupported syntax or semantics are rejected with diagnostics rather than
  guessed.

This explicit boundary is part of the product: hosts can inspect compatibility
before execution and decide whether to run, transform, or reject a script.

## Architecture

The runtime is a Rust core with thin host adapters:

```text
Pine source + host-provided data
              │
              ▼
 lexer → parser → semantic analysis → HIR → bar-by-bar runtime
              │                              │
              ├─ diagnostics                 ├─ plots and drawings
              └─ compatibility report        └─ alerts and strategy results
                                             │
                      Rust / CLI / Python / WASM
```

Core crates do not fetch network data, resolve remote libraries, or depend on a
specific chart renderer. Hosts own data access and presentation; the runtime
owns language semantics and normalized output.

## Documentation

- [Documentation Guide](docs/README.md) — where current contracts, roadmaps,
  and historical plans live
- [Language Scope](docs/LANGUAGE_SCOPE.md) — detailed supported and unsupported
  language shapes
- [Built-In Signatures](docs/BUILTIN_SIGNATURES.md) — accepted built-ins and
  argument subsets
- [Execution Semantics](docs/EXECUTION_SEMANTICS.md) — bar, history, state, and
  broker behavior
- [Realtime Model](docs/REALTIME_MODEL.md) — streaming changes, replicas,
  retention, requested contexts, and historical correction
- [Delivery Surfaces](docs/DELIVERY_SURFACES.md) — Rust, CLI, Python and WASM
  entry points, schemas, and platform qualification
- [Host Support Migration](docs/HOST_SUPPORT_MIGRATION_20261003.md) — optional
  running-alert and delivery helpers, with 0.3 prerelease Rust import changes
- [Hotspot Performance Repairs](docs/HOTSPOT_PERFORMANCE_REPAIR_20261003.md) —
  measured runtime improvements, costs, verification and remaining hotspots
- [Diagnostic Codes](docs/DIAGNOSTIC_CODES.md) — stable diagnostic reference
- [Release Notes](docs/RELEASE_NOTES.md) — changes in each release
- [Releasing Binary Wheels](docs/RELEASING.md) — wheel matrix, checksums, and
  application update contract
- [Compatibility and Legal Boundaries](docs/COMPATIBILITY_AND_LEGAL.md) —
  clean-room and branding policy

## Build From Source

The workspace requires Rust 1.95+. Python bindings require Python 3.10+ and
`maturin`.

```bash
git clone https://github.com/helenananaa/pine-compat-runtime.git
cd pine-compat-runtime
cargo build --workspace
```

Build the Python module in an active virtual environment:

```bash
python -m pip install "maturin>=1.13,<2.0" pytest
maturin develop --manifest-path crates/pine-python/Cargo.toml
python -m pytest python/tests
```

Before contributing or publishing, run the canonical release gate:

```bash
scripts/verify.sh
```

On Windows, install the MSVC C++ Build Tools plus the WASM target, then run the
PowerShell equivalent. The script initializes the Visual Studio developer
environment automatically when necessary.

```powershell
rustup target add wasm32-unknown-unknown
python -m pip install "maturin>=1.13,<2.0" pytest
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1 -Python python
```

It covers Rust formatting, clippy, workspace tests, source-structure and host
parity checks, a real WASM/Node execution smoke, Python wheel build and
reinstall, and Python binding tests. See [Releasing Binary Wheels](docs/RELEASING.md)
for the supported release platforms and artifact contract.

## License

[MIT](LICENSE). Pine Script is a trademark of its respective owner. This
independent clean-room project is not affiliated with TradingView.
