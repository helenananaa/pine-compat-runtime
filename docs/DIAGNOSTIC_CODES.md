# Diagnostic Codes

Diagnostic codes are part of the public developer experience. Messages can be
improved over time, but codes should remain stable once published.

## Lexing

- `E_LEX_CHAR`: unexpected character.
- `E_LEX_COLOR`: invalid color literal.
- `E_LEX_FLOAT`: invalid float literal.
- `E_LEX_INDENT`: indentation is not a supported multiple of spaces.
- `E_LEX_INT`: invalid integer literal.
- `E_LEX_STRING`: unterminated or invalid string literal.
- `E_LEX_STRING_LIMIT`: decoded string literal exceeds 40,960 characters.
- `E_LEX_VERSION`: invalid version directive.

## Parsing

- `E_PARSE_BLOCK`: invalid or unterminated statement block.
- `E_PARSE_ASSIGN`: invalid reassignment.
- `E_PARSE_DECL`: invalid declaration.
- `E_PARSE_EXPECTED`: expected token was missing.
- `E_PARSE_EXPR`: expected expression.
- `E_PARSE_EXPR_DEPTH`: expression nesting exceeds the parser limit.
- `E_PARSE_EXPORT`: invalid export declaration.
- `E_PARSE_FOR`: invalid for-loop declaration.
- `E_PARSE_FUNCTION`: invalid function declaration.
- `E_PARSE_METHOD`: invalid user-defined method declaration.
- `E_PARSE_IF_EXPR`: invalid if expression.
- `E_PARSE_IMPORT`: invalid import declaration.
- `E_PARSE_LIBRARY`: invalid library declaration.
- `E_PARSE_NAME`: invalid qualified name.
- `E_PARSE_SWITCH`: invalid switch expression.
- `E_PARSE_STMT`: invalid statement.
- `E_PARSE_STMT_DEPTH`: recursive statement nesting exceeds the parser resource
  limit, including `else if` chains, expression blocks, and inline switch arms.
- `E_PARSE_TYPE`: invalid user-defined type declaration.
- `E_RESERVED_IDENTIFIER`: a Pine v5/v6 declaration uses a name reserved since
  v5. This check is declaration-specific: named arguments and qualified members
  remain valid, and native tuple/for-in binding exceptions are preserved except
  for the grammar keyword `in`. Pine v1-v4 retain their legacy names.
- `E_LANGUAGE_VERSION_DUPLICATE`: a recognized `//@version=N` directive,
  including the spaced-equals compatibility form, names a different version
  than the first directive. Repeating the same version is accepted.

## Semantic Analysis

- `E_CONST_DECL_VALUE`: a scalar `const` declaration is initialized with a
  value that is not available at compile time.
- `E_CONST_REASSIGN`: reassignment of a `const` declaration.
- `E_SIMPLE_DECL_VALUE`: an explicitly `simple` variable is initialized with a series value.
- `E_SIMPLE_REASSIGN`: a series value is assigned to an explicitly `simple` variable.
- `E_HOST_INPUT`: a host binding rejected malformed input before semantic
  analysis, such as invalid WASM library-source JSON.
- `E_LANGUAGE_VERSION_`: internal diagnostic-family prefix used to stop before
  ordinary semantic analysis; this prefix is not emitted as a complete code.
- `E_LANGUAGE_VERSION_CONFLICT`: root and host-provided library sources select
  different Pine language versions.
- `E_LANGUAGE_VERSION_UNSUPPORTED`: the selected Pine language version is
  outside the supported closed range v1 through v6.
- `E_LEGACY_INDICATOR_DECLARATION`: a legacy source has a missing, mixed, modern,
  or otherwise inadmissible indicator declaration; the verified v1-v4
  `study()` subsets are executable.
- `E_LEGACY_INPUT_OVERLOAD`: a Pine v1-v4 `input()` call has an ambiguous,
  uninferable, forged, or unsupported historical type selection; the call is
  rejected before canonical lowering or runtime.
- `E_LEGACY_INPUT_CONSTANT_CONTEXT`: a legacy input type constant such as
  `input.integer` is used outside the `type` selector of a versioned `input()`
  annotation; internal selector markers cannot be consumed as ordinary
  strings or propagated through aliases and expressions.
