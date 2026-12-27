# Realtime Model

## Choose the initial chart

Use `seed` with a closed history when the host learns about the next bar
later. If the chart already has an open bar, use `seed_open` on a fresh
session and include that row. The prefix can be empty. The initial load
publishes one revision, or none if any input or execution fails. Create a
replica after loading. The state-only variants skip constructing a returned
snapshot and have the same revision and rollback rules.

| What the first calculation knows | Closed rows A, B | Closed A, B plus forming C |
| --- | --- | --- |
| `barstate.islast` | B | C |
| `barstate.islastconfirmedhistory` | B | B |
| `last_bar_index` with no window limit | 1 | 2 |
| `last_bar_time` and default right edge | B's time | C's time |
| Rows selected by `calc_bars_count=2` | A, B | B, C |

These are chart contexts. A strategy configured to run only at close may
have no live plot row yet. The open row contributes its endpoint to the
historical evaluation. Its prices and volume enter Pine on the live update.
Another symbol's requested history retains its own endpoint. A replacement
must use the same bar time. Only confirmation adds that bar to committed
history. Later updates do not retroactively recalculate the historical prefix.

### Joining a live bar

Pass the first tick with `opening_update=True` (the default). When loading
partway through the bar, pass `False`. This sets `barstate.isnew` to false
and enables a one-time broker step on a chart-priced forming seed.
The broker processes carried market orders at the open, then tests existing
price orders over the elapsed OHLC path before any live script execution.
It issues no script callbacks for those earlier movements. Orders submitted
during the first live execution cannot use the earlier range. Subsequent
observations use the ordinary tick rules below. The elapsed path is an
OHLC approximation. A separate standard-price provider uses its observed
prices and bypasses this inference.

An ordinary `update_forming(..., opening_update=False)` after a closed
seed still supplies a single observation. It changes the opening flag and
leaves earlier executions intact. Use the open seed at initial load when
the endpoint or elapsed range matters.

| Host | Initial open chart | Derive a strategy program |
| --- | --- | --- |
| Rust | `seed_open(&bars, clocks, opening_update)` or `seed_open_without_output` | `PreparedProgram::with_strategy_properties` |
| Python | `seed_open(bars, execution_times=clocks, opening_update=False)` or `seed_open_state` | `program.with_strategy_properties(initial_capital=100000, calc_on_every_tick=True)` |
| WASM | `seedOpen(csv, optionsJson)` or `seedOpenState` | `program.withStrategyProperties(propertiesJson)` |
| CLI | `run-realtime-updates` with the first event marked `forming` | `--strategy-properties properties.json` on execution and `requirements` commands |

When present, seed clocks cover every input row, including the live row.
WASM accepts a JSON object with optional `executionTimes` and
`openingUpdate` fields. Rust also exposes
`seed_with_update(history, history_times, first, context)` for a separately
timed first observation, including a confirmation with no forming preview.

### Replaying recorded observations

Run the [example](examples/realtime/) from the repository root. The same
synthetic events drive the Python and Node tests. With an installed wheel,
run `python docs/examples/realtime/replay.py` to see each intermediate state.

```sh
d=docs/examples/realtime
cargo run --locked --release -p pine-cli -- run-realtime-updates "$d/orders.pine" \
  --bars "$d/history.csv" --execution-times "$d/clocks.txt" \
  --updates "$d/updates.json" --strategy-properties "$d/properties.json"
```

The CSV holds **only the confirmed prefix**. An empty prefix can use a
header-only CSV. The optional clock file contains one millisecond timestamp
per prefix row. The [version 1 trace](examples/realtime/updates.json)
has a `schemaVersion` of 1 and a nonempty `updates` array. Each update has a
`kind` of `forming` or `confirmed` and a full `bar` object with `time`,
`open`, `high`, `low`, `close` and `volume`. Use UNIX milliseconds for the
bar opening time and optional `executionTime`. Supply an execution timestamp
when Pine reaches `timenow`, and on each confirmation if the history was
seeded with a clock file. The optional boolean `openingUpdate` defaults to
true on a new bar and false on a replacement. It cannot be true twice for
the same bar. The CLI emits the final live snapshot, leaving an unconfirmed
last event open. It never inserts an extra confirmation.

