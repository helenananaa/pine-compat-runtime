# Independent runtime delivery

The current release is **0.5.0**. It separates open-chart loading from
closed history, corrects realtime fill timing and adds chart strategy overrides.
Start with [upgrade guidance](releases/v0.5.0.md),
[qualification results](qualifications/v0.5.0.md),
[observed updates and remaining differences](qualifications/v0.5.0-realtime.md) and
[supported hosts](DELIVERY_SURFACES.md).

## Earlier releases

[0.4.1](releases/v0.4.1.md) corrected historical fills, sizing and HMA
warm-up. Its [native comparison](NATIVE_RECONCILIATION_20261227.md) and
[qualification results](qualifications/v0.4.1.md) retain their original pins.

[0.4.0](releases/v0.4.0.md) introduced ordered chart inputs, fixed-history
extensions and compact external appends. [0.3.3](releases/v0.3.3.md)
records its own resource and wheel qualification.

Version 0.3.2 adds native macOS arm64 and x86-64 Python wheels to the existing
Windows/Linux release matrix. Runtime semantics and schemas are unchanged from
0.3.1. See [release notes](releases/v0.3.2.md) and
[host-interface acceptance](HOST_INTERFACES_ACCEPTANCE_20261007.md).

The follow-up [host-interface resource measurements](HOST_INTERFACE_RESOURCES_20261007.md)
complete 32 installed-wheel trials and 80 complete outputs across Windows and
Linux, including 100k history + 10k tail inputs. Their correctness audit passes;
new-interface resource qualification remains `notEvaluated` until API-specific
budgets are frozen and evaluated. These measurements use the 0.3.1 release
wheels and do not extend the older resource matrix or qualify 0.3.2 resources.

[Stable acceptance](STABLE_ACCEPTANCE_20261006.md) records fresh optimized
compatibility builds, official wheel installation checks and the complete
216-trial resource matrix at unchanged budgets. [Migration](STABLE_MIGRATION.md)
defines timestamp/resource errors and the binding configuration boundary.
The earlier resource-growth release blocker is closed by fresh 0.3.0
evidence. Historical failures remain on their original pins below.

## Development after 0.3.0

1. Maintain this release: accept reproducible defects in supported scripts,
   fix them with a retained regression fixture and publish focused patch releases.
   Stop general release-blocking refactoring when the named gates pass.
2. Expand compatibility from concrete user scripts. Select one missing Pine or
   deterministic broker behavior, define a native reference/capability contract,
   implement it in the core and add cross-surface evidence before claiming support.
3. Optimize only a measured workload bottleneck, preserving full output and the
   existing budget. Window scans and full-result materialization are known costs;
   redesign them only when real usage justifies it.
4. Split the large runtime module incrementally when a behavior change needs the
   boundary. Keep market data, scheduling, persistence and CandleScope integration
   in external host adapters. More platforms or binary download surfaces require
   their own explicit build/install qualification.

These are independent follow-up choices, not unfinished prerequisites for this
scoped release. Unlisted Pine/strategy behavior, native live-Tick, full calendars,
visual geometry and Hull displayed-PnL residuals retain their documented limits.

## Earlier acceptance index (2026-10-01/02)

[Optimized delivery acceptance](OPTIMIZED_DELIVERY_ACCEPTANCE_20261001.md) and its
[machine-readable index](OPTIMIZED_DELIVERY_ACCEPTANCE_RESULTS.json) qualify
runtime `e73206f0c839e42811ba1375832c6a514f49ae2a` on Windows x86_64 and Ubuntu
22.04 x86_64 under WSL. Fresh optimized CLI, direct Rust consumers, installed
Python wheels and actual Node/WASM rerun fifteen frozen script/settings/control
cases. All 180 complete outputs agree across both platforms; retained native
comparators pass their named assertions. Both canonical gates and both retained
optimized wheels' 774 Python tests pass. No native data is recaptured.

[Performance resource follow-up](PERFORMANCE_RESOURCE_CLOSURE_20261002.md) and
its [result index](PERFORMANCE_RESOURCE_CLOSURE_RESULTS_20261002.json) close the
hash-pinned working-tree measurements based on `a0184633ae267be13aefda083a880ca7786f605c`.
All 216 selected trials complete and meet individual time/memory budgets:
144 unchanged Rust/WASM trials and 72 fresh Python trials after a collector-only
serialization repair. Resource acceptance remains **notPassed**: Linux Python
Pivot four-session forming/replacement/confirmation growth is 4.288/4.578/4.456,
above the original limit of four. The earlier Python serialization failure is
resolved; the remaining growth checks are explicitly retained.

All 540 complete live output files agree across surfaces, platforms and repeats;
108 stream-zero isolation comparisons and 180 known-dataset historical controls
match. Both canonical gates pass 7,047 Rust, 152 tooling and 776 installed-wheel
tests, including actual Node/WASM checks. Core and binary artifact hashes are
unchanged from V13; strict AST and receipt-hash checks qualify retained evidence.
The earlier 212-complete/four-timeout matrix and intervening failed candidates
remain preserved on their own source/artifact pins.

The `e73206f0` compatibility, native-reference and local prerelease installation
qualification above keeps its own artifacts and inputs. It does not automatically
qualify native-reference compatibility or prerelease installation for this
performance working tree.

A local optimized prerelease archive binds the source, 120 payload hashes,
schemas 9/4/1/1, frozen references and resource evidence. Fresh environments
installed the extracted wheels without network access; packaged CLI/Python/WASM
examples agree with an independent SMA oracle on both platforms. This is local
consumption qualification, not resource release acceptance or publication.

Hull displayed-PnL residuals remain open (maximum 0.006690 USD). Native live Tick,
native visual geometry, arbitrary Pine compatibility, indefinite resource bounds
and Linux environments outside the tested WSL profile remain unqualified. The
frozen plan retains its inherited debug/platform label; current execution scope
is defined by the new index and build provenance, without rewriting old pins.

## Source-specific qualification history

The checkpoint text below retains its original "current" and "open" wording.
Only the current-core acceptance index above defines today's status.

### Prior debug and offline intrabar checkpoints

[Offline intrabar/MTF acceptance](INTRABAR_MTF_ACCEPTANCE_20261001.md)
records the working-tree candidate based on `5c3ab3b6`, with a request-refresh
opening-context correction. Its source/patch/artifact hashes and event results
are indexed separately: six cases, 36 Rust/Python/actual-WASM replays and 4,392
full event snapshots agree. Both broker controls exercise two executions within
one host event. The full gate and independent state/hash audit pass.
Request refresh is a subsequent forming observation,
preserves the latest chart timestamp and cannot confirm chart history. The
prior committed-core matrix below retains its original source pin; its native
comparisons do not automatically qualify this patched candidate. Native live
Tick, long-session resources and optimized cross-platform delivery remain open.

[Unified core-script acceptance](CORE_SCRIPT_ACCEPTANCE.md) requalifies core
`5c3ab3b628b626619c34481d23f30dd002e362fe` on newly built Windows debug artifacts.
Five complete scripts, twelve unchanged script/settings cases, one Pivot
observer and two fee controls produce 90 primary complete outputs across direct
Rust, three CLI historical modes, installed Python and actual Node/WASM, with
zero cross-surface mismatches. Frozen native comparisons are rerun; both SSL
open-leg checks are repaired with independent read-only observers rather than
equating leg size to reversal transaction size. Core code is unchanged.

Use the [indexed results](CORE_SCRIPT_ACCEPTANCE_RESULTS.json) and
[frozen plan](CORE_SCRIPT_ACCEPTANCE_PLAN.json) for current source, parameters,
data boundaries, modes, output categories and artifact/reference hashes. Hull
displayed PnL residuals remain open (maximum 0.006690 USD). Native live Tick,
native drawing geometry, Linux reruns, long-session resource acceptance and
optimized distribution are not qualified by this matrix. SMC/Double Tap and
other cases outside it retain historical source-specific evidence.

The entries below preserve their original source/artifact pins and remaining
work at that checkpoint. A later repair or the current index supersedes an older
failure only for the named requalified fields. Their old "next" and "blocked"
statements are historical observations, not additional current-status entries.

[Reversal order quantity fix](REVERSAL_ORDER_QUANTITY_FIX_20260930.md)
repairs order/entry-alert transaction size across commission types. A fresh
full release gate passes. Six native fee-probe outputs and twelve complete
UT Bot GBPUSD historical outputs requalify the changed core; only order/alert
quantity fields change. Earlier receipts retain their recorded core pins;
their broader current-core and opening qualification is not carried forward
automatically. The preceding fee-type finding is resolved for the named path.

[Reversal commission-type finding](REVERSAL_FEE_TYPES_FINDING_20260930.md)
adds two fresh native cases: 464 plot cells and six closed allocations agree,
but percentage/per-contract reversal order receipts emit new exposure 30,000
instead of transaction size 105,000. All six outputs retain this unresolved
quantity failure. Correct order/fill-alert receipts and requalify before
claiming complete parity for these cases. Core pins are unchanged.

[Reversal input matrix expansion](REVERSAL_INPUT_MATRIX_EXPANSION_20260930.md)
adds three fresh native EURUSD four-hour cases, 696 plot cells and nine closed
allocations. With the preceding receipt, both initial directions and 25%/50%
partial closes qualify the fixed-fee reversal path. Nine complete outputs
agree across three modes. Core, CLI and preceding full-gate pins are unchanged.

[Partial-close reversal expansion](REVERSAL_PARTIAL_FEE_EXPANSION_20260930.md)
adds a fresh native EURUSD four-hour case with 232 plot cells and three closed
allocations. A single reversal fee is divided across 75,000 closing and 30,000
opening units. All three complete execution-mode outputs agree. Core and
qualified CLI pins remain unchanged; additional reversal inputs remain open.

[Price exit and fee expansion](PRICE_EXIT_FEE_EXPANSION_20260930.md) adds
three fresh EURUSD four-hour input cases, 696 plot cells and eight closed
allocations. Limit/stop execution order, partial sizing and fixed-fee
allocation match native output. Nine outputs agree across three modes;
core, CLI and preceding full-gate pins are unchanged.

[UT Bot GBPUSD four-hour/opening expansion](UT_BOT_GBPUSD_FOURHOUR_EXPANSION_20260930.md)
adds four native cases with 7,842 closed trades and 170,816 signal cells.
Twelve historical outputs agree across three modes. Four public-runtime
unconfirmed opening replays match native reversals at 1.32750 and leave
committed state intact; no native trade is dropped. This narrows one opening
boundary gap without qualifying general live Tick behavior. Core/CLI and
preceding full-gate pins remain unchanged. A newer Stoch draft was preserved.

[UT Bot ETHUSD four-hour expansion](UT_BOT_ETHUSD_FOURHOUR_EXPANSION_20260930.md)
adds four fresh native cases over 21,352 closed bars. All 7,053 trades,
170,816 signal cells and final open entries agree in twelve complete outputs.
Closed OHLCV histories match exactly; report minutes map to UTC+8 timestamps.
Core/executable and preceding full-gate pins remain unchanged. A concurrently
changed WMA editor draft was preserved; temporary chart objects were removed.
Next: broaden market coverage and collect remaining native order controls.

[UT Bot ETHUSD daily expansion](UT_BOT_ETHUSD_DAILY_EXPANSION_20260930.md)
adds four native cases over 3,782 closed daily bars, matching 1,206 trades,
30,256 signal cells and all last open entries across twelve mode outputs.
An incomplete HA export was rejected and recaptured; three exact closed
volume revisions are recorded and bounded for the volume-independent source.
Core/executable and preceding full-gate source pins remain unchanged.
Next: broaden intraday complete-script coverage and native order controls.