- `E_LEGACY_OUTPUT_ARGUMENT`: a Pine v1-v4 output call uses an invalid historical
  transparency/style value or mixes incompatible fill endpoints; the call is
  rejected before canonical lowering or runtime.
- `E_LEGACY_REFERENCE_GRAPH`: a Pine v1/v2 declaration graph has a duplicate or
  otherwise structurally invalid global declaration.
- `E_LEGACY_REFERENCE_GRAPH_LIMIT`: an active Pine v1/v2 declaration graph
  exceeds 256 nodes or 4096 dependency edges.
- `E_LEGACY_REFERENCE_GRAPH_UNSAFE`: a Pine v1/v2 declaration that actually
  requires self/forward graph resolution has an initializer containing a call,
  mutation, output, request, tuple, or complex control flow outside the
  side-effect-free scalar subset. Earlier source-order prerequisites that are
  neither predeclared nor reordered are checked by their ordinary analyzer
  path instead.
- `E_LEGACY_FORWARD_REFERENCE_UNSAFE`: a Pine v1/v2 current-bar forward
  dependency crosses a non-declaration statement or unsafe-initializer barrier
  and cannot be safely reordered.
- `E_LEGACY_REFERENCE_CYCLE`: Pine v1/v2 current-bar declaration dependencies
  contain a cycle with no deterministic source-compatible evaluation order.
- `E_LEGACY_REFERENCE_TYPE`: the bounded Pine v1/v2 declaration graph cannot
  infer one stable scalar type for a participating declaration.
- `E_LEGACY_RSI_OVERLOAD`: a v1-v4 `rsi(x, y)` call cannot select the
  historical length or two-series overload from the analyzed numeric types;
  the call is rejected instead of guessing modern `ta.rsi` behavior.
- `E_LEGACY_SECURITY_MERGE`: a v1-v4 `security` gaps/lookahead argument is not
  a compile-time bool or the corresponding `barmerge` constant; runtime
  alignment is not guessed from series metadata.
- `E_LEGACY_V3_NA_INFERENCE`: a Pine v3 untyped `na` declaration cannot infer
  exactly one stable scalar type from a later assignment because it is
  unresolved, collection/object-valued, or conflicts with another assignment;
  the declaration is rejected without relaxing v4-v6 typing.
- `E_LEGACY_VERSION_FEATURE`: a legacy source directly uses a qualified
  built-in spelling that was introduced by a later Pine dialect; canonical
  names produced internally by verified legacy translations remain allowed.

The legacy release audit compares every `E_LEGACY_*` and `W_LEGACY_*` token
emitted by semantic/runtime source with this document. All 16 current legacy
codes are listed here; Phase 11 adds no public diagnostic family and does not
change the current analysis `schemaVersion: 5` or runtime `schemaVersion: 8`.
- `E_ASSIGN_TYPE`: reassignment type mismatch.
- `E_BRANCH_RETURN`: an expression branch, including a recursively nested
  conditional leaf, does not end with a value-producing expression.
- `E_BRANCH_TYPE`: ternary branch type mismatch.
- `E_CALL_ARG_DUPLICATE`: a built-in call argument was provided more than once.
- `E_CALL_ARG_NAME`: unknown named argument.
- `E_CALL_ARG_ORDER`: positional argument followed a named argument in a
  built-in call.
- `E_CALL_ARG_TYPE`: argument type does not satisfy the built-in signature.
- `E_CALL_ARG_VALUE`: argument type is valid, but the value is outside the
  supported range.
- `E_CALL_ARITY`: wrong number of call arguments.
- `E_CALL_TARGET`: invalid function call target.
- `E_CONDITION_TYPE`: condition expression is not bool.
- `E_DECL_TYPE`: typed declaration uses a type name outside the supported
  subset.
- `E_DECL_VALUE`: declaration initializer is not a value-producing expression.
- `E_FUNCTION_ARG_DUPLICATE`: user-defined function argument was provided more
  than once.