| Observation in the example | Position seen by Pine | Closed trades seen by Pine | Broker action |
| --- | ---: | ---: | --- |
| Join at 106 | 1 | 0 | Carried entry filled at 100. Immediate close settles at 106. |
| Update at 107 | 0 | 1 | Submit a two-unit buy. |
| Update at 108 | 2 | 1 | Buy fills at 108 before Pine runs. |
| Confirm at 109 | 2 | 1 | Commit the live row. |

For a larger check, the [timing matrix](examples/realtime_matrix.py) uses
an independent one-unit ledger. Run `python docs/examples/realtime_matrix.py`
with the installed wheel. Optional `--cli PATH_TO_PINE_COMPAT` and
`--wasm PATH_TO_PINE_WASM_JS` add CLI final-state checks and
[Node replay](examples/realtime_matrix.cjs). The examples exercise the
four order-timing switches, two capital settings and opening versus
mid-bar attachment. They deliberately retry selected executions after
a script error to check that failed attempts preserved state and revision.

Use `run-realtime-forming` for a synthetic last-bar preview from completed
bars. On a chart-priced strategy this mode constructs an open, walks the
inferred price path once, then confirms. A regular market close created
at that open first becomes eligible on the next inferred price movement.
This mode does not recover the exchange's sequence of ticks.

### Matching the chart's strategy properties

The [settings object](examples/realtime/properties.json) accepts
`initialCapital` (a positive finite number), `calcOnEveryTick`,
`calcOnOrderFills` and `processOrdersOnClose` (booleans). Python and Rust
use the corresponding snake_case names. Each supplied value overrides the
declaration, including explicit false. Omitted values retain the program's
settings. The default starting capital remains 1,000,000. Derive the program
before creating a session or inspecting requirements. Existing programs,
sessions and source text stay unchanged. Indicator scripts reject strategy
properties. Price grid, quantity step, point value and currency remain
independent chart inputs.

## Incremental Session Windows

Python `RealtimeSession.extend_session_windows(payload)` accepts the same v1
dict or JSON string as the optional constructor `session_windows` argument.
Supply only the next known bars; there is no need to precompute an unlimited calendar:

```python
session.extend_session_windows({
    "schemaVersion": 1,
    "bars": [{"barIndex": next_index, "windowId": window_id,
              "tradingDayId": trading_day_id}],
})
session.update_forming(next_bar)
session.update_confirmed(closed_bar)
```

Use host ids before the first executed bar to opt into session-window mode.
Missing coverage raises `E_SESSION_COVERAGE`; extend the mapping and retry the
same bar. Extensions merge rows atomically, preserve prior rows, and reject
changes to executed confirmed/forming identities with `E_SESSION_HISTORY_CHANGED`.
Repeating identical rows is allowed. An extension does not execute a script,
reset risk counters, discard a forming result or change lifecycle timestamps.
Rust `HistoricalRuntime` and `RealtimeRuntime` expose the same extension operation.
Their replacement builder `with_session_windows` now returns `Result<Self, RuntimeError>`.

This document defines the implemented realtime bar model and its state partitions.

The historical runtime executes only closed bars. Realtime execution adds the
concept of a forming bar: the latest bar may be evaluated multiple times before
it is confirmed.

## Bar Update Kinds

The runtime model exposes three update kinds:

```rust
enum BarUpdateKind {
    Historical,
    Forming,
    Confirmed,
}
```

`Historical` means a closed bar loaded from history. It is equivalent to the
existing `HistoricalRuntime::append_bar` behavior.