[UT Bot ETHUSD weekly expansion](UT_BOT_ETHUSD_WEEKLY_EXPANSION_20260930.md)
adds four independent native parameter cases over 540 closed weekly bars.
Default, sensitivity 2, ATR 14 and Heikin Ashi match 160 closed trades,
4,320 signal cells and all final open entries. Twelve complete outputs agree
across three modes. No core change is needed; the preceding completed gate's
source/executable pins remain verified. Next: daily history and additional
unit-point-value markets. Native styles/equity/forming PnL and live ticks
are outside this receipt; existing monetary and order-type gaps remain open.

[Partial-close fee expansion](PARTIAL_CLOSE_FEE_EXPANSION_20260930.md)
adds new v5 fixed-fee short, v5 per-contract-fee long and v6 percent-fee
short native controls. A 25-percent E1 close followed by one close-all
matches all three allocations and 29 plot fields in nine mode outputs.
Remaining entry fees and the single close-all fee allocation agree with
the current core. The core patch/executable retain the preceding full-gate
hashes; that gate and its twelve full Hull / equity / SSL receipts were
revalidated, with no new gate run or semantic repair needed in this round.
Next: additional complete public scripts across unit-point-value symbols
and periods. Limit/stop/repeated partial fills, reversals, non-unit point
values, full Hull monetary display and older stale-tab cleanup remain open.
[Pyramiding commission / profit repair](PYRAMIDING_COMMISSION_PROFIT_FIX_20260930.md)
adds three official EURUSD 4h controls: cash-fee long/short and percent-fee
short, each with two differently sized entries closed separately. All 21
fields match in nine mode outputs. Individual profits include entry and
estimated exit fees; individual percentages include entry commission in
capital, and total open percentage uses net realized equity. Absent closed
percent is zero. Twelve full Hull / equity / SSL outputs remain byte-identical.
Current full gate passes with 1,988 runtime, 242 CLI and 774 installed-wheel
tests. This round's original draft/chart were restored and temporary tab
closed. Partial closes, cash-per-contract/v6 fee controls, non-unit point
values, full Hull monetary display and older stale-tab cleanup remain open.
[Open-trade profit field repair](OPEN_TRADE_PROFIT_FIELDS_FIX_20260930.md)
matches v5 long/short and v6 short official controls in nine mode outputs,
including all native zeros at absent integer indices. Individual percentage
uses the signed, tick-normalized profit. Twelve complete Hull / equity / SSL
outputs remain byte-identical to the marking candidate. Full release gate
passes with 1,987 runtime, 242 CLI and 774 installed-wheel tests. Fee-bearing
and pyramiding profit controls, native trade monetary display and the old
browser sampling-tab cleanup remain open.
[Half-tick marking repair](HULL_HALF_TICK_MARK_FIX_20260930.md) follows
independent native long/short controls and removes the three HL2 equity
residuals. Full-history equity now agrees within 6.6e-9 USD; nine Hull mode
outputs retain matching plots and trade time/price/quantity, with all three
surviving positions checked. Nine budget controls and two SSL guards pass.
The complete release gate passes with 1,986 runtime, 242 CLI and 774
installed-wheel tests. Native monetary display, unopened-trade zero/null and
independently untested per-trade profit-percent marking remain open.
[Percent budget rounding repair](HULL_PERCENT_BUDGET_FIX_20260930.md)
matches nine independent native controls in 27 mode executions and removes
the original Hull HL2 trade-265 one-unit residual. Full-history Close/HL2/HLC3
trade quantities, plots and surviving positions agree; realized net profit
matches the native probe within 4e-9 USD. Two SSL guards remain byte-identical.
The current release gate passes, including 1,985 runtime, 242 CLI and 774
installed-wheel tests. Three half-tick equity marks and native monetary display
differences were unqualified in that receipt; the marking gap is addressed above.
[Hull sizing magnitude controls](HULL_SIZING_MAGNITUDE_CONTROLS_20260929.md)
add four native entry controls and a v5 quantity-helper capture. Native results
support rounding the percentage budget to ten significant digits; fixed
three-decimal rounding is contradicted. Fifteen unchanged-core executions
agree across modes and preserve four boundary residuals. Candidate repair and
full-history requalification are next; no new core qualification yet.
[Hull first-entry sizing controls](HULL_FIRST_ENTRY_SIZING_BOUNDARY_20260929.md)
now reproduce the one-unit residual without reversal or earlier trades.
Four native capital controls bracket the quantity change between .70849 and
.70851; twelve local modes agree. Budget rounding fits the observations but
needs magnitude/percentage/direction controls before a general core repair.
[Hull v4 native equity diagnostic](HULL_CURRENT_CORE_EQUITY_PROBE_20260929.md)
replays three frozen source settings in nine current-core modes, with identical
old outputs and the one-unit HL2 quantity residual still present. A new native
probe now shows equity/net profit agreement before trade 265; position sizing
diverges first, and realized net profit diverges only after that trade closes.
This supersedes the hidden-ledger hypothesis and directs the next investigation
to isolated percent-of-equity sizing controls. It adds diagnostic evidence,
not full qualification or a core repair.
[BTCUSD weekly second Hull 55 / 57](SSL_HYBRID_BTCUSD_WEEKLY_SECOND_HULL_20260929.md)
qualifies two odd lengths across the original sqrt rounding boundary, with
60/63 initial missing bars and 555/552 second-MA values. All 4,709/4,704
observations match, including 9/7 dots. Inputs isolate length on equal bars;
60 closed trades, 34 explicit exits and five surviving longs match per case.
Native closed records and open execution fields agree across captures; current
open valuation differences remain raw and recorded. Six modes pass; no repair.
[BTCUSD weekly second T3 and cross dots](SSL_HYBRID_BTCUSD_WEEKLY_CROSSDOTS_20260929.md)
extends the daily configuration to 615 confirmed weekly bars with equal native
Inputs. All 4,469 observations, three dots and 612 missing positions match;
60 closed trades, 34 explicit exits and five surviving long entries agree.
Final position is 0.00715 BTC at 77,672.10; native history gaps are retained.
Three complete mode outputs agree. No new core repair; source gate reused.
[BTCUSD second T3 and cross dots](SSL_HYBRID_BTCUSD_CROSSDOTS_20260929.md)
extends the same complete strategy settings to a fresh BTCUSD daily capture.
33,900 observations, all 66 dots and 4,220 missing positions match on 4,286
confirmed bars; 420 closed trades, 266 explicit exits and a flat position agree.
Native quantity precision 6 gives zero quantity differences. All three mode
outputs are byte-identical. No new core repair; unchanged-source gate reused.
[ETHUSD cross dots off / on](SSL_HYBRID_ETHUSD_CROSSDOTS_20260929.md)
adds two fresh captures isolating one plotting switch on identical 3,781 bars.
All 54 enabled dots and every blank position match; disabled output is entirely
missing. Duplicate native Plot columns are separated by verified header position.
29,794/29,848 total observations match; both retain 460 closed trades, 263
explicit exits and flat positions. All six mode runs pass; no new core repair.
[ETHUSD original second TEMA / T3](SSL_HYBRID_ETHUSD_SECOND_MA_TEMA_T3_20260929.md)
adds two fresh numeric-output captures on identical 3,781 confirmed bars.
30,031/29,794 observations, 3,724/3,487 second-MA values and 57/294 initial
missing bars match. Original secondary TEMA references the primary length-20
EMA chain despite second input 50; this source behavior is preserved explicitly.
T3 uses length 50 / factor 0.7. Both match 460 closed trades, 263 explicit exits
and flat positions; six mode runs pass. No new core repair; gate reused.
[ETHUSD optional second VWMA / RMA](SSL_HYBRID_ETHUSD_SECOND_MA_VWMA_RMA_20260929.md)
adds two fresh native numeric-output captures with primary CF RMA20 fixed.
Each matches 30,039 observations, including 3,732 second-MA values and 49
initial missing bars, on identical 3,781 confirmed bars. Native inputs differ
only in second MA type; native trades and local strategy objects are identical.
Both match 460 closed trades, 263 explicit exits and flat positions. Six mode
runs pass; no new core repair. This directly qualifies the enabled second plot.
[ETHUSD daily enabled VWMA / RMA](SSL_HYBRID_ETHUSD_DAILY_CF_VWMA_RMA_20260929.md)
adds two fresh full-script CF type captures on identical 3,781 confirmed bars.
Each matches 26,307 observations; 479/460 closed trades, 315/263 explicit exits
and long 0.0209 ETH/flat positions agree. Full native Inputs differ only in
CF type; each direction column changes at 544 bars. Quantity precision 4
gives zero quantity differences. Six mode runs pass; no new core repair.
[ETHUSD daily / weekly Kijun and T3](SSL_HYBRID_ETHUSD_T3_CROSS_PERIOD_20260929.md)
adds two fresh native captures with equal input panels and quantity precision 4.
26,117/3,430 observations, 245/43 confirmed closed trades, 223/39 explicit
exits and flat/short 0.0312 ETH positions match on 3,781/540 confirmed bars.
All six runs pass, with three identical mode outputs per case. Weekly raw
forming-period records are retained; two old shorts survive at the confirmed
boundary. No new core repair; unchanged-source full gate reused.
[Crypto precision and BTCUSD T3](SSL_HYBRID_CRYPTO_PRECISION_AND_T3_20260929.md)
adds a fresh Kijun30/T3 native capture: 29,652 observations, 249 closed
trades, 215 explicit exits and final long 0.000747 BTC match on 4,286 bars.
Two older BTC/ETH daily HMA30 captures now also match quantities exactly
and display PnL/commission within 0.005 using explicit precision 6/4 on
the current core. All nine mode runs pass; one new capture, two reruns.
The BTC entry-value helper respects native ten-significant-digit rounding;
price, quantity and PnL bounds remain unchanged. No new core repair.
[EURUSD daily exit settings](SSL_HYBRID_FX_EURUSD_DAILY_EXIT_PARAMETERS_20260929.md)
extend full-script coverage to disabled TP/SL and fixed-stop branches.
Both match 99,932 observations on identical 14,326 confirmed bars; closed
trades 190/193, explicit exits 0/177 and final shorts -435/-86 agree.
All three modes match; no new core repair. Both switches differ between
cases, so this pair is not an isolated single-parameter causal comparison.
[Enabled T3 across markets and periods](SSL_HYBRID_T3_CROSS_MARKET_20260929.md)
extends factor 0.7 / length 20 to GBPUSD four-hour and EURUSD weekly.
149,072/19,999 observations, 1,162/45 closed trades, 1,099/43 explicit exits
and both final flat positions match on 21,346/2,907 confirmed bars.
Direction startup includes 116 missing bars. All three modes agree; no new repair.
[Tilson T3 factor 0.3 / 0.9](SSL_HYBRID_FX_EURUSD_DAILY_T3_FACTORS_20260929.md)
adds two EURUSD daily full-script settings on identical 14,326 confirmed bars.
99,932 observations each, 170/192 closed trades, 162/184 explicit exits and
short -442/-216 positions match. A forming-period factor-0.9 exit is retained
and separated from confirmed history. All three modes agree; no new core repair.
[Enabled CF TEMA / Tilson T3 filters](SSL_HYBRID_FX_EURUSD_DAILY_CF_FILTERS_20260929.md)
add two EURUSD daily full-script settings on identical 14,326 confirmed bars.
100,046/99,932 observations, 574/193 closed trades, 251/188 explicit exits
and final short -43/-86 positions match. Startup direction NA positions
59/116 are retained; all three modes agree. No new core repair; gate reused.
[Kijun cross-market captures](SSL_HYBRID_KIJUN_CROSS_MARKET_20260929.md)
extend length 30 / divider 3 to GBPUSD four-hour and EURUSD weekly histories.
On 21,346/2,907 confirmed bars, 149,262/20,189 observations match, including
29 initial NA positions; closed trades 5,166/155, explicit exits 1,538/39
and final flat/short -432 positions match. All three modes agree.
The weekly open-price comparator now uses the existing numeric tolerance;
its observed difference is 2.22e-16. No new core repair; source gate reused.
[EURUSD daily Kijun v2 divider captures](SSL_HYBRID_FX_EURUSD_DAILY_KIJUN30_HL2_20260929.md)
qualify length 30 with divider 1/3 (30/30 versus 30/10 extrema windows).
Each matches 100,122 observations on identical 14,326 confirmed bars,
including 29 initial NA positions. Closed trades are 494/854, explicit
exits 211/226, and final shorts -43/-42. Three modes agree. The divider
changes 13,976 baseline/SSL1 positions; other native inputs agree.
No new core repair; identical-source gate reused. Forming sessions and
native live ticks remain outside scope.
[EURUSD daily MF parameter captures](SSL_HYBRID_FX_EURUSD_DAILY_MF_PARAMETERS_20260929.md)
extend feedback-on coverage to beta 0.2 / weight 0.5 and beta 0.8 / weight 0.8.
Each matches 100,180 observations on 14,326 confirmed bars; closed trades
are 187/564, explicit exits 156/276 and final shorts -217/-43. All three
modes agree. Each single-parameter change affects 14,325 baseline/SSL1
positions relative to the reverified native control on identical OHLCV.
Beta 0.2's forming-day exit is excluded and its entry restores the confirmed
boundary position. No new core repair; identical-source gate reused.
[EURUSD daily MF feedback captures](SSL_HYBRID_FX_EURUSD_DAILY_MF30_HL2_20260929.md)
qualify both original feedback branches at length 30, HL2, beta 0.8 and
weight 0.5. Each matches 100,180 observations on identical 14,326 confirmed
bars, including initialization at bar 0; closed trades are 654/454 and
explicit exits 263/271. Three modes agree; feedback changes 14,325
baseline/SSL1 positions. Forming-day/live-tick behavior remains outside
scope. No new core repair; identical-source gate reused.
[EURUSD daily EDSMA two-/three-pole captures](SSL_HYBRID_FX_EURUSD_DAILY_EDSMA30_HL2_20260929.md)
qualify both original recursive-filter branches at baseline length 30,
source HL2 and filter length 20. Each matches 100,180 nonblank observations
on identical 14,326 confirmed bars, including its 30 initial zero values.
Closed trades are 524/514, explicit exits 276 each, and final shorts -43/-42.
All three modes agree. Native-qualified parameter sensitivity covers 14,296
changed baseline/SSL1 positions. Forming-day calculations remain outside scope.
No new core repair; identical-source full gate is reused.
[GBPUSD and EURUSD daily McGinley captures](SSL_HYBRID_FX_DAILY_MCGINLEY30_HL2_20260929.md)
qualify another original recursive baseline family at length 30, source HL2,
with the original JMA SSL2 Power 2. On 14,321/14,326 confirmed bars,
100,087/100,122 nonblank observations match; closed trades are 193/187,
explicit exits 162/151, and cutoff short positions -74/-216. Leading NA
positions and first baseline bar 29 are checked. All three modes agree.
EURUSD's one forming-day exit is excluded explicitly; its original entry
row identifies one of the three confirmed surviving entries.
Native OHLCV revisions are recorded. No new core repair; source gate reused.
[GBPUSD and EURUSD daily JMA captures](SSL_HYBRID_FX_DAILY_JMA30_POWER2_HL2_20260929.md)
extend JMA 30 HL2, Phase 3, Power 2 to two additional currencies and daily
history. On 14,321/14,326 confirmed bars, 100,145/100,180 nonblank chart
observations match. Each has 484 closed trades and one open entry; explicit
exits are 295/293 and final shorts are -37/-43 at native entry prices.
Startup and all three historical modes match. Each uses its own native
OHLCV calendar; forming-day calculations remain outside scope.
No new core repair; identical-source full gate is reused.
[AUDUSD four-hour JMA Phase captures](SSL_HYBRID_FX_AUDUSD_FOURHOUR_JMA_PHASE_20260929.md)
qualify Phase -101 and 101 at Power 2, length 30, source HL2, covering
both original phase-ratio outer branches. Each matches 149,320 nonblank
observations on identical 21,346 confirmed bars; closed trades are
2,841/3,455 and explicit exits 1,831/2,085. Startup from bar zero and
flat cutoff positions match. All three historical modes agree per case.
Phase 101's five new shorts on the forming bar are explicitly excluded.
No new core repair; identical-source full gate is reused.
[New AUDUSD four-hour JMA captures](SSL_HYBRID_FX_AUDUSD_FOURHOUR_JMA30_HL2_20260929.md)
qualify Power 1 and 2 at Phase 3, length 30, source HL2 on identical 21,345
confirmed bars. Each matches 149,313 nonblank observations; closed trades
are 2,229/3,122 and explicit exits 1,629/1,990. Startup at bar zero and
cutoff positions (-66/+655) match. Three historical modes agree per case.
Power 2's five forming-bar exits and ten new entries are excluded explicitly;
confirmed boundary longs are derived from their original entry rows.
No new core repair; identical-source full gate is reused.
[New AUDUSD weekly VAMA captures](SSL_HYBRID_FX_AUDUSD_WEEKLY_VAMA30_HL2_20260929.md)
qualify windows 60 and 20 on identical 2,907 confirmed bars: 20,071/20,189
nonblank observations, 55/120 confirmed closed trades, 33/52 explicit exits,
and five surviving entry records per setting match. Three historical modes
agree in each case. Window 20's current-week reversal/new shorts are outside
the confirmed cutoff; its surviving long entries are derived explicitly
from the native rows closed this forming week. Native startup is bar 59/29.
No new core repair; verified identical source reuses the passing full gate.
[UT Bot v4 current-core requalification](UT_BOT_CURRENT_CORE_REQUALIFICATION_20260929.md)
adds fresh execution evidence for twelve preserved native settings across
EURUSD four-hour, AAPL daily and weekly: default, sensitivity 2, ATR14 and
Heikin Ashi. All 36 historical mode outputs remain byte-identical, and
fresh native signal/trade comparisons pass. The original host adapters
rebuild their provider CSVs exactly; external data stays outside the core.
These reuse original Chrome captures from 2026-09-27, with source/capture
hashes and new CLI/source receipts. No new core fix or gate rerun was needed.
New Chrome captures qualify AUDUSD VAMA 30 HL2 with volatility window 60
on [four-hour](SSL_HYBRID_FX_AUDUSD_FOURHOUR_VAMA30_VOL60_HL2_20260929.md)
and [daily](SSL_HYBRID_FX_AUDUSD_DAILY_VAMA30_VOL60_HL2_20260929.md)
history: 149,130/99,934 chart observations, 2,067/336 closed trades,
five/four open entries, and 1,400/200 explicit exits match. Native and
local startup is bar 59 in both cases, covering a volatility window larger
than baseline length. Three historical modes agree. No new core fix was
needed; identical current source reuses the passing VAMA full gate.
[Nine earlier native cases were actually rerun](SSL_HYBRID_EXTREMA_REQUALIFICATION_20260929.md)
on this extrema patch in all three modes, with fresh native comparisons.
All complete outputs remain byte-identical. This includes the seven USDJPY
four-hour/daily/weekly cases and AUDUSD four-hour TEMA/LSMA. Original
captures/receipts are preserved separately from the new source receipts.
The [FX:AUDUSD VAMA 30 HL2 comparison](SSL_HYBRID_FX_AUDUSD_FOURHOUR_VAMA30_HL2_20260929.md)
and [volatility lookback 20 comparison](SSL_HYBRID_FX_AUDUSD_FOURHOUR_VAMA30_VOL20_HL2_20260929.md)
qualify two more complete original-script settings on identical confirmed
bars. Each matches 149,248 chart positions; closed trades are 3,890/2,964
and explicit exit fills 2,112/1,914. A core extrema fix removes the extra
9/19-bar finite-source warmup delay; three historical modes agree in each
case. Fresh full verification passes, including 1,984 runtime and 242 CLI
tests, WASM Node, 130 tool tests, host parity, and 774 wheel tests.
Older reports retain their recorded source versions. The original USDJPY
artifact audit remains a broker-patch record; the new requalification
report supplies fresh execution evidence for the current extrema source.
The [FX:AUDUSD four-hour LSMA 30 HL2 comparison](SSL_HYBRID_FX_AUDUSD_FOURHOUR_LSMA30_HL2_20260929.md)
expands the linear-regression baseline branch: 149,248 chart positions,
3,185 closed trades, five open entries, and 2,075 explicit exit fills match
on 21,344 confirmed bars. Three historical modes agree. TEMA 30 reproduces
the preceding 3,452-trade output byte-for-byte on identical confirmed bars.
No new core fix was needed; verified unchanged source reuses the full gate.
The [FX:AUDUSD four-hour TEMA 30 HL2 comparison](SSL_HYBRID_FX_AUDUSD_FOURHOUR_TEMA30_HL2_20260929.md)
expands symbol coverage: 149,018 chart positions, 3,452 closed trades,
five open entries, and 2,031 explicit exit fills match on 21,344 confirmed
bars. Three historical modes agree. No new core change was needed;
current HEAD, core diff, and artifact hashes reuse the preceding full gate.
The [USDJPY coverage matrix](SSL_HYBRID_USDJPY_COVERAGE_20260929.md) groups
seven independently captured historical cases with an artifact/hash audit
for the recorded broker patch preceding the VAMA extrema update.
The [FX:USDJPY weekly TEMA 30 HL2 comparison](SSL_HYBRID_FX_USDJPY_WEEKLY_TEMA30_HL2_20260929.md)
extends weekly coverage: 19,952 chart positions, 28 closed trades, and 24
explicit exit fills match on 2,906 confirmed bars from the native 1971 start.
Weekly session dates and warmup are checked. Three historical modes agree;
unchanged source hashes reuse the preceding full-gate receipt.
The [FX:USDJPY daily TEMA 30 HL2 comparison](SSL_HYBRID_FX_USDJPY_DAILY_TEMA30_HL2_20260929.md)
expands timeframe coverage: 99,822 chart positions, 134 closed trades, and
77 explicit exit fills match on 14,316 confirmed bars from the native 1971
history start. Daily session dates and warmup are checked. Three historical
modes agree; unchanged source hashes reuse the preceding full-gate receipt.
The [FX:USDJPY four-hour TEMA 30 HL2 comparison](SSL_HYBRID_FX_USDJPY_FOURHOUR_TEMA30_HL2_20260929.md)
extends three-layer EMA warmup: 149,025 chart positions, 768 closed trades,
and 507 explicit exit fills match on 21,345 confirmed bars. DEMA 30 on the
same bars retains 658 trades and its preceding output byte-for-byte despite
two volume revisions. Three historical modes agree; core hashes are unchanged.
The [FX:USDJPY four-hour DEMA 30 HL2 comparison](SSL_HYBRID_FX_USDJPY_FOURHOUR_DEMA30_HL2_20260929.md)
extends nested-EMA execution and warmup coverage: 149,141 chart positions,
658 closed trades, and 480 explicit exit fills match on 21,345 confirmed bars.
EMA 30 on the same bars retains 470 trades and its preceding output byte-for-byte.
Three historical modes agree; unchanged core hashes reuse the full-gate receipt.
The [FX:USDJPY four-hour EMA 30 HL2 comparison](SSL_HYBRID_FX_USDJPY_FOURHOUR_EMA30_HL2_20260929.md)
expands the baseline algorithm: 149,255 chart positions, 470 closed trades,
and 319 explicit exit fills match on 21,345 confirmed bars. HMA 30 on the
same new bars still gives 892 trades and its prior byte-identical output.
Three historical modes agree; unchanged core hashes reuse the preceding full gate.
The [FX:USDJPY four-hour HMA 30 HL2 comparison](SSL_HYBRID_FX_USDJPY_FOURHOUR_HMA30_HL2_20260929.md)
matches 149,241 chart positions, 892 closed trades, and 581 explicit exit
fills on 21,345 confirmed bars. HMA 20 yields 1,088 closed trades on these
same frozen bars and retains its prior output byte-for-byte despite two
volume revisions. Three historical modes are byte-identical; current core
and CLI hashes match the preceding complete gate, with no new core change.
The [FX:USDJPY four-hour HMA 20 HL2 comparison](SSL_HYBRID_FX_USDJPY_FOURHOUR_HMA20_HL2_20260929.md)
extends the unchanged strategy to a JPY account and three-decimal price grid.
It matches 149,285 chart positions, 1,088 closed trades, and 592 explicit
exit fills on 21,345 confirmed bars. Positive explicit quantities rounded
to zero can now close opposite exposure at their eligible fill, retaining
pending-entry exits and OCA effects. Three historical modes and prior
GBPUSD/EURUSD HMA 20/30 regression outputs are byte-identical. The full
verification gate passes, including 1,983 runtime and 774 fresh-wheel tests.
The [FX:GBPUSD four-hour HMA 30 HL2 comparison](SSL_HYBRID_FX_GBPUSD_FOURHOUR_HMA30_HL2_20260929.md)
matches 149,234 chart positions, 3,721 closed trades, five open entries,
and 2,193 explicit exit fills on 21,344 confirmed bars. It repairs fixed
exit touches at chart extremes affected by binary roundoff while preserving
real sub-tick misses. HMA 20 yields 4,731 closed trades on the same bars;
three historical modes are byte-identical, and prior GBPUSD/EURUSD cases
remain byte-identical. Runtime and CLI suites pass 1,980 and 242 tests.
The [FX:GBPUSD four-hour HMA 20 HL2 comparison](SSL_HYBRID_FX_GBPUSD_FOURHOUR_HMA20_HL2_20260929.md)
adds a second FX strategy symbol: 149,278 chart positions, 4,731 closed
trades, five open entries, and 2,268 explicit exit fills agree on 21,344
confirmed bars. The forming September 29 bar is excluded. Three historical
modes are byte-identical after rebuilding the current CLI; no core change
was needed for this case.
The [FX:EURUSD four-hour HMA 30 HL2 comparison](SSL_HYBRID_FX_EURUSD_FOURHOUR_HMA30_HL2_20260927.md)
matches 149,192 chart positions, 3,603 native closed trades, five open entries,
and 2,150 explicit exit fills on 21,338 confirmed bars. HMA 20 produces
4,645 closed trades on the same frozen bars; three historical modes are
byte-identical. The two native exports have 54 revised numeric OHLCV fields,
so each comparison uses the bars captured with its own setting.
The [FX:EURUSD four-hour HMA 20 HL2 comparison](SSL_HYBRID_FX_EURUSD_FOURHOUR_HMA20_HL2_20260927.md)
matches 149,236 exported chart positions, 4,645 native closed trades, and
five open entries on 21,338 confirmed bars. It repairs exact FX tick touches,
FIFO allocation, and marketable gap-exit priority. HMA 30 gives 3,603 closed
trades on the same bars; three historical modes are byte-identical.
The [generic source-input follow-up](GENERIC_SOURCE_INPUT_EXPANSION_20260927.md)
adds host overrides for `input(close)`-style series-float inputs and reconciles
stale broker snapshots. This local check does not expand native parity scope.
The [SSL Hybrid `hl2` source comparison](SSL_HYBRID_SOURCE_BTCUSD_DAILY_20260927.md)
extends the unchanged Pine v5 strategy on `COINBASE:BTCUSD` daily history.
All 29,682 nonblank native chart positions match across 4,284 confirmed bars;
475 closed trade identities, dates and displayed prices plus five open entries
agree. The source changes channel values but leaves this run's trades unchanged.
Batch, incremental and realtime-history results are byte-identical.
The [SSL Hybrid baseline-length 30 comparison](SSL_HYBRID_LENGTH30_BTCUSD_DAILY_20260927.md)
uses the same symbol and timeframe with a parameter that changes the trade
path: 868 native closed trades and two open entries agree in identities, dates
and displayed prices, alongside 29,814 matching nonblank chart positions.
All three historical execution modes produce identical JSON.
The [BTCUSD weekly HMA 30 HL2 comparison](SSL_HYBRID_LENGTH30_HL2_BTCUSD_WEEKLY_20260927.md)
extends the same unchanged script to 614 confirmed weekly bars. All 4,124
native chart positions, 115 closed trades, and five open entries match,
including displayed quantity. Three historical modes are byte-identical.
The [BTCUSD weekly HMA 20 HL2 comparison](SSL_HYBRID_LENGTH20_HL2_BTCUSD_WEEKLY_20260927.md)
adds a trade-path-changing parameter on the same symbol and timeframe. All
4,168 chart positions, 168 closed native trades, and two open entries match,
including displayed quantity. HMA 30 produces 115 closed trades on the same
frozen bars; three historical modes are byte-identical.
The [ETHUSD weekly HMA 20 HL2 comparison](SSL_HYBRID_LENGTH20_HL2_ETHUSD_WEEKLY_20260927.md)
checks that parameter on a second crypto symbol. All 3,643 chart positions,
148 closed trades, and two open entries match, including displayed quantity.
HMA 30 produces 98 closed trades on the same frozen bars; three historical
modes are byte-identical.
The [FX:EURUSD weekly HMA 20 HL2 comparison](SSL_HYBRID_FX_EURUSD_WEEKLY_HMA20_HL2_20260927.md)
extends the unchanged strategy to forex from the first 1971 chart bar.
All 20,212 exported chart positions and 170 confirmed-week closed trades
match. Five entries carried into the forming week match, while that week's
five exits and five new entries remain outside confirmed-history scope.
Three historical modes are byte-identical.
The [ETHUSD daily HMA 30 expansion](SSL_HYBRID_LENGTH30_ETHUSD_DAILY_20260927.md)
checks the same unchanged script and parameter on a second Coinbase crypto
symbol. All 26,279 exported nonblank chart positions and the identities, dates,
and displayed prices of 786 native closed trades plus four open entries agree.
The three historical modes again produce byte-identical JSON.
The [ETHUSD weekly HMA 30 expansion](SSL_HYBRID_LENGTH30_ETHUSD_WEEKLY_20260927.md)
checks the same unchanged source and parameter on 539 confirmed weekly bars.
All 3,599 exported nonblank chart positions and 98 closed trades plus two
open entries agree, including displayed quantity. A conditional `ta.cross*`
call-history defect was repaired; three historical modes are byte-identical.
The [ETHUSD weekly HMA 30 HL2 comparison](SSL_HYBRID_LENGTH30_HL2_ETHUSD_WEEKLY_20260927.md)
changes both source-dependent channels across 506 confirmed bars each. All
3,599 native chart positions and 98 closed trades plus two open entries match;
the closed trade path is unchanged from the close-source control on the same
bars. Three historical modes are byte-identical.
The [UT Bot AAPL weekly comparison](UT_BOT_AAPL_WEEKLY_EXPANSION_20260927.md)
extends the same unchanged strategy to a second stock timeframe. Four settings,
including ATR-14 and Heikin Ashi signals, match 974 native closed trades and
19,120 Buy/Sell signal positions. The later Heikin Ashi chart export records a
revision to the final weekly volume; time and OHLC remain identical.
The [UT Bot AAPL daily expansion](UT_BOT_AAPL_DAILY_EXPANSION_20260927.md)
checks a stock symbol across four original-script input settings. All 5,056
native closed trades and 92,264 Buy/Sell signal positions agree from the first
1980 exported bar. Market fills now snap to the host chart's price grid;
batch, incremental, and realtime-history outputs agree for each case.
The [UT Bot EURUSD four-hour expansion](UT_BOT_FX_FOURHOUR_EXPANSION_20260927.md)
checks a second unchanged v4 strategy on 21,338 forex intraday bars. Four
input settings, including a host-supplied Heikin Ashi request, match 7,819
native closed trades, four open entries, and 170,704 Buy/Sell signal positions.
Batch, incremental, and realtime-history JSON agree for each case.
The [EURUSD four-hour State EMA comparison](STATE_EMA_FX_FOURHOUR_EXPANSION_20260927.md)
checks the unchanged public v6 indicator from its first 2013 chart bar through
21,338 intraday bars. Four independently exported state/source settings match
682,750 numeric cells; batch, incremental, and realtime-history JSON agree
for every setting.
The [Hull Suite ETHUSD daily expansion](HULL_ETH_DAILY_EXPANSION_20260927.md)
compares the unchanged public v4 strategy across default long-only, both-direction,
and EHMA both-direction inputs. All 358 closed native trades and 22,308 numeric
plot values agree within export precision. A v4 EMA quotient-length admission
gap was repaired; batch, incremental, and realtime-history outputs agree for
the EHMA case.
The [Hull Suite EURUSD four-hour expansion](HULL_FX_FOURHOUR_EXPANSION_20260927.md)
adds forex and intraday coverage, including THMA and length 89. Four native
settings match 2,566 closed trades and 170,180 numeric plot cells; the THMA
cases are identical across three historical execution modes.
The [Hull Suite source-input expansion](HULL_FX_SOURCE_EXPANSION_20260927.md)
checks HL2 and HLC3 on the same 21,338 EURUSD four-hour bars. Both match all
42,502 numeric plot cells and 578 closed-trade times, prices, and directions.
HLC3 matches every quantity; HL2 has one unresolved one-unit sizing boundary
at trade 265. All three historical execution modes agree for each source.
The [September 27 parameter/symbol expansion](PARAMETER_SYMBOL_EXPANSION_20260927.md)
adds two unchanged State-Dependent EMA settings on `COINBASE:ETHUSD` daily
history. Each matches 6,208 independently exported native numeric cells after
an explicit 213-bar warmup exclusion; this does not qualify full history or
another timeframe.
The [September 27 weekly/source expansion](PARAMETER_TIMEFRAME_EXPANSION_20260927.md)
adds full-history `COINBASE:ETHUSD` weekly comparisons for four settings,
including an `input.source` HLC3 override. Each matches 4,312 native numeric
cells on 539 confirmed bars; the input-source override is now exposed to the
Rust, CLI, Python, and WASM hosts for built-in chart price series.
The [FX symbol expansion](FX_SYMBOL_EXPANSION_20260927.md) checks the unchanged
indicator on `FX:EURUSD` weekly history from the first 1971 chart bar. Three
settings match 72,650 native numeric cells across 2,906 confirmed bars; a
separate trend-direction export cannot qualify colors or alerts from CSV.
The [Bitduke FX strategy expansion](FX_BITDUKE_STRATEGY_EXPANSION_20260927.md)
matches 116 native EURUSD weekly trades, 232 order rows, and 5,812 plot cells.
It repairs omitted-quantity cash orders to honor an explicitly supplied chart
quantity grid; historical batch, incremental, and realtime-history outputs agree.
The [Bitduke four-hour FX expansion](FX_BITDUKE_FOURHOUR_20260927.md)
matches 64 native EURUSD trades, 128 order rows, and 27,212 post-warmup plot
cells. It records the two `strategy.close` fill events previously absent from
the public order list; all three historical execution modes agree.
The [Bitduke four-hour parameter expansion](FX_BITDUKE_PARAMETER_EXPANSION_20260927.md)
adds BB Length 20 with the momentum filter off and on. Both independently
exported settings match all 101 combined trades, 202 order rows, and 54,424
post-warmup plot cells, with identical batch, incremental, and realtime-history
outputs per setting.
The [Bitduke zero-distance exit comparison](FX_BITDUKE_TRAILING_ZERO_20260927.md)
checks `Trailing Stop=0` on EURUSD four-hour history. It repairs zero relative
tick-distance admission and matches 64 native trades, 128 order rows, and
27,212 post-warmup plot cells across all three historical execution modes.
The [Bitduke ETHUSD four-hour expansion](ETH_BITDUKE_FOURHOUR_20260927.md)
checks the unchanged default-input strategy on Coinbase crypto history. It
matches 78 native trades, 156 order rows, and 38,204 post-warmup plot cells;
all three historical execution modes agree.
The [Bitduke ETHUSD daily exported-history comparison](ETH_BITDUKE_DAILY_FULL_HISTORY_20260927.md)
disables the script's date filter and matches 154 native trades, 308 order
rows, and every one of 7,558 plot cells across 3,779 confirmed chart bars.
All three historical execution modes agree.
The [Bitduke Squeeze strategy slice](BITDUKE_SQUEEZE_STRATEGY_NATIVE_20260926.md)
aligns 14 native v4 trades and repairs positional close and unpaired trailing exit behavior.
The [legacy Squeeze Momentum slice](SQUEEZE_LEGACY_NATIVE_20260926.md) corrects
logical NA handling, aligning 95,880 native state cells and 311,610 v5 probe cells.
The [Ichimoku strategy slice](ICHIMOKU_NATIVE_PARITY_20260926.md) aligns 150
native trades and 239,700 state cells, fixing immediate-close same-pass visibility.
The [Ichimoku strategy slice](ICHIMOKU_NATIVE_PARITY_20260926.md) aligns 150
native trades and 239,700 state cells, fixing immediate-close same-pass visibility.
The [native display-algebra slice](DISPLAY_ALGEBRA_NATIVE_20260926.md) implements
nominal display values, union/difference and the v6 Pine Screener member.
All 3,588 native relation cells agree, and TASC now analyzes without diagnostics.
Its benchmark data and complete numerical qualification remain outstanding.
The [plot line-style slice](PLOT_LINESTYLE_NATIVE_20260926.md) carries solid,
dotted and dashed plot metadata through snapshot/streaming outputs, removing
the TASC line-style admission errors.
The [optional alertcondition slice](OPTIONAL_ALERT_NATIVE_20260926.md) removes
two TASC admission errors. The later display slice closes the remaining
admission work; complete native qualification remains outstanding.
The [Fractional EMA strategy slice](FRACTIONAL_EMA_NATIVE_PARITY_20260926.md)
repairs table string qualifiers and fill-time account/closing-pass semantics.
Its 70 native trades and 5,348 original plot cells agree within stated tolerances;
Ichimoku hourly qualification is recorded above; TASC numerical qualification remains pending.
The [Reaction/Memory indicator slice](REACTION_MEMORY_NATIVE_PARITY_20260926.md)
repairs loop-final UDT field returns and adds 55,679 native state comparisons
across two complete public indicators. Its candidate blockers are subsequently
tracked by the Fractional EMA slice; no distribution or realtime claim is made.
The [September 26 indicator/strategy expansion](EXPANDED_INDICATOR_STRATEGY_NATIVE_PARITY_20260926.md)
adds four unchanged public sources, five scenarios, and scoped native agreement
for 334 closed trades plus one open position. It repairs explicit quantity-grid
truncation and verifies ten historical execution-mode comparisons, without
extending native live-tick or distribution qualification.
The [September 26 profile indicator slice](POPULAR_PROFILE_V6_NATIVE_PARITY_20260926.md)
repairs function-returned drawing styles, skipped-call history and nested-call
history offsets. Two unchanged popular v6 indicators match 59,962 native state
cells on confirmed daily bars. This is local source evidence and does not update
the distribution receipts or native visual/realtime qualification below.
The [September 23 complete-script expansion](SCRIPT_COVERAGE_20260923.md)
adds three unchanged v6 built-in indicators and 4,486 independently compared
native plot positions at `f249b3db` on local CLI artifacts. It does not update
the older platform receipts below or qualify a unified release.
The subsequent [community-script qualification](COMMUNITY_SCRIPT_COVERAGE_20260923.md)
adds native evidence for two admitted v5 community scripts, a narrowly scoped
cash-order slippage sizing repair, and explicit admission blockers for SMC and
Double Tap. The repair remains an uncommitted local candidate.
The [Pine v4 strategy slice](LEGACY_V4_STRATEGY_AUDIT_20260923.md) admits
versioned strategy execution and matches one unchanged public v4 strategy on
4,698 native plot positions and 75 closed trade dates/prices. It is a local
source qualification, not a broader legacy-strategy or release claim.
The [Pine v2/v3 strategy slice](LEGACY_V2_V3_STRATEGY_AUDIT_20260923.md)
admits legacy `strategy(...)` declarations and `strategy.entry(..., when=...)`
for a SMA crossover control, with recent native TradingView trade agreement.
The [implicit Pine v1 strategy slice](LEGACY_V1_STRATEGY_AUDIT_20260923.md)
adds a v1-valid SMA reversal control and matches the native trade total and
recent closed fills on the same confirmed-bar history.
The [Super Trend 3 v3 admission](LEGACY_V3_SUPERTREND3_ADMISSION_20260923.md)
removes a requested-context synthetic-OHLC blocker from a complete public
strategy. A subsequent [native strategy check](LEGACY_V3_SUPERTREND3_NATIVE_PARITY_20260923.md)
repairs pending short-entry brackets and matches the native 179-trade total and
six visible recent trade rows. Full plot and historical trade-list parity remain
open.
The [v3 short all-entry exit check](LEGACY_V3_SHORT_ALL_ENTRY_EXIT_AUDIT_20260923.md)
extends the broker's relative exit handling to omitted `from_entry`; a separate
SMA control matches 86 native closed trades and six recent rows. Full native
plot and historical trade-list exports remain pending.
Streaming additions are integrated through `5f158f59c` and `f368ab96e`, included
in main by `7b70095f6`. No stable publication is implied by integration.