- `E_FUNCTION_ARG_NAME`: unknown user-defined function named argument.
- `E_FUNCTION_DEFAULT`: unsupported function default expression; defaults are
  limited to scalar literals, signed numeric literals, supported built-in input
  variables and named constants, without calls, user variables or calculations.
- `E_FUNCTION_DEFAULT_TYPE`: function default is incompatible with its declared
  scalar type, uses untyped na, uses v6 bool na, defaults a reference parameter, or resolves
  an omitted default to a reference value in the caller.
- `E_FUNCTION_ARG_ORDER`: positional argument followed a named argument in a
  user-defined function call.
- `E_FUNCTION_ARG_TYPE`: user-defined function argument type does not match the
  declared parameter.
- `E_FUNCTION_ARITY`: wrong number of user-defined function arguments.
- `E_FUNCTION_DUPLICATE`: user-defined function name was declared more than
  once.
- `E_FUNCTION_CALL_DEPTH`: user-defined function or method call nesting exceeds
  the semantic analysis limit.
- `E_FUNCTION_NAME`: user-defined function name conflicts with an existing
  symbol or built-in.
- `E_FUNCTION_PARAM`: user-defined function parameter list is invalid.
- `E_FUNCTION_PARAM_TYPE`: user-defined function parameter declares a type
  outside the supported subset.
- `E_FUNCTION_RETURN`: user-defined function block does not end with a
  value-producing or valid void-producing final statement.
- `E_UDT_ASSIGN_TYPE`: reassignment changed a local user-defined type identity.
- `E_UDT_CONSTRUCTOR_ARG`: user-defined type constructor arguments do not match
  declared fields.
- `E_UDT_DECL_LOCATION`: user-defined type declaration is not top-level.
- `E_UDT_DUPLICATE`: duplicate user-defined type declaration.
- `E_UDT_FIELD_DUPLICATE`: duplicate field in a user-defined type declaration.
- `E_UDT_FIELD_TYPE`: unsupported or unknown user-defined type field type.
- `E_UDT_FIELD_DEFAULT`: a UDT field default is not a compatible literal or built-in variable.
- `E_UDT_COPY_ARG`: UDT copy has invalid arguments or a mismatched object type.
- `E_UDT_MATRIX_ARG`: UDT matrix construction has invalid argument binding, dimension types, or element identity.
- `E_UDT_FIELD_MUTATION`: field reassignment targets a value that is not a
  supported local user-defined type.
- `E_UDT_FIELD_HISTORY`: Pine v6 rejects history directly on a UDT field;
  reference `(object[offset]).field` or store the field in a variable first.
- `E_UDT_NA_FIELD`: execution attempted to read a field of an undefined (`na`)
  user-defined object. Test the object with `na()` before dereferencing it.
- `E_UDT_UNKNOWN_FIELD`: field read references a field not declared on the
  receiver's user-defined type.
- `E_CHART_POINT_NA_FIELD`: execution attempted to read coordinates or copy an
  undefined (`na`) chart.point. Field assignment to an undefined point remains
  a no-op; coordinate consumers still dereference their point argument.
- `E_CHART_POINT_UNKNOWN_FIELD`: field read or mutation references a field not
  declared on `chart.point`.
- `E_METHOD_ARG_TYPE`: user-defined method argument type does not match the
  declared parameter.
- `E_METHOD_DECL_LOCATION`: user-defined method declaration is not top-level.
- `E_METHOD_DUPLICATE`: duplicate method declaration for the same receiver
  type and method name.
- `E_METHOD_PARAM`: user-defined method parameter list is invalid.
- `E_METHOD_RECEIVER_TYPE`: user-defined method receiver type is missing,
  malformed, or does not match the call receiver.
- `E_METHOD_VERSION`: a user-defined method declaration requires Pine v5 or
  later; Pine v1-v4 do not admit method declarations.
- `E_RECURSIVE_METHOD`: recursive user-defined method call is not supported.
- `E_LOWERING_BUDGET`: lowering exceeded the supported inline depth, HIR node,
  or generated temporary-symbol budget.