`Forming` means an intrabar update for the current open bar. A forming update
must not commit series history. Before script execution, ordinary user state and output roll back to the
confirmed checkpoint; `varip` and successful broker events persist. An update
that does not execute the script retains its latest user state and output.

`Confirmed` means the final update for a realtime bar. Confirmed updates execute
like forming updates, then commit current series values to historical buffers.

## State Partitions

Request-provider forming or confirmed updates can re-execute an existing
forming chart bar. This re-execution is a subsequent observation:
`opening_update` is false and the chart's latest explicit execution timestamp
is retained. A provider confirmation does not confirm the chart bar or advance
its committed history. The host must send a chart `Confirmed` update separately.
The regression and offline cross-surface receipt are recorded in
[intrabar/MTF acceptance](INTRABAR_MTF_ACCEPTANCE_20261001.md).

Realtime execution needs explicit state partitions:

- committed series history
- current update values
- output side effects for committed bars
- temporary output side effects for the forming bar
- persistent `var` state
- intrabar `varip` state
- live broker order, fill, position, risk and cash state
- callsite state for TA functions
- immutable request provider data
- deterministic request result cache

Rollback semantics must specify which partition is restored and which partition
survives repeated forming updates.

## Commit Rules

Only these updates commit series:

- `Historical`
- `Confirmed`

`Forming` updates are visible in the current evaluation but not visible through
positive history references on later evaluations until the bar is confirmed.

## Runtime API

Rollback execution is exposed through `RealtimeRuntime`:

```rust
let mut runtime = RealtimeRuntime::new(&hir);
runtime.update(BarUpdate::historical(bar))?;
runtime.update(BarUpdate::forming(partial_bar))?;
runtime.update(BarUpdate::forming(updated_partial_bar))?;
runtime.update(BarUpdate::confirmed(final_bar))?;
```

Those methods still return a complete `RuntimeResult`. A streaming path applies the same forming/confirmed lifecycle without constructing that snapshot:

```rust
let mut replica = runtime.replica();
let changes = runtime.apply_update(BarUpdate::forming(partial_bar))?;
replica.apply(&changes)?;
assert_eq!(replica.result(), &runtime.result());
```

`RuntimeChanges` schema 4 carries this-update series append/current-bar replace,
drawing tails and deletion, order/fill/alert changes, preview/confirmed visibility,
`baseRevision`, `revision` and the absolute display origin `retainedFrom`.
A cursor-bearing `RuntimeReplica` applies changes
in place. Identical retransmission returns false; stale, conflicting, wrong-schema
and missing revisions fail before mutation. After a gap, capture a producer
snapshot with its revision and reset the consumer; do not infer a missing base.
Hosts bind replicas to one stream and own cross-session routing/identity.

Python uses `session.replica()`, `apply_forming` / `apply_confirmed`, then
`replica.apply(changes)`. `apply_runtime_changes(replica, changes)` is the same
in-place operation and returns a bool; the unreleased dictionary-to-dictionary
helper is replaced. `session.stream_snapshot()` atomically captures a result and
revision and `retainedFrom` for replica construction or `replica.reset(...)`.
Preserve all three fields when restoring a physically pruned stream:

```python
snapshot = session.stream_snapshot()
replica.reset(
    snapshot["result"],
    revision=snapshot["revision"],
    retained_from=snapshot["retainedFrom"],
)
```

Only explicit `replica.result()` constructs a complete Python dictionary.
Existing `update_forming`, `update_confirmed`, `result()` and `confirmed_result()`
retain their complete snapshot contracts (runtime output schema 9).

