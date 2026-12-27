# Stable release migration

## Moving from 0.4.1 to 0.5.0

Upgrade the wheel or rebuild all bindings from the same tag. Restart the
process before loading the new extension. Result schema 9, changes schema 4,
session schema 1 and host requirements schema 5 are unchanged.

- For an existing closed-history stream, keep the existing `seed` call.
  When the initial chart includes a live row, pass the whole chart to
  `seed_open` or WASM `seedOpen` on a fresh session. Include one clock per
  row if passing timestamps. Set the opening flag to false only when
  joining after the first tick. Initialize replicas from the new snapshot.
- Recompute saved forming previews. Historical state can change with the
  known endpoint, particularly for `barstate.islast`, `last_bar_index`
  and `calc_bars_count`. Scripts reading `timenow` on a realtime-only branch
  may need a clock even if they finish on closed bars without one.
- A live immediate close settles in the current broker snapshot. Expect
  account reads inside the closing script to retain their pre-fill values
  until the next execution. A fill callback and ordinary tick share one
  calculation. Keep repeated observations even when the price is unchanged.
- Match starting capital, execution options, fees, slippage and instrument
  metadata before comparing strategies. The optional [strategy settings
  object](REALTIME_MODEL.md#matching-the-charts-strategy-properties)
  overrides the first two groups. Include those settings in host cache keys.
  The core default of 1,000,000 is unchanged.

See the [release summary](releases/v0.5.0.md) and
[replay controls](qualifications/v0.5.0-realtime.md). The current
[distribution table](DELIVERY_SURFACES.md) covers Windows, Linux and both
macOS architectures. Older release notes below describe their own builds.

## 0.3.0 migration and release scope

This release has a unique identity: Cargo/CLI/WASM/Python module version
`0.3.0`, PEP 440 wheel version `0.3.0`, Git tag `v0.3.0`.
The official release assets are two optimized Python wheels, `manifest.json`,
and `SHA256SUMS`. Rust, CLI and WASM remain available through source builds;
their local acceptance binaries are not additional official download assets.

### Resource errors

Collection allocations and copies now share a deterministic allowance of
64 MiB per bar execution. Matrix kernels have an allowance of 100,000,000 work
units per bar execution. Requested evaluators share the parent's budget;
strategy rollback does not refund work already performed. Exhaustion produces
an `E_RESOURCE_BUDGET` runtime error before an oversized allocation or expensive
matrix phase proceeds. Hosts must handle the error rather than assume every
previously accepted workload will still run.

These count logical collection payload/copy bytes and matrix work, not process
RSS, all allocator activity, elapsed time, or total retained session memory.
They do not establish a long-session memory bound.

Rust callers can use `HistoricalRuntime::with_resource_limits` or
`RealtimeRuntime::with_resource_limits` with `ResourceLimits`; `None` disables
the corresponding allowance. Python, CLI and WASM use the defaults and do not
expose configurable limits in this release. Adapt large scripts or use a Rust
embedding when another allowance is required.

### Realtime time protocol

Seed/history bar timestamps must be strictly increasing. A new realtime bar
must be later than the last confirmed bar. Once a forming bar exists,
replacement and confirmation must use that same bar timestamp. Invalid input
is rejected before candidate execution and leaves the confirmed state and
revision intact. Validate an entire historical batch before sending it.

`time_close` now uses the selected chart/request timeframe. Fixed durations
preserve the host's bar-open offset; weekly/monthly closes use UTC calendar
buckets. Empty timeframe arguments resolve to the chart timeframe.
`timeframe.change` uses chart/request context. Supply accurate chart metadata
and requested datasets through the host-neutral interfaces. Exchange-session
and holiday-calendar fidelity beyond the named fixtures is not qualified.

### Supported delivery and remaining gaps

Python wheels target ordinary GIL-enabled CPython 3.10+ on Windows x86-64 and
glibc Linux x86-64 (`manylinux_2_17` / manylinux2014). macOS, ARM, musllinux and
free-threaded CPython are outside this release matrix.

The runtime implements a tested Pine subset. Strategy/broker behavior is
qualified for named frozen historical and realtime control cases, with explicit
unsupported capability errors. It is not blanket native live-Tick or arbitrary
strategy compatibility. Native visual geometry is also outside this scope.
Hull displayed-PnL residuals remain open (retained maximum 0.006690 USD).

The fresh fixed resource matrix passes all 216 trials and the original
budgets on the selected 0.3.0 implementation. Earlier failed matrices remain
preserved on their source pins. This finite workload does not establish an
indefinite-session or arbitrary-workload memory bound. Ordinary WMA/variance/ALMA remain O(L) in window length, and
whole-result materialization still has a cost proportional to retained output.

See [stable acceptance](STABLE_ACCEPTANCE_20261006.md) for source, build and comparison
evidence, and [the delivery ledger](DELIVERY_ROADMAP.md) for historical pins.