- `E_MAP_ASSIGN_TYPE`: reassignment changed a map key/value template identity.
- `E_IMPORT_CYCLE`: import dependency graph contains a cycle.
- `E_IMPORT_ALIAS_REQUIRED`: an import key is malformed and provides no
  library name from which to derive the optional implicit alias.
- `E_IMPORT_CONST_VALUE`: an exported library constant is not a const
  expression in the supported import subset.
- `E_IMPORT_DUPLICATE_ALIAS`: root imports reuse the same alias.
- `E_IMPORT_DUPLICATE_EXPORT`: a library exports the same name more than once.
- `E_IMPORT_FUNCTION_SIDE_EFFECT`: an exported library function uses side
  effects that are not supported in imported functions.
- `E_IMPORT_INVALID_LIBRARY`: host-provided library source does not contain
  exactly one library declaration.
- `E_IMPORT_MISSING_LIBRARY`: an import key has no host-provided source.
- `E_IMPORT_PRIVATE_SYMBOL`: root code accessed a non-exported library symbol,
  including a private library user-defined type.
- `E_IMPORT_UNSUPPORTED_METHOD`: root code accessed a library method through an
  import alias or an imported UDT receiver, but imported method dispatch is
  outside the current supported subset.
- `E_IMPORT_UNSUPPORTED_UDT`: root code accessed an exported library
  user-defined type, but imported UDT identity is outside the current supported
  subset.
- `E_IMPORT_UNKNOWN_EXPORT`: root code accessed an export that the library does
  not declare.
- `E_RECURSIVE_FUNCTION`: recursive user-defined function call is not supported.
- `E_LOOP_CONTROL`: loop control statement is used outside a supported loop
  context.
- `E_LOOP_RANGE_TYPE`: for-loop range bounds are not integer-compatible.
- `E_LOOP_RETURN`: loop expression result type is not compatible with the
  surrounding expression.
- `E_LOOP_STEP`: for-loop step is invalid.
- `E_OPERATOR_TYPE`: operator does not accept the operand types.
- `E_SCRIPT_DECL_DUPLICATE`: more than one top-level script declaration was
  found.
- `E_SCRIPT_DECL_LOCATION`: `indicator`, `strategy`, or `library` declaration is
  not in a supported top-level location.
- `E_SEMA_EXPR_DEPTH`: expression nesting exceeds the semantic analysis limit.
- `E_TUPLE_ARITY`: tuple assignment target count does not match value count.
- `E_TUPLE_UDT_ARRAY_IDENTITY`: a tuple expression, ordinary declaration,
  reassignment, or call-return slot containing a user-defined-type array does
  not resolve to one stable concrete element identity.
- `E_TUPLE_TYPE`: tuple assignment value is not a tuple.
- `E_UNKNOWN_COLOR`: color literal or color constant cannot be resolved.
- `E_UNKNOWN_FUNCTION`: function call target cannot be resolved.
- `E_UNKNOWN_METHOD`: method call target cannot be resolved for the receiver.
- `E_UNKNOWN_SYMBOL`: symbol cannot be resolved.
- `E_UNSUPPORTED_FEATURE`: recognized feature is outside the current supported
  subset.

## Runtime

- `E_STANDARD_OHLC_INPUT`: an enabled Heikin-Ashi standard-price profile lacks
  the exact host observation, receives invalid/misaligned standard OHLC, or
  requests the unsupported history-tick dual-price combination. Input rejection
  before execution is retryable; synthetic chart prices are never substituted.
- `E_RUNTIME`: runtime execution emitted a host-visible diagnostic.
- `E_UNSUPPORTED_ALERT_PLACEHOLDER`: a triggered `alertcondition` message
  references a named plot with no numeric value on the current bar. The alert
  event is suppressed, the diagnostic is deduplicated by message, and the
  indicator continues to execute.
- `W_LEGACY_SECURITY_LOOKAHEAD`: a reached legacy `security` callsite uses
  historical lookahead-on alignment, whether by v1/v2 default or explicit
  selection, and can repaint. The warning
  is emitted once per distinct callsite in stable order and does not fail
  execution.
- `E_STRATEGY_MODE`: strategy-only feature is used outside `strategy()` mode or
  an unsupported strategy mode was requested.