A host-owned historical correction is `correct_historical(from_time, bars)` /
Python `session.correct(from_time, bars)` / WASM `correct(fromTime, barsCsv)`.
The session keeps confirmed bars with `time < from_time` and re-executes that
prefix plus the supplied suffix from a blank runtime that preserves the same
program, inputs, request environment, request feed, magnifier and session
windows, then discards forming state. Confirmed request-feed extras that close
after the close of the new last confirmed chart bar are dropped so replay cannot
see `barstate.islast` or HTF close times from a discarded tail. The last retained
request extra must have a nominal close within that chart boundary; earlier
extras may close sooner at the next retained request open. If a discarded early
successor supplied the only earlier close, trimming also removes its now-unclosed
predecessor, continuing until the remaining prefix has a stable terminal close.
This conservatively drops that irregular suffix and makes repeated replay stable.
Later forming request extras that have not nominally closed by that boundary
are kept for the next chart forming bar, even if their higher-timeframe open
precedes the chart boundary. Closed lower-timeframe extras within the final
retained chart bar are kept. Monthly boundaries use calendar months. An empty suffix
truncates from `from_time`.
`replay_historical` / `session.replay` still replaces the entire confirmed
history when the host already has the combined list. Failed correct/replay
restores the previous confirmed/forming snapshots, retained bars, clocks and
revision. Neither operation is a linear change; `last_changes` is cleared and
replicas must `reset` from the new snapshot.

Ordinary plot values/colors and alert history use a persistent append tree;
checkpoint updates copy a bounded leaf plus a logarithmic branch path. Drawing
deltas retain the entire mutable bar's suffix, since multiple snapshots can
exist on one bar. Alert differences retain occurrence counts for identical
`alert.freq_all` events. Source execution still rolls back and runs the current
bar; the output optimization does not change Pine execution scheduling.
Other output families, broker records and user-owned collections can still
incur copies; finite measured workloads do not establish indefinite bounded
retention. See [streaming acceptance](STREAMING_INCREMENTAL_AUDIT.md).

`RealtimeRuntime` internally keeps:

- a confirmed `HistoricalRuntime` snapshot
- an optional forming `HistoricalRuntime` snapshot

Each forming script execution restores ordinary user state from the confirmed
snapshot, while inheriting successful live broker state and `varip`. This rolls back:

- current update values
- uncommitted series values
- temporary output side effects
- `var` updates made during the previous forming execution
- callsite state changes made during the previous forming execution
- array storage mutations made during the previous forming execution
- label, line, box, and table creation, mutation, deletion, and cell snapshots
  made during the previous forming execution
- alert events made during the previous forming execution
- request cache entries and requested-context runtime state created during the
  previous forming execution

Request provider data is the immutable historical seed. A live session may also
append, replace, or confirm bars on a `RequestKey` through `apply_request_update`.
Forming requested bars are visible only while the chart bar itself is forming;
confirmed chart evaluation ignores them. Alignment still uses the existing
lookahead/gaps close rules, so a higher-timeframe forming bar cannot appear
before it closes. A failed request-feed update restores the previous feed,
cache, forming snapshot, and revision.

Confirmed and historical updates replace the confirmed snapshot and clear the
forming snapshot.

Forming `RuntimeResult` values include the current forming bar's alert events
so hosts can inspect the live update result. Those events are not visible
through `confirmed_result()` and are discarded by the next forming update unless
a confirmed update commits an alert event for that bar. Repeated forming
updates recompute alerts from the confirmed snapshot: if the first forming
update triggers multiple alert sites and a later forming update triggers fewer
or none, only the latest forming result contains alert events. A confirming
update commits the events produced by that confirmed execution and is expected
to match equivalent historical execution for the same final bar data.

## `var` and `varip`

`var` is supported under rollback. A `var` update made during a forming update
is temporary; the next forming update starts again from the last confirmed
snapshot. A confirmed update persists the new `var` value. Single
`chart.point` values follow this ordinary `var` rollback path, including field
mutation on the current point value.

