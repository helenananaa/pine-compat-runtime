//! Replay supplied observations without adding feed events or clocks.
//! Only an explicit mid-bar chart load can settle orders over an elapsed range.
use pine_runtime::{Bar, BarUpdate, BarUpdateKind, RealtimeRuntime, RealtimeUpdateContext};
use serde::{Deserialize, Deserializer, de};

// serde's struct representation also accepts positional arrays. Require
// named fields, including inside the update list, without losing duplicate
// field checks or materializing a second JSON tree.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Named<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Named<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object with named fields")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(Named(std::marker::PhantomData))
    }
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Trace {
    schema_version: u32,
    updates: Vec<Object<Observation>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Observation {
    kind: BarUpdateKind,
    bar: Object<ChartBar>,
    #[serde(default, deserialize_with = "present")]
    execution_time: Option<i64>,
    #[serde(default, deserialize_with = "present")]
    opening_update: Option<bool>,
}

#[derive(Deserialize)]
#[serde(transparent)]
struct ChartBar(#[serde(with = "BarFields")] Bar);

#[derive(Deserialize)]
#[serde(remote = "Bar", deny_unknown_fields)]
struct BarFields {
    time: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

pub(super) fn replay(
    session: &mut RealtimeRuntime<'_>,
    history: &[Bar],
    times: Option<&[i64]>,
    json: &str,
) -> Result<(), String> {
    let Object(trace): Object<Trace> =
        serde_json::from_str(json).map_err(|err| format!("invalid realtime updates: {err}"))?;
    if trace.schema_version != 1 {
        return Err(format!(
            "unsupported realtime updates schema version {}",
            trace.schema_version
        ));
    }
    if trace.updates.is_empty() {
        return Err("realtime updates must contain at least one observation".to_owned());
    }
    for (index, Object(observation)) in trace.updates.into_iter().enumerate() {
        let Object(ChartBar(bar)) = observation.bar;
        if observation.kind == BarUpdateKind::Historical {
            return Err(format!("updates[{index}] must be forming or confirmed"));
        }
        if bar.low > bar.high
            || !(bar.low..=bar.high).contains(&bar.open)
            || !(bar.low..=bar.high).contains(&bar.close)
            || bar.volume < 0.0
        {
            return Err(format!("updates[{index}] invalid OHLCV range"));
        }
        let update = BarUpdate {
            bar,
            kind: observation.kind,
        };
        let context = RealtimeUpdateContext {
            execution_time: observation.execution_time,
            opening_update: observation.opening_update,
        };
        if index == 0 {
            session.seed_with_update(history, times, update, context)
        } else {
            session.update_with_context_without_output(update, context)
        }
        .map_err(|err| format!("runtime failed at updates[{index}]: {}", err.message))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(kind: &str, time: i64, close: f64, now: i64) -> serde_json::Value {
        json!({"kind":kind,"executionTime":now,"bar":{
            "time":time,"open":close,"high":close,"low":close,"close":close,"volume":1.0
        }})
    }

    fn trace(updates: Vec<serde_json::Value>) -> String {
        json!({"schemaVersion":1,"updates":updates}).to_string()
    }

    #[test]
    fn observed_prices_fill_on_the_next_supplied_update_and_leave_the_last_bar_open() {
        let analysis = pine_sema::analyze_source(&pine_syntax::SourceFile::new(
            "observations.pine",
            r#"//@version=6
strategy("Ticks", calc_on_every_tick=true, calc_on_order_fills=true)
varip int n=0
n+=1
if n==1
    strategy.entry("L",strategy.long,qty=1)
if n==3
    strategy.close("L")
plot(n)
plot(timenow)
"#,
        ));
        let hir = analysis.hir.unwrap();
        let mut session = RealtimeRuntime::new(&hir);
        let mut second = item("forming", 0, 12., 20);
        second["bar"]["open"] = json!(10);
        second["bar"]["low"] = json!(10);
        let mut close = second.clone();
        close["kind"] = json!("confirmed");
        close["executionTime"] = json!(30);
        let updates = trace(vec![
            item("forming", 0, 10., 10),
            second,
            close,
            item("forming", 60000, 15., 60010),
        ]);
        replay(&mut session, &[], None, &updates).unwrap();
        assert_eq!(session.confirmed_bar_count(), 1);
        assert_eq!(session.forming_bar_time(), Some(60000));
        let result = session.result();
        assert_eq!(result.plots[0].values[1].as_i64(), Some(4));
        assert_eq!(result.plots[1].values[1].as_i64(), Some(60010));
        let strategy = result.strategy.unwrap();
        assert_eq!(strategy.trades.len(), 1);
        assert_eq!(strategy.trades[0].entry_price, 12.);
        assert_eq!(strategy.trades[0].exit_price, 15.);
        assert!(
            session
                .confirmed_result()
                .strategy
                .unwrap()
                .trades
                .is_empty()
        );
    }

    #[test]
    fn rejects_unknown_fields_invalid_ranges_and_out_of_order_observations() {
        let analysis = pine_sema::analyze_source(&pine_syntax::SourceFile::new(
            "observations.pine",
            "//@version=6\nindicator(\"Updates\")\nplot(close)\n",
        ));
        let hir = analysis.hir.unwrap();
        let first = item("forming", 10, 10., 11);
        let mut malformed = first.clone();
        malformed["bar"]["closing"] = json!(true);
        let mut bad = first.clone();
        bad["bar"]["low"] = json!(12);
        let mut repeated = first.clone();
        repeated["openingUpdate"] = json!(true);
        let mut positional = first.clone();
        positional["bar"] = json!([10, 10, 10, 10, 10, 1]);
        let mut null_flag = first.clone();
        null_flag["openingUpdate"] = json!(null);
        for (data, message) in [
            (json!([1, [first.clone()]]).to_string(), "object"),
            (
                trace(vec![json!(["forming", first["bar"], 11, true])]),
                "object",
            ),
            (trace(vec![positional]), "object"),
            (trace(vec![null_flag]), "bool"),
            (
                r#"{"schemaVersion":1,"schemaVersion":1,"updates":[]}"#.to_owned(),
                "duplicate",
            ),
            (trace(vec![]), "at least one"),
            (
                r#"{"schemaVersion":2,"updates":[]}"#.to_owned(),
                "schema version",
            ),
            (trace(vec![malformed]), "unknown field"),
            (trace(vec![bad]), "OHLCV"),
            (
                trace(vec![item("historical", 0, 10., 1)]),
                "forming or confirmed",
            ),
            (
                trace(vec![first.clone(), repeated]),
                "opening_update cannot repeat",
            ),
            (
                trace(vec![first, item("confirmed", 20, 12., 21)]),
                "updates[1]",
            ),
        ] {
            let error = replay(&mut RealtimeRuntime::new(&hir), &[], None, &data).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }
}