User-authorized [product completion](PRODUCT_COMPLETION_EXECUTION.md) is active
from `cc11124f2`. The first [local UDF array-push slice](UDF_ARRAY_PUSH_AUDIT.md)
passes 6,720 Rust / 757 installed Python / 130 tool tests and actual WASM on
Windows. It is worktree qualification, not a unified final distribution. The
newly frozen complete official RSI and Pivot Points sources remain blocked;
their failures drive subsequent work rather than widening compatibility claims.
The subsequent [versioned metadata slice](INPUT_METADATA_AUDIT.md) passes 6,724
Rust / 758 installed Python / 130 tool tests and actual WASM. RSI is reduced to
six gradient-fill diagnostics; the full original script is not yet qualified.

The [gradient-fill slice](GRADIENT_FILL_AUDIT.md) subsequently passes 6,729
Rust / 760 installed Python / 130 tool tests and actual WASM. The unchanged
official RSI default configuration matches 218 native values from origin and
complete output agrees across CLI/Python/WASM. Runtime output is now schema 9
and changes schema 4. A separate native Bollinger/divergence configuration
reveals two initial-pivot discrepancies, which remain active work. These are
Windows development receipts, not unified final distribution acceptance.

The [pivot follow-up](PIVOT_NA_AUDIT.md) repairs those discrepancies. Current
Windows qualification passes 6,730 Rust / 762 installed Python / 130 tools and
actual WASM. Both unchanged RSI configurations now match their separate native
references (218 and 852 values) and full cross-host output. Pivot Points
Standard, broader capability/resource work and unified distribution remain open.