Scalar, single chart-point value, scalar typed-array, same-local scalar-tree UDT
array, scalar map, and supported matrix `varip` declarations are supported as a
separate intrabar persistence path. The first forming update for a bar starts
from the confirmed snapshot. Later forming updates for that same bar seed
`varip` slots from the previous forming update. For supported array ids referenced by `varip` slots,
the runtime also copies the previous forming backing array contents, element
kind, and UDT element metadata, and advances the next array id past retained
ids. For supported map ids referenced by `varip` slots,
the runtime copies the previous forming backing map contents and advances the
next map id past retained ids. For supported matrix ids referenced by `varip`
slots, the runtime copies the previous forming backing matrix contents and
advances the next matrix id past retained ids. Ordinary `var`, non-`varip`
arrays/maps/matrices, drawing objects, outputs, request caches, callsite state,
and history reads stay on the confirmed rollback path. A confirmed update also
seeds from the latest forming `varip` slots before executing, then stores the
resulting values in the confirmed snapshot for the next bar.

Historical execution treats the supported `varip` subset like `var` because
historical bars have one committed evaluation. Local scalar declaration sites
inside `if`, `for`, `while`, and UDF bodies initialize only when first reached;
each lowered scalar UDF callsite has independent storage. Branch-local
scalar-array `varip` declaration sites initialize on first reach, but array
mutation inside UDFs remains rejected by the existing function side-effect
rules. Drawing object ids are rejected for `varip` before runtime because
retaining only an id would become dangling when the label, line, box, or table
object store rolls back. Tuples, non-scalar UDT arrays, and value families
outside the fixture-backed `varip` subset remain rejected with compatibility
diagnostics instead of being approximated.

## Current Status

Phase 7 defines the model and implements rollback for repeated forming updates.
Phase I closes the fixture-backed scalar and scalar typed-array `varip` subset
described in `docs/PHASE_I_AUDIT.md`, with later slices adding scalar map,
runtime-owned matrix, and same-local scalar-tree UDT array backing-store
handoff for `varip`. Phase H adds
fixture-backed alert forming event rollback. Realtime fixtures cover temporary
output rollback, alert event rollback, drawing-object lifecycle rollback for
labels, lines, boxes, and tables, `var` rollback, scalar, chart-point value,
scalar typed-array, same-local scalar-tree UDT array, scalar map, and
runtime-owned matrix `varip` intrabar persistence, stateful TA
callsite rollback inside conditional branches, array, map, and matrix rollback,
request provider immutability and cache rollback, and dynamic history reads
from confirmed history during forming updates.

Next work:

- broaden realtime fixtures for more stateful built-ins and nested scopes

## Observed realtime broker ticks

A forming or confirmed update supplies an observed close and OHLC range.
The [mid-bar seed](#joining-a-live-bar) handles earlier orders once at load.
The following rules apply to individual observations.
For pending market entries and closes, a same-timestamp update that expands
exactly one extreme uses that new high or low. First observations, unchanged
ranges and simultaneous high/low expansion use close. Price-condition orders
evaluate close. The two-sided fallback has no native qualification.
See [the scoped market-order correction](REALTIME_MARKET_EXTREME_AUDIT.md).
Supply the full observation sequence when its order matters. A cumulative
OHLC range cannot tell which prices occurred after an order was submitted.
Pending orders may execute even when `calc_on_every_tick=false`. A fill
callback and the normal tick share one script execution. An immediate close
settles after the script at the current mark. With `calc_on_order_fills`
enabled, that settlement makes the next observation eligible for a
calculation even if the strategy normally waits for confirmation.
`process_orders_on_close` also settles after the confirmed closing script.
See the [live comparisons](qualifications/v0.5.0-realtime.md) and
[earlier multi-order cases](LIVE_TICK_REFERENCE_AUDIT.md).


## Retention and requested-context qualification

Physical display pruning uses storage-relative indexes while Pine and delta bar
indexes remain absolute. Growing or clearing a retention limit does not move
an already pruned origin backwards; use replay plus snapshot reset to recover
expired output. Eligible requested expressions reuse a checkpoint before the
terminal requested bar; complex and dataset-end-dependent expressions retain
full evaluation. See [streaming expansion](STREAMING_EXPANSION_AUDIT.md) for
current verification, measured workloads and explicit remaining boundaries.
