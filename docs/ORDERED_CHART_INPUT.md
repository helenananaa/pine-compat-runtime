# Ordered chart input (`ordered-chart-input/1`)

Event charts such as bricks and ranges can derive several bars from one source
timestamp. The host builds those bars; the runtime executes them in the order
given. Without this contract, chart bars need strictly increasing times and a
repeated time fails with `duplicate bar time`.

## Indicators

Rust callers use `HistoricalRuntime::execute_ordered_chart(bars, closed,
execution_times)` on a fresh runtime. Python callers pass
`chart_closed=[...]` to `run_script` or `Program.run`. Check
`pine_compat.ORDERED_CHART_INPUT_CONTRACT` (Rust: `ORDERED_CHART_INPUT_CONTRACT`)
for `"ordered-chart-input/1"` before relying on it.

A call executes one immutable snapshot:

- Bar times are nondecreasing. Bars with equal times are distinct bars with
  their own `bar_index`, and history references (`close[1]`, `ta.*`) step
  across them.
- `closed` has one flag per bar. Confirmed bars form a prefix; the rest are
  previews. Preview bars run with `barstate.isconfirmed` false and
  `barstate.isrealtime` true, and they commit only inside this calculation.
  When previews change, the host recalculates the whole snapshot.
- `barstate.islast`, `session.islastbar` and `last_bar_index` refer to the
  final bar. `barstate.islastconfirmedhistory` is true on the final confirmed
  bar of the executed window (after any `calc_bars_count` skip).
- Optional execution clocks match the bars one to one. Requested contexts use
  each bar's own time, so bars that share a time read the same requested value.
- Strategies are refused: their fills need host-owned accounts (below).

Input errors use `E_ORDERED_CHART_INPUT` and are reported before execution
starts, so the runtime remains unused.

## External strategies

Strategies on ordered charts run with host-owned accounts (see
[external feedback](EXTERNAL_BROKER_V1.md)). Rust callers configure external
execution and then call `enable_ordered_external_chart()`. Python callers pass
`ordered_chart=True` to `Program.run_external` (capability
`EXTERNAL_ORDERED_CHART_SCHEMA_VERSION == 1`) or to
`Program.external_session(scheduled=True, ...)` (capability
`EXTERNAL_CHART_EVENT_SCHEMA_VERSION == 1`).

With the flag set:

- Successive chart bars may share a time.
- Each bar accepts up to `MAX_STRATEGY_OBSERVATIONS_PER_BAR` observations, as
  with `calc_on_every_tick`.
- Historical observations are not checked against the synthetic bar's OHLC;
  observation prices come from the source feed.
- A chart close does not bound when the next requested-context update may be
  observed.

The host still owns observation times, accounts and matching. Batch
`run_external(ordered_chart=True)` is close-only and rejects `execution_passes`
and `execution_schedule`. Streaming sessions feed bars through `begin_bar`,
`observe` and `commit_bar`; a session's batch `append` keeps strictly
increasing times.

`python/tests/test_ordered_chart_input.py`,
`python/tests/test_external_ordered_chart_contract.py`,
`python/tests/test_external_ordered_chart_events.py` and
`crates/pine-runtime/tests/ordered_chart.rs` pin this behavior.