The subsequent [member access slice](MEMBER_ACCESS_AUDIT.md) passes 6,745 Rust /
766 installed Python / 130 tools and actual WASM. Native v6/v5 member controls
match 654/981 values; both RSI reference suites still pass on fresh retained
development artifacts. Pivot Points now parses but remains non-executable due
to collection, function-result and request semantics. Broader UDT alias/history
behavior is not covered by this member-read qualification.

[Function-final tuple declarations](TUPLE_FINAL_DECLARATION_AUDIT.md) now pass
6,748 Rust / 768 installed Python / 130 tools and actual WASM, matching 1,090
native values per v5/v6 control suite on retained Windows debug artifacts.
Both unchanged RSI suites still pass. Pivot Points has no parser or
function-return diagnostics but remains blocked by collection/method/request
semantics; native mutable UDT identity qualification is the next step.

The [UDT identity repair](UDT_IDENTITY_AUDIT.md) now passes 6,762 Rust /
771 installed Python / 130 tools and actual WASM on Windows. Object storage,
shallow copy, nested writes, defaults and field-level varip fix the earlier
218-mismatch alias baseline. The complete native v5/v6 control matches 872
values per version, with a separate 872-value array reference. Retained
CLI/wheel/WASM artifacts built from `b091d2832` pass these suites and prior
RSI/member/tuple references. Richer reference-bearing collections, request
graph transfer, resource bounds and complete Pivot Points remain open.