- `E_STRATEGY_MARGIN`: supported strategy entry fill requires more margin than
  available simulated equity.
- `E_STRATEGY_PRICE`: strategy order fill price is not finite.
- `E_STRATEGY_QTY`: low-level broker placement receives an invalid strategy
  quantity. Script-level `strategy.entry` and `strategy.order` stop execution
  with a runtime error for invalid nonzero quantities; zero is a no-op and
  `na` selects declared default sizing.
- `E_STRATEGY_CLOSE_QTY`: `strategy.close` quantity is not finite and positive.
- `E_STRATEGY_CLOSE_QTY_PERCENT`: `strategy.close` percent quantity is not
  finite and positive.
- `E_STRATEGY_EXIT_ENTRY`: `strategy.exit` could not use an active pending entry
  attachment shape. Plain unmatched explicit `from_entry` calls in supported
  exit shapes are no-ops instead.
- `E_STRATEGY_EXIT_MINTICK`: `strategy.exit` tick conversion requires a finite
  positive minimum tick.
- `E_STRATEGY_EXIT_PRICE`: `strategy.exit` price argument is not finite. A
  price that evaluates to Pine `na` is unspecified, exactly like an omitted
  argument, and does not raise this code.
- `E_STRATEGY_EXIT_QTY`: `strategy.exit` quantity is not finite and positive.
- `E_STRATEGY_EXIT_QTY_PERCENT`: `strategy.exit` percent quantity is not finite
  and positive.
- `E_STRATEGY_EXIT_TICKS`: `strategy.exit` tick distance is not finite and
  positive. A tick distance that evaluates to Pine `na` is unspecified and does
  not raise this code.
- `E_MAGNIFIER_DUPLICATE_CHART_BAR`: host magnifier input repeats the same
  chart bar index.
- `E_MAGNIFIER_DUPLICATE_TICK`: host magnifier ticks for a chart bar repeat a
  timestamp.
- `E_MAGNIFIER_UNSORTED_TICKS`: host magnifier ticks for a chart bar are not
  strictly increasing in time.
- `E_MAGNIFIER_MAX_INTRABARS`: host magnifier input exceeds 200000
  lower-timeframe bars.
- `E_MAGNIFIER_INVALID_BAR`: a magnifier lower-timeframe bar is not a finite
  OHLC bar.
- `E_MAGNIFIER_CHART_BAR_RANGE`: a magnifier group index is outside the
  supplied chart-bar range.
- `E_MAGNIFIER_CHART_BAR_COUNT_REQUIRED`: one-bar incremental or
  realtime-history execution received non-empty magnifier input without a
  complete chart-bar-count preflight before bar zero.
- `E_MAGNIFIER_SCHEMA_VERSION`: magnifier host input schemaVersion is not 1.
- `E_MAGNIFIER_MALFORMED`: magnifier host JSON cannot be decoded.
- `E_MAGNIFIER_FORMING_BAR`: magnifier input targets a live/forming or
  live-confirmed realtime bar.
- `W_MAGNIFIER_FALLBACK`: magnifier data is absent for a chart bar, so the
  runtime uses that bar's standard OHLC path.
- `W_MAGNIFIER_GAP`: magnifier data has a gap at a chart bar, so the runtime
- `E_SESSION_SCHEMA_VERSION`: session window host input schemaVersion is not 1.
- `E_SESSION_MALFORMED`: session window host JSON cannot be decoded.
- `E_SESSION_DUPLICATE_BAR`: session window input repeats a barIndex.
- `E_SESSION_EMPTY_ID`: session window input has an empty windowId or tradingDayId.
- `E_SESSION_COVERAGE`: session window input is missing a required chart barIndex.
- `E_SESSION_HISTORY_CHANGED`: session window replacement/extension changes an executed confirmed or forming bar's ids, or enables host-window mode after UTC execution.
  uses that bar's standard OHLC path.


## Streaming replica

These errors reject an incoming delta without mutating the consumer result or
revision. They do not change the existing runtime output schema.

- `E_STREAM_SCHEMA`: changes schema is unsupported; schemas 2, 3 and 4 are
  accepted, but gradient fill data requires schema 4.
