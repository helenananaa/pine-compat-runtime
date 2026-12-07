# Fixed historical horizon sessions

Available in official Python wheels starting with `0.3.1`:

```python
session = program.historical_session(
    bars, input_overrides=None, chart_symbol=None, chart_timeframe=None,
    request_bars=None, magnifier_bars=None, execution_times=None, session_windows=None,
)
saved = session.fork()
output = session.advance(target)  # exclusive cursor into supplied bars
cursor = session.cursor
```

The complete nonempty dataset is frozen and validated at construction. Only
bars advanced to the cursor execute. last_bar_index, last_bar_time, chart
endpoint metadata and last-bar flags refer to the fixed full execution horizon,
not the current prefix. No future OHLCV enters script evaluation.

Native strategy execution, requested data, magnifier, input overrides, session
windows and explicit clocks follow Program.run. Final output equals a full
batch with identical inputs. calc_bars_count skips the same leading inputs as
batch execution; cursors still refer to the original supplied dataset. A prefix
before that window has no outputs. All timestamps are integer milliseconds.

advance accepts a nonnegative integer from the current cursor through dataset
length. Invalid cursor requests leave the session usable. Move backwards by
using an earlier independent fork or rebuilding. Output dictionaries are owned
snapshots; later execution cannot change them. Forks share immutable inputs and
program data while cloning independent runtime state.

Execution errors disable further advance and fork, including attempts to read
output at the unchanged cursor. Recreate the session or use an earlier healthy
fork. Previously returned outputs and saved healthy forks remain valid.

## Extending the horizon

A host that follows newly closed bars can keep one session and execute only
those bars (development builds; unreleased):

```python
if program.history_extension_blocker is None:
    session.advance(len(bars))              # reach the current horizon
    session.extend(new_bars, execution_times=None)
    output = session.advance(len(bars) + len(new_bars))
```

The extension must follow the last bar in increasing time order, and the session
must have advanced to its horizon. Supply execution_times exactly when the
session was created with them. The horizon moves to the new last bar, and the
output equals one run over every bar.

That equality cannot hold when an earlier bar sees where the dataset ends or a
frozen input cannot grow with the bars. `Program.history_extension_blocker`
names the program-level reason (reads of last_bar_index, last_bar_time,
barstate.islast, barstate.islastconfirmedhistory, session.islastbar,
chart.right_visible_bar_time, any request.* call, or a positive
calc_bars_count). extend additionally refuses sessions with magnifier bars,
session windows, a chart bar calendar or standard OHLC prices. In either case
extend raises `E_HISTORY_EXTENSION_UNSUPPORTED` before any state changes; the
session stays usable at its cursor, and the host rebuilds over the complete
dataset instead.
A fork keeps its own horizon. Rust exposes the same check as
`history_extension_blocker` and the operation as
`HistoricalRuntime::extend_historical_dataset`.

Realtime updates use realtime_session. Acquisition, eviction, processes and
durable checkpoints belong to callers. Rust exposes set_historical_horizon
before execution; the existing historical_dataset iterator remains available
for scoped batch execution.