## Retained streaming qualification (historical source pins)

[Streaming expansion](STREAMING_EXPANSION_AUDIT.md) records 6,715 Rust / 755
installed Python / 130 tool tests, actual generated WASM streaming, and 18
frozen-budget cases on Windows. The
[latest local artifact](STREAMING_EXPANSION_ARTIFACTS.json) retains its original
pre-commit source digest. These are retained execution receipts, not fresh
qualification of the merged main commit. No Linux streaming wheel was rebuilt.

The integrated API includes Rust/Python/WASM sessions and replicas, changes
schema 3 with `retainedFrom`, persistent append-tree histories, host-selected
display retention, and live `request.security` context append/replace/confirm.
Display retention does not bound input history, collections or script-readable
broker records. Complex request expressions can still use full evaluation;
historical correction performs full replay and requires replica snapshot reset.

The earlier [streaming acceptance](STREAMING_INCREMENTAL_AUDIT.md) records
6,686 Rust / 748 installed Python / 130 tool tests and nine budget cases for
its own [Windows artifact](STREAMING_ARTIFACTS.json). Neither streaming slice
is present in the a2a1ba5fb native-reference wheels below.

## Retained pre-streaming platform qualification

The demonstrated realtime-price failures were repaired and qualified;
"TV-blocked" describes the older candidate, not the current implementation.
The following source/artifact table and D0-D5 ledger summarize the September 10
native-reference closeout. Their receipts keep their recorded source identities;
the streaming results above supplement them without relabeling older artifacts.

### Source, artifacts and evidence

- Implementation / optimized-wheel source: `a2a1ba5fb0ca566e1de01a9cb8e886322df92b52`.
- HEAD reviewed in that closeout: `7ffcd6524`; at that point changes after the
  implementation were documentation only. Later streaming commits change runtime code.
- Cargo `0.3.0-rc.1`, Python `0.3.0rc1`. Older artifacts have the same version;
  select by source identity and SHA-256, never version alone.
- [Artifact inventory](DELIVERY_ARTIFACTS.json) identifies the two pre-streaming local
  optimized wheels and the retained evidence index. This is not an updater manifest.
- [Native acceptance](TRADINGVIEW_GOAL_ACCEPTANCE.md) records 19 scenarios and
  867,418 values per platform, zero mismatches, on Windows and Linux optimized wheels.
  Retained full gates pass 6,677 Rust and 717 installed Python tests plus actual
  WASM. Windows passes 130 tool tests; Linux passes 129 and skips one Windows-only
  probe. Each optimized wheel separately passes 717 Python tests.