- `E_STREAM_GRADIENT`: a typed change has non-finite gradient values, invalid
  color encodings, or a fill-add sample count inconsistent with its colors.
- `E_STREAM_REVISION`: revision does not immediately follow baseRevision.
- `E_STREAM_STALE`: change revision precedes the consumer's current revision.
- `E_STREAM_CONFLICT`: the current revision has a different payload, or was
  installed from a snapshot without a known last payload. Only an identical
  retransmission of the last applied delta is a no-op.
- `E_STREAM_GAP`: baseRevision does not match the consumer cursor; restore an
  authoritative snapshot with its revision before continuing.
- `E_STREAM_ORIGIN`: `retainedFrom` moved earlier than the consumer window;
  restore an authoritative snapshot that includes `retainedFrom`.
- `E_REQUEST_FEED_TIME`: a requested-context bar is duplicate, stale, or out of
  order relative to provider and confirmed request history.
- `E_REQUEST_FEED_FORMING`: a requested-context historical append arrived while
  a forming request bar is open, or a confirm/replace time does not match.
- `E_HISTORY_CORRECT`: historical correction `from_time` is after confirmed
  history, or the replacement bars do not follow the retained prefix.
- `E_HISTORY_CLOCK`: historical correction mixed execution timestamps with a
  prefix recorded without them, or omitted timestamps when the prefix has them.
- `E_HISTORY_EXTENSION_UNSUPPORTED`: extending a fixed history could differ
  from one dataset of every bar. The script reads where the dataset ends,
  requests other data or sets `calc_bars_count`, or the runtime has external
  execution, Bar Magnifier input, session windows, a chart bar calendar,
  standard OHLC prices or initial context windows. The refusal happens before
  any state changes; rebuild over the complete dataset instead.
- `E_ORDERED_CHART_INPUT`: an ordered chart snapshot has decreasing bar times,
  closed flags or execution clocks that do not match the bars, or a confirmed
  bar after an unconfirmed one; or it carries a strategy, which needs external
  accounts, or execution passes or a schedule on the close-only external batch.
  Reported before execution; see ORDERED_CHART_INPUT.md.
- `E_RUNTIME_POISONED`: a historical runtime is asked to execute after an earlier
  bar execution error. Rebuild it before retrying; validation failures before
  execution do not disable the runtime, and realtime transactions retain their
  previous session on failure.
- `E_EXECUTION_BUDGET`: a chart-bar execution exhausted its configured evaluation
  steps or aggregate loop iterations. Requested evaluation and strategy fill
  recalculation share this allowance; see EXECUTION_LIMITS.md.
- `E_RESOURCE_BUDGET`: a chart-bar execution exhausted its configured logical
  collection allocation/copy allowance or numerical matrix work allowance.
  Realtime preparation, requested evaluation and strategy fill recalculation
  share the allowance. Realtime failure preserves the published state, delta
  and revision; historical execution failure poisons that instance. See
  EXECUTION_SEMANTICS.md for ResourceLimits and its payload/RSS boundary.
- `E_VALUEWHEN_BUDGET`: retained or actively evaluated `ta.valuewhen` events
  exceed the optional logical event limit, or their aggregate count overflows.
  A rejected configuration keeps its prior limits and state; a rejected realtime
  execution keeps its result, delta cache and revision. See EXECUTION_LIMITS.md
  for requested-checkpoint accounting and the event-count scope.

## External execution

- `E_NATIVE_RISK_UNSUPPORTED`: a native risk declaration cannot be resolved in
  the supported immutable scalar/positive-limit profile. Registration does not
  execute user side effects or disregard rules in unexecuted branches. The
  historical instance is poisoned by this execution failure; rebuild it with
  supported inputs. External Host negotiation keeps its separate diagnostics.

- `E_EXTERNAL_FEEDBACK_COUNT`: account frames do not match the supplied bar count.
- `E_EXTERNAL_UNSUPPORTED`: external mode rejects an unsupported strategy setting,
  account field, order argument or malformed account/pass state. No native broker
  fallback is performed.

See [external account feedback](EXTERNAL_BROKER_V1.md).