- This documentation closeout rechecks all 85 indexed files by size and SHA-256;
  it does not rerun or relabel those execution receipts.
- Current Linux artifact: `manylinux_2_35_x86_64`. The earlier
  `manylinux_2_17_x86_64` candidate has older semantics and is historical evidence.

## September 10 product scope and delivery ledger (historical)

The first stable scope is standard-candle v5/v6 indicators and strategies,
explicit host-supplied data/libraries and price grid, same-currency linear
accounting with unit point value, and the documented execution lifecycle.
Legacy preview/experimental labels remain unchanged. Full Pine parity is not a gate.
Market acquisition, services, persistence and concrete adapters belong to hosts.

| ID | Current result | Remaining acceptance |
| --- | --- | --- |
| D0 Identity | Current source and two optimized wheels identified; local evidence hashes verified | A future distribution must preserve this source/artifact binding |
| D1 Complete scripts | TechnicalRating/3 complete dependencies and 63,399 independent values passed in retained earlier receipts; see SMA_ROLLING_SUM_AUDIT.md | Broader real-script compatibility; do not relabel earlier workload receipts as reruns on a2a1ba5fb |
| D2 Execution | Original 896-value and later 1,856-value realtime comparisons pass; independent observable B1 controls and separate r1 native companion pass on final wheels | Simultaneous high/low expansion, unobserved price-condition paths and arbitrary feed/clock alignment remain unqualified |
| D3 Host contract | Versioned conservative requirements, source provenance and reached-input errors exist across the documented surfaces | Dynamic request admission/resolution, provider readiness, broader market/account profiles |
| D4 Resources | Retained Windows trend 100k/10k and other named workloads 10k+1k passed at their recorded commits | Linux resource budgets, concurrency, indefinite output retention and embedding-specific SLA; no new performance qualification in this closeout |
| D5 Delivery | Windows and native Linux optimized wheels locally qualified; full gates include actual WASM; four integration surfaces documented | Latest-fix manylinux2014 build if that distribution floor is retained; matching final distribution and release acceptance |

The original frozen r1 synthetic reference coverage remains 0/482; the unchanged
source's native-data companion is counted separately. This is missing coverage,
not 482 failed comparisons. B1 observable behavior has independent evidence;
private sequencing remains `UNVERIFIED_INTERNAL_ORDER`, not a requirement to
prove an inaccessible implementation.

## Historical delivery follow-ups

1. Select the final distribution floor and qualify all shipped artifacts from
   one implementation revision, including retained reference workloads relevant
   to the release scope. Do not ship the older manylinux2014 wheel as the fix.
2. Define output retention, update latency and memory budgets for intended use;
   qualify those workloads and platforms before making long-session promises.
3. Expand complete-script compatibility and independent reference coverage by
   measured failures. Broader account models remain explicit future capability
   work. WASM incremental/realtime exports now pass the actual generated-module
   gate in streaming qualification; preserve that gate in final packaging.
4. Keep version/schema upgrade notes, installation examples and checksums tied
   to the selected artifacts before any separately authorized publication.

Use [delivery surfaces](DELIVERY_SURFACES.md), [closeout](CANDIDATE_CLOSEOUT.md)
and [releasing](RELEASING.md) for consumption details. The earlier candidate's
[acceptance record](CANDIDATE_ACCEPTANCE.md) remains historical and retains its
failed comparisons and missing original logs. Those results are not current failures.

## Historical audit log

Everything below is the original delivery record at its stated source identity.
Its headings, next actions and TV-blocked labels are historical, even where they
originally called themselves authoritative. The current ledger above supersedes them.

# Original delivery record

Owner: Codex, directly responsible for implementation, review and validation. Started 2026-09-09. Status: active, no stable release accepted yet.

## Candidate scope and acceptance

First stable candidate targets deterministic standard-candle v5/v6 indicators
and strategies, host-supplied data/libraries, historical and incremental runs,
and the documented realtime lifecycle. Preserve existing legacy profiles and
their preview/experimental labels. Full Pine compatibility is not a gate.

The target workload set must include unmodified TechnicalRating/3 with exact
transitive dependencies, the separately frozen G3 strategy batches, and new
reference cases for request/security, Magnifier, and margin/account behavior.
Supporting an import does not promise every export in that library is callable.
Do not trim original dependency sources to pass admission.

Initial market scope: standard candles, explicitly supplied price grid,
same-currency linear accounting. Foreign-currency conversion, non-unit contract
multipliers and nonstandard charts remain unsupported unless demanded by the
selected workload; analysis/host contracts must disclose those limitations.

Resource qualification targets: 100,000 historical bars on the trend workload,
10,000 subsequent appends, and 10,000 forming replacements with confirmations;
also measure dense orders, collection and Magnifier workloads at increasing
sizes. Freeze numerical latency/memory budgets BEFORE acceptance runs using
host measurements and the embedding requirements. Record complete-output costs
separately; never infer bounded memory from history retention alone.

All seven product requirements remain mandatory: real complete scripts,
execution-mode correctness, independent broker evidence, explicit host
capabilities, resource qualification, four delivery surfaces, and matching
commit/artifact/docs/evidence. Internal golden agreement is not an oracle.

## Task ledger

| ID | Required result | Owner | Current state | Acceptance still needed |
| --- | --- | --- | --- | --- |
| D0 | Freeze recovered baseline | Codex | Complete locally: 85f42f20f tooling, 149d10c7a prior semantics; current integrated source includes later qualified fixes | Linux/release artifact qualification is tracked by D5 |
| D1 | Full TechnicalRating dependency chain | Codex implementation, semantics and oracle | Windows acceptance complete at 5920add7e: original graph, all 63,399 reference values, full CLI/installed-wheel/WASM output parity and CLI mode checks (SMA_ROLLING_SUM_AUDIT) | Linux/release matrix remains D5; long-session acceptance remains D4 |
| D2 | Independent execution correctness | Codex | Numerical controls qualified; frozen G3 batches revalidated; matched default HTF, paired historical Magnifier and long/short fractional-margin references pass with Windows host parity | Real tick reference and broader account profiles remain open; request/Magnifier/margin claims stay bounded by actual cases |
| D3 | Explicit embedding/data contract | Codex | Price grid and decimal quantity precision exist; versioned conservative host-input inventory is Windows-qualified across Rust/CLI/installed Python/actual WASM (HOST_REQUIREMENTS.md) | Scoped D3 review complete: explicit defaults, validated profiles, source provenance and reached-input errors; final platform/distribution qualification remains D5 |
| D4 | Long-session resources | Codex measurement and acceptance | Windows trend 100k/10k reused (3ca746976). Remaining named workloads passed at 10k+1k on b9cae7ea5 with freeze-then-accept receipts; over-limit/atomicity/independence tests pass | Remaining workloads are not a 100k/10k claim; pilot-derived regression budgets are not an embedding SLA |
| D5 | Candidate from a known commit | Codex | Local `0.3.0-rc.1` / `0.3.0rc1` TV-blocked candidate. Windows+Linux native gates 6668/715/122 + WASM. Frozen refs revalidated. Not published | manylinux2014 rebuilt offline at 2792a0950: auditwheel and 715 installed tests pass; original goal raw gate logs missing; GitHub release not authorized |

## Original candidate status (superseded)

This was the delivery-status table for the original candidate. The current
ledger at the top of this file supersedes this historical table.

- Identity: Cargo `0.3.0-rc.1`, Python `0.3.0rc1`, not `0.2.0`, not a stable tag.
- Classification: TV-blocked local candidate. Not full Pine compatibility.
- Trend 100k/10k Windows resource qualification: reuse
  `.local/delivery-20260909/resources/trend-100k-acceptance-v5.json` (commit
  3ca746976). Later commits through da55025dc are docs/test-only relative to
  that runtime; this candidate adds packaging/tests/docs plus remaining D4
  measurements and does not rerun trend without cause.
- Already-passing independent references stay required: TechnicalRating
  complete graph, frozen G3 batches, matched default-HTF, paired historical
  Magnifier, long/short margin.
- Known visible failures: live-tick 16/896 exit-price mismatches, B1
  `UNVERIFIED_INTERNAL_ORDER`, public r1 0/482.
- New separate five-round live capture: 14/1856 entry-price observations differ;
  detailed browser market events are retained while finer input is investigated.
- Other worktrees (`pine-interpreter-delivery-*`) are not current main-tree
  acceptance and must not be overwritten.

Evidence reconciliation: [candidate acceptance](CANDIDATE_ACCEPTANCE.md) binds
retained reports and artifacts under `.local/candidate-0.3.0-rc.1/evidence/`.
Original goal scratch logs were removed; fresh checks and historical summaries
are distinguished. Dynamic request scope and embedding resource budgets are
engineering/host requirements, not automatically TV dependencies.

Remaining D4 named workloads and modes:

Development follow-up (2026-09-10 user-authorized TradingView goal):
`STRATEGY_LONG_STOP_MARGIN_ADMISSION_AUDIT.md` records a scoped occupied-long
stop admission repair with six independent controls (9460 values), complete
Windows checks and retained development-artifact parity. This does not relabel
the previously retained candidate binaries. `TRADINGVIEW_GOAL_PROGRESS.md`
tracks the new captures; the original live-price failure and B1/r1 evidence
boundaries remain open.
`STRATEGY_NATIVE_DEFAULTS_AUDIT.md` subsequently qualifies the native 1000000
initial-capital default and zero commission for absent open trades. Its
unmodified r1 native companion plus v5/v6 controls pass 624806 values and
complete Windows gates. This behavioral correction is later development, not
a relabeling of the earlier local candidate's artifacts.
`STRATEGY_VERSIONED_MARGIN_AUDIT.md` then qualifies v5/v6 omitted-margin
defaults and explicit-zero overrides against three native controls (225171
values), complete Windows checks, and actual CLI/Python/WASM parity.

| Workload | Source | Historical | Incremental | Realtime | Formal scale (non-trend) |
| --- | --- | --- | --- | --- | --- |
| every-update | `tests/fixtures/runtime/strategy_calc_on_every_tick.pine` | yes | yes | yes (script executes on forming) | 10k history + 1k tail, 2 reps, 1 replacement |
| dense orders | `tests/fixtures/benchmark/strategy_dense.pine` | yes | yes | yes (default strategy forming) | same |
| collection | `tests/fixtures/profile/matrix_heavy.pine` | yes | yes | yes (script executes on forming) | same |
| complete output | snapshot/serialization/drop phases of the above | yes | yes | when live is measured | recorded from the same runs |
| Magnifier | `tests/fixtures/benchmark/strategy_magnifier.pine` | yes | yes | excluded (historical-only contract) | same history/tail, no live phases |

## Historical audit log

## Current next action

D1 is Windows-qualified at 5920add7e: unmodified TechnicalRating/3 with exact
ta/9 and RelativeValue/3, all 21,133 closed bars from bar_index=0, and all
63,399 rating values agree with the independent reference. CLI execution modes,
installed Python wheel and generated WASM agree on complete output. Receipt:
`.local/delivery-20260909/technical-5920add7e-hosts/qualification.json`.

The rebuilt current CLI also revalidates both frozen strategy batches: r3 has
65 trades/14,711 series values; r2 has 41 trades/18,907 values. All pass with
original source/export hashes, tolerances and prior warmup policies unchanged.
Receipt: `.local/delivery-20260909/strategy-revalidation-summary.json`.
These are historical CLI reruns, not new tick or MTF/Magnifier coverage.

The independent 15-minute/60-minute default-HTF package now passes: 21,133 chart
bars, 5,286 hourly inputs and 422,660 output values, with full installed-wheel/
actual-WASM/CLI parity (MTF_REFERENCE_AUDIT.md). Paired historical Magnifier
references also pass: 148 hourly/888 intrabars, two trades and 2,960 plot values,
with full host and historical mode parity (MAGNIFIER_REFERENCE_AUDIT.md).
Long/short margin references now pass 7992 values and four trades in total,
with full installed-wheel/actual-WASM/CLI parity and CLI mode checks
(MARGIN_REFERENCE_AUDIT.md). The full Windows gate passes 6630 Rust, 690 Python
and 103 tool tests, plus actual WASM/Node. Next continue real tick evidence and D3-D5. Preserve frozen denominators and keep each reference batch
separate. The public r1 independent-reference count is not increased by these
other batches. Windows debug qualification is not final Linux/release acceptance.

## Host-input inventory follow-up

A versioned host-input inventory now describes executable imports, request
contexts, execution clocks, chart/account defaults and optional Magnifier/risk
session inputs. Rust/CLI/installed Python/actual WASM agree on the original
TechnicalRating graph, matched MTF, both margin sources and paired Magnifier
sources. Current Windows gate: 6640 Rust / 693 installed-wheel Python / 103 tool
tests plus actual WASM/Node. Evidence: `.local/delivery-20260909/host-contracts/`.
This is discovery, not a ready-to-run certification. Dynamic request arguments
remain unresolved explicitly; source provenance and configured-input readiness
are still D3 work. D2 real tick, D4 resources and D5 final release are unchanged.

## Qualified evidence and limits

- [EMA/SMA qualification](EMA_INITIALIZATION_AUDIT.md): 391386d7e; final
  synchronized Windows gate 6,588 Rust / 677 fresh installed-wheel Python /
  101 tool tests plus real WASM/Node. Nine reference controls also pass 18
  exact complete-output CLI/Python/WASM comparisons. Twelve reviewed plot-value
  goldens changed; unrelated runtime_math differences were excluded. Resource
  profiles now include undo storage; no resource ceiling was relaxed.
- [Version annotations](VERSION_COMMENT_SPACING_AUDIT.md): c2c028269; original
  RelativeValue/3 spaced version no longer misclassified as v1.
- [Simple parameters](SIMPLE_PARAMETERS_AUDIT.md): b8e38333d; explicit qualifier,
  defaults and global-input argument behavior with independent type probes.
- [Prior real strategies](STRATEGY_MODERN_NEXT_CYCLE_AUDIT.md): two actual
  strategy families / three scenarios / 65 trades. The EMA correction rerun
  passes all prior trade and series comparisons; raw batches stay separate.
- [Earlier six-case G3](STRATEGY_MODERN_G3_CLOSEOUT_AUDIT.md) remains a separate
  batch. The public r1 independent reference denominator remains 0/482 in its
  last recorded measurement, not upgraded by these other captures.
- [Performance baseline](STRATEGY_MODERN_G5_CHECKPOINT_OPTIMIZATION_AUDIT.md)
  is historical small-workload evidence, not a current long-session guarantee.

Latest local full-library qualification receipt:
`.local/delivery-20260909/technical-5920add7e-hosts/qualification.json`; retained
wheel/WASM and complete results are in that directory. EMA-specific historical
evidence remains in `ema-final-qualification.json` and `ema-final-hosts/`. These are
qualification builds, not a stable release or a completed Linux matrix.

## Work and evidence rules

Grok delegation/resume authorization was revoked by the current goal file.
Codex implements and verifies directly. Prior task logs/reports are retained as
historical leads, not current authority. At takeover no matching live Grok task
process was found; the latest four task records ended normally. Do not restart
those tasks or change shared/global agent settings. Keep bounded implementation
scope and independent verification, including review of self-authored tools.
Keep workspace, committed, installed-artifact and published states separate.

Raw third-party sources and captures stay in ignored local evidence folders;
public regressions are original. Do not make CI depend on private exports.
Never generate TradingView expectations with this runtime, skip failing inputs,
change a frozen denominator or relax tolerances to pass. A passing internal
golden is not independent correctness. B1 remains UNVERIFIED_INTERNAL_ORDER.

D1-D5 are not waived by the completed numerical slice. No external publication
or deployment is authorized; prepare a reviewable candidate before requesting
that final approval.


Latest point-value follow-up validates explicit unit contract metadata in Rust,
CLI and Python/WASM chart configuration; non-unit/non-finite/invalid input fails
before execution. Existing full long/short margin outputs remain identical with
pointValue=1. Windows checks pass 6643 Rust / 705 installed-wheel Python / 103
tool tests, with the updated actual WASM smoke rerun after its final test-only
change. Evidence: `.local/delivery-20260909/point-value-contract/`.

D4 next action is a small release-profile pilot to select measurement changes
and budgets, not an acceptance run. The existing probe reports Linux VmHWM only,
and its incremental phase replays the whole history rather than measuring a
sustained tail after a 100k-bar seed. Instrument those missing boundaries before
using it to claim the frozen long-session resource targets. D3 source provenance
remains required; the resource pilot does not waive it.


D4 pilot at 0d8cb0091 completed all 12 scenario/size combinations (six unchanged
synthetic benchmark workloads at 1k/10k bars, one warmup, three measured repeats,
10 forming replacements per repeat). Internal batch/incremental and repeated
live output checks pass. The overall report correctly remains partial: Windows
RSS is unavailable and this is not the frozen long-session acceptance workload.
Trend historical medians were 6.294/60.030 ms; collection forming medians were
0.359/9.592 ms, including returned snapshots. Default strategy forming timings
are not interchangeable with scripts that execute on every update. These small
observations justify adding Windows process-memory evidence and sustained-tail
measurement before freezing numerical acceptance budgets. Do not extrapolate
them into a 100k-bar or long-session pass. Files: `resources/pilot-plan.json`,
`resources/host-preflight.json`, `resources/pilot-build.log`, and
`resources/pilot.json` under `.local/delivery-20260909/`.


D4 memory instrumentation now records Windows process peak working set and
peak commit charge using GetProcessMemoryInfo. Linux retains VmHWM; unsupported
platforms and failed reads remain unavailable. This is benchmark-only host code,
not a runtime API or runtime-only memory claim. The measurement includes input,
compilation, all benchmark phases and verification before final report rendering.
Counter semantics follow [Microsoft PROCESS_MEMORY_COUNTERS](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters).

The 12-scenario pilot with memory preserves every source/input/result/live-result
hash from the initial pilot. At 10k bars, observed peak working sets range from
29260 to 89008 KiB and peak commit from 30908 to 96644 KiB. The report remains
partial because the pilot is not long-session acceptance. Probe Clippy and all
12 benchmark-tool tests pass, including real Windows counter reads and rejection
of zero, negative, boolean and non-finite memory values. Tool version is 3;
reports identify the memory source and hash supporting probe modules. Evidence:
`.local/delivery-20260909/resources/pilot-with-commit-memory.json`.

Next extend measurement to a true appended tail and repeated forming/confirmation
cycles after the fixed history, then freeze numerical budgets before acceptance.
Windows memory availability does not by itself complete D4 or the product goal.


The sustained-tail probe is implemented: prefix seeding, per-bar tail appends,
forming replacements and confirmations have distinct sample counts and timings.
A separate budget verifier freezes identity, sizes, all timing budgets and both
Windows memory budgets, and recomputes statistics from raw samples. Initial
pilots cover all six existing workload families plus the complete TechnicalRating
library graph at 1000 seed bars + 128 tail bars, two repetitions and two forming
replacements per bar. All seven pass internal consistency and counting checks;
Magnifier remains explicitly historical-only. These are measurement pilots,
not the 100k/10k acceptance. See LONG_SESSION_RESOURCES.md and
`.local/delivery-20260909/resources/sustained-*-pilot-v2.json`.


The first frozen native trend 100k-history/10k-tail attempt failed to complete
within 1800 seconds. Plan SHA256 remains
`d778839832a1db56d8128fb6119dd99b4ba6ec45217b50b03998a795d6a1d26e`.
The report and failure receipts are retained; no full-scale acceptance is claimed.
A redundant confirmed broker/scheduler/alert copy was then removed after code
review and full Windows regression validation. Seven A/B workloads preserve
complete output hashes. A 100k+64 diagnostic tail improves confirmation median
about 23%, but its 52.0943 ms P95 does not demonstrate the original 50 ms target.
See REALTIME_CHECKPOINT_COPY_AUDIT.md. The full 10k-tail run and original budgets
remain outstanding, as do the other D2-D5 requirements.


D5 release-label audit corrected the wheel manifest's unconditional stable
channel. PEP 440 version parsing now identifies alpha/beta/RC/development builds
as prereleases and accepts equivalent normalized RC tags/wheel versions. The
release workflow uses the manifest channel to add --prerelease --latest=false
for candidate tags; stable behavior is retained. Release-only tool dependency:
`scripts/requirements-release.txt`. Six manifest tests and the extracted Bash
channel selector pass locally. No workflow was dispatched, tag created, release
published or repository pushed. This fixes candidate identity handling; it does
not complete D5's multi-surface artifact or platform acceptance.


Trend full-scale v2 completed with matching historical/live outputs and all
operation counts. Frozen-budget verification fails only formingConfirm:
64.6616 ms P95 versus 50 ms. History seed max is 817.9125 ms, append P95
0.0136 ms, forming replacement P95 22.238 ms; peak process working set/commit
are 250184/359924 KiB, within their original budgets. All values are from the
complete 100k prefix + 10k tail, two-repetition report. Plan hash remains
`a741e3a40f3236717c87a5bd43adb0d3ad7f2c34a661af1dcfe5691a9326e604`.
Evidence: `resources/trend-100k-report-v2.json` and
`resources/trend-100k-acceptance-v2.json` under `.local/delivery-20260909/`.
A copy-on-write broker-history candidate is being validated to reduce copying
unchanged closed history during confirmations; public owned outputs and all
original numerical/resource budgets are preserved.


The broker-history sharing candidate passes the full Windows gate (6645 Rust /
705 installed-wheel Python / 115 tool tests plus actual WASM) and seven complete
A/B output-hash comparisons. A 100k+64 diagnostic tail reduces confirmation P95
from 57.7912 to 42.6792 ms; this is not full-scale acceptance. The next formal
trend attempt preserves the 100k/10k sizes, two repetitions, all original phase
and memory limits, and the 1800-second observation window. See
BROKER_HISTORY_SHARING_AUDIT.md. No D2/D3/D5 requirement is waived.


Trend v3 also timed out at the original 1800-second observation window; its
report and failed budget receipt are retained. No formal resource pass is claimed.
Before another long attempt, diagnose whole-run costs and add useful progress
observations instead of repeating the same opaque collection window.

Python realtime execution-clock plumbing is now Windows-qualified: 6646 Rust /
710 installed-wheel Python / 115 tool tests and actual WASM smoke pass. The new
retained wheel replays all 896 values of a frozen native real-update sample.
There are 62 position/trade-history mismatches; time, EMA/SMA and var/varip match.
Official execution-model documentation states intrabar strategy order/fill data
is not rolled back. Current confirmed-broker rebuilding is therefore a semantic
gap to repair, not an accepted preview-only substitute. Exact fill pricing also
requires care: one native fill differs from the sampled close, so no hidden
price event is invented. D2 remains open; see LIVE_TICK_REFERENCE_AUDIT.md.

An unaccepted implementation now lives on `codex/realtime-broker-ticks` from
0410bc110. Eight targeted broker tick controls pass. The first installed working
wheel reduces the frozen native comparison from 62 to 16 mismatches out of 896;
all remaining mismatches repeat one exit-price discrepancy. A second fresh
installed wheel including later targeted fixes retains the same 16/896 result.
The pre-reclassification broad runtime regression reported 1992 passes and
11 failures; those original expectations and failure logs remain in the baseline
commit and retained evidence.
Multiple-fill recalculation order and non-calculating-tick output retention also
remain under review. This work has not been integrated or release-qualified.

The 11 old failures have now been explicitly reclassified in
LIVE_TICK_REFERENCE_AUDIT.md, preserving original sources/update sequences and
historical controls. Targeted validation passes 284 strategy unit tests plus
6 quantity-precision and 8 realtime-tick tests. A separately reproduced quiet-tick
output rollback bug is fixed: without script execution, retain the latest script
state and outputs while advancing broker state. Full Windows gates now pass
6654 Rust / 710 installed-wheel Python / 115 tool tests and actual WASM smoke.
The retained v3 working wheel includes this repair and reports the same 16/896
native exit-price mismatches. Multiple-fill execution ordering still needs native
evidence; this uncommitted patch remains unaccepted for integration.

The new frozen multi-fill native control resolves duplicate execution for two
market entries with every-tick plus fill recalculation: 104/448 mismatches before
the scheduler repair, 448/448 values passing afterward in both Rust and an actual
installed wheel. Two trades additionally match eight price/quantity values.
The prior single-entry capture still fails 16/896 exit-price values. Full Windows
gates after the scheduler repair pass 6655 Rust / 710 Python / 115 tools and WASM.
Active realtime documents and conformance metadata have been corrected; final
metadata checks and known-commit artifact qualification precede integration.
See LIVE_TICK_REFERENCE_AUDIT.md; no resource or final-release requirement is waived.

Metadata synchronization passed all 231 CLI tests, including matrix equality
and unchanged historical output snapshots. The realtime repair is ready for a
local candidate commit; main-branch integration and final release claims remain
pending known-commit artifact qualification. The native single-entry price-input
uncertainty and D4 long-session failures remain visible outstanding work.

The realtime repair at `141f79513eec327a1d96af908fa6ee2887e6f413` is now
fast-forwarded into the local main worktree. Its clean-commit debug CLI, installed
wheel and generated WASM are retained under `realtime-141f79513-artifacts`.
The actual installed wheel passes 710 tests and the native multi-fill 448-value
control; the earlier 16/896 single-entry exit-price mismatches remain explicit.
All four CLI modes plus installed Python and actual WASM revalidate the complete
TechnicalRating graph: 21,133 bars, 63,399 independent values, no skipped warmup,
unchanged source/input bytes and tolerance, exact complete-output host parity.
These are candidate artifacts, not a final Windows/Linux release distribution.

D4 diagnosis now has live progress logs retained on timeout and separate snapshot
destruction measurements, without changing frozen budget phases or limits. A
10k+256 debug pilot passes internal consistency and measures 9.816 seconds wall,
including 0.623 seconds of returned-snapshot destruction. Full trend acceptance
remains failed; the next formal attempt must use the original sizes and budgets
with explicit new binary/commit identity, after reviewing diagnostic evidence.

The new 100k+64 release diagnostic found redundant copying on default-strategy
forming updates. Removing the second full-runtime copy preserves all six tested
workload outputs and passes full Windows gates. Initial/replacement/confirmation
P95 changed from 55.732/54.259/51.971 to 32.940/33.347/47.151 ms; total short-run
wall time dropped from 25.471 to 20.001 seconds. A more intrusive reuse experiment
did not improve overall time in its trial and was retained but not selected.
This supports a new full 100k/10k attempt with the original budgets and a freshly
frozen commit/binary identity; it does not itself complete D4.

While the frozen v4 resource run remains active in the delivery-hosts worktree,
D3 source-provenance work proceeds without builds in the delivery-release
worktree on `codex/host-source-provenance`, based on 6ce9c895d. The draft records
physical source identity and byte ranges at lowering, then joins discovered
request/input call IDs in the host inventory. Five tests cover Unicode root
ranges, duplicate aliases with transitive imports, legacy security, explicitly unavailable manual-HIR provenance, and caller-owned arguments
passed into imported functions. These edits are uncompiled/unqualified and not
integrated; see the working-draft section of HOST_REQUIREMENTS.md. Current main
and the resource-run source tree remain clean and unchanged.

V4 resource acceptance is terminal and failed at its unchanged 1800-second
timeout. First live repetition completed; the last retained second-repetition
milestone is 3072/10000 at 1794.454 seconds. The process is gone and the unchanged
budget verifier emitted `trend-100k-acceptance-v4.json` with a timeout failure.
No final timing distributions were produced, so this is not evidence that its
individual latency budgets passed. Preserve the progress/report/plan hashes and
diagnose full-history copying before another full run.

The source-provenance draft has now compiled and passed all 12 targeted inventory
tests. Cross-host expectations preserve the old semantic-field golden and add
independently specified source text ranges, calculated against actual UTF-8 bytes
for LF/CRLF inputs. Full regression and installed-host qualification have started;
the draft remains isolated until those checks pass.

Source provenance now passes full Windows qualification: 6660 Rust / 712
installed-wheel Python / 117 tools and actual WASM. Discovered request/input
calls carry original physical source identity and UTF-8 byte ranges, including
aliases, transitive imports and caller-owned arguments. Missing metadata is
explicitly null. Schema-1 extension and LF/CRLF/Unicode controls are validated;
configured-provider readiness review remains separate. Known-commit retained
artifact checks and local integration follow this qualified implementation.

A historical capacity inspection using the retained 141f79513 CLI on the same
100k trend source/input finds only two retained series values, versus 200,000
plot values, 100,000 equity rows and substantial order/trade/alert vectors. This
directs subsequent copy-cost investigation toward output histories, not already
trimmed series storage. These counts are not heap-size measurements or evidence
that a proposed optimization has met the unchanged D4 budgets.

Source-provenance commit 52372584375b0d12430f7e0cd4416ccccec67a37 is integrated
locally. Retained clean-commit CLI/wheel/WASM artifacts pass identical complete
requirements reports for LF and CRLF Unicode sources, with two aliases and a
transitive dependency (five verified source locations per case). Receipt:
`host-contracts/source-provenance-523725843-artifacts/qualification.json`.
No publication occurred; configured-provider readiness, D4 and final release
qualification remain incomplete.

The next D4 optimization shares immutable plot output between runtime checkpoints
and detaches with one append slot when writing, preserving public owned results.
Six workloads match baseline outputs; dedicated fork/rollback/caller-mutation
tests pass. ThinLTO plus one code-generation unit improves the release diagnostic
without adding CPU-specific flags. At 100k+256, individual update P95 values are
below 50 ms, but update-plus-snapshot-destruction average is still about 92 ms per
tail bar. Full resource acceptance remains unproven; do not infer a 30-minute pass
or restart a full run solely from these short diagnostics. Release wheel/WASM
qualification of the changed build profile is in progress in the hosts worktree.

Shared plot checkpoints, append-aware detachment and the portable ThinLTO release
profile now pass normal gates (6662 Rust / 712 Python / 117 tools / actual WASM),
plus release-mode focused tests and 712 installed release-wheel tests. Release
CLI/Python/WASM revalidate all 63,399 TechnicalRating values and full-output parity.
This is an implementation/build improvement; the measured longer short-tail
average still leaves the original complete resource window unproven. Continue
investigating output/transaction-history copying rather than loosening budgets.

Equity append now avoids an unnecessary mutable access before deciding whether
to replace the current row or append a new one. Paired 100k+256 release diagnostics
preserve full outputs and show a small reduction in average update-plus-drop
cost (66.531 to 65.852 ms/bar). Full gates pass 6663 Rust / 712 installed Python /
117 tools and actual WASM. A new complete resource run must retain all original
sizes, phase/memory budgets and the 1800-second window.

D3 configured-input review is complete for the frozen profile. Ten installed
release-wheel boundary checks supplement existing cross-host tests, without
adding unconditional gates or claiming dataset completeness. See
HOST_REQUIREMENTS.md and `host-contracts/readiness-audit.json`. Unsupported
profiles are still explicitly rejected; final platform packaging remains D5.

D5 Rust embedding work is drafted in the separate delivery-release worktree on
`codex/rust-embedding-example`, based on 3ca746976. The executable example supplies
an in-memory library and explicit chart/clock inputs, checks historical versus
incremental output, handles a failed forming update, and confirms a replacement
without changing retained results. RUST_EMBEDDING.md includes repository and
standalone-application usage. The example is not compiled or qualified yet;
validation waits for the isolated v5 resource run to finish.

The standalone Rust consumer manifest now resolves offline without changing
dependency versions; compilation remains deferred during v5. Review also found
that `verify.sh` enumerated an older subset of tool tests. It now uses the same
discovery pattern as Windows, so later long-session and budget tests are included.
POSIX shell syntax was checked with Git Bash; this is not a Linux execution gate.
These D5 changes remain isolated and unintegrated until execution checks pass.

D5 version audit confirms both local and remote v0.2.0 point to
cec39d807a469ebae199f30bc67a91d7081a3b9f, and GitHub published that release on
2026-07-20 with Windows/Linux wheels, manifest and checksums. All current workspace
packages still say 0.2.0. Final candidate packaging must use a new coordinated
version rather than overwrite or mislabel the old release. No versions, tags or
external releases were changed during this audit; README now distinguishes the
published downloads from later development functionality.

V5 completed and passed every frozen trend budget at commit
3ca74697639d7c2cb378609378d1ce04d77ff0d5. All 20,000 operations in each tail phase
were present; initial/replacement/confirmation P95 were 28.203/26.132/42.695 ms.
Peak working set/commit were 250244/359988 KiB; wall before final report was
1737.968 seconds. Plan/report hashes and percentile arithmetic were independently
rechecked in `resources/trend-100k-v5-recheck.json`. This qualifies the frozen
Windows default-strategy trend workload only. Executing-forming, collection,
dense-order, Magnifier scaling and resource-limit coverage still need final review.

The Rust embedding example now compiles and executes in Windows release mode;
an independent offline/locked consumer produces identical complete JSON. Clippy
passes. Ubuntu 22.04 WSL has Rust 1.95, Python 3.10, Node and maturin available.
Linux source and manylinux-wheel qualification are next; no Linux pass is inferred
from Windows results or the presence of tools.

Linux native verification at da099ac1134a9c04936ca01fcb77bd936ce91603 passes
6663 Rust / 712 installed-wheel Python / 117 tool tests and actual WASM on Ubuntu
22.04 WSL, with a clean independent Linux checkout. The fixed manylinux2014 image
digest is 493d2032114d757aaa761a9385ad8497f391503bf71acef9abeeb66682ca5d90;
its release wheel passes auditwheel for manylinux_2_17_x86_64. First wheel testing
found one one-ULP math.hypot discrepancy. An audit evaluated all 307 assertions in
the affected test and found only that one value (absolute difference 2.776e-17).
The original expected values now use the already-established 1e-12 float helper
for that one list; all other assertions and runtime code are unchanged. All 712
manylinux tests and the corresponding Windows test pass. Final versioned packaging
and remaining runtime/reference/resource scopes are still required.

Linux and Rust embedding evidence is retained in
`linux-da099ac11-artifacts/qualification.json` and
`rust-embedding-qualification.json`. Main now includes the test-only floating
comparison adjustment e46f7303c; no runtime code changed to fit a platform result.
There are no live v5 or Linux qualification processes from these completed runs.
Next: remaining D4 workloads/limits and a new coordinated version with complete
CLI/WASM/Rust/Python packaging and final reference checks. No release was published.
