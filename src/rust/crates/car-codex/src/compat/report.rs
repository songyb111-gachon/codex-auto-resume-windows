//! `compat/report.py`: the report the watcher writes, and every surface's view of it.
//!
//! A view is built from the report and the data in force, never from a guess; a report that is damaged or about
//! another binary is UNKNOWN rather than rendered. Everything here reads a report as the reference reads a dict:
//! a value of the wrong kind refuses the report (`None`), and the one exception the reference lets through - the
//! OverflowError of a time that is an int too large for a float - is let through here too.

use car_machine::compat::model::{EPOCH_MAX, EPOCH_MIN, product_key, safe_version};
use car_machine::domain::states::epoch;
use car_machine::json::{Int, Map, Str, Value};
use car_machine::lax::{Decode, Lax, Number};
use car_machine::pyval::{self, Py};
use car_machine::vocab_gen::compat_model as words;

use super::facts::{
    Capabilities, Checks, Data, Engine, Signature, Standing, Verdict, text, word_of,
};
use super::standing::{
    BETA_CHECKS, CAPABILITIES, READ_CHECKS, SEND_GATE, UNAVAILABLE, aggregate, evaluate_typed,
    needs_read, own_reason, second_way,
};

/// Carry a beta verdict only beside the failure it was asked about.
fn beta_checks(given: &Checks, checks: &mut Checks) {
    let reads = READ_CHECKS
        .into_iter()
        .filter(|_| crate::documented::on())
        .map(|(db, name)| (db, name, true));
    for (db, name, read) in std::iter::once(("queue_flags", BETA_CHECKS[0], false)).chain(reads) {
        if (checks.is(db, Verdict::Fail) || (read && needs_read(checks, db)))
            && let Some(result) = given.get(name)
            && (result.is_result() || (read && result == Verdict::Unknown))
        {
            checks.put(name, result);
        }
    }
}

pub const REPORT_FORMAT: &str = words::REPORT_FORMAT;

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    match value {
        Value::Object(map) => map.get(key).unwrap_or(&NULL),
        _ => &NULL,
    }
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(Str::from(key), value);
    }
    Value::Object(map)
}

/// What refused a report: a ValueError or TypeError (the report is None), or an exception let through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    No,
    Raised(&'static str),
}

pub(super) type Clean<T> = Result<T, Refused>;

fn raised(class: &'static str) -> Refused {
    match class {
        "ValueError" | "TypeError" | "AttributeError" => Refused::No,
        other => Refused::Raised(other),
    }
}

/// `_finite_number(value)`.
pub fn finite_number(value: &Value) -> Py<bool> {
    Ok(matches!(value, Value::Int(_) | Value::Float(_)) && pyval::is_finite(value)?)
}

fn as_float(value: &Value) -> f64 {
    pyval::Num::of(value).map_or(f64::NAN, pyval::Num::as_f64)
}

/// `_epoch_or_none(value)`.
fn epoch_or_none(value: &Value) -> Clean<Option<f64>> {
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    if !epoch(value, EPOCH_MIN, EPOCH_MAX, false, true).map_err(raised)? {
        return Err(Refused::No);
    }
    Ok(Some(as_float(value)))
}

/// An absent field, or one `read` takes. Anything else refuses the report.
fn optional<T>(value: &Value, read: impl FnOnce(&Value) -> Option<T>) -> Clean<Option<T>> {
    match value {
        Value::Null => Ok(None),
        _ => read(value).map(Some).ok_or(Refused::No),
    }
}

/// `_small_int_or_none(value)`.
fn small_int_or_none(value: &Value) -> Clean<Option<i64>> {
    optional(value, |value| {
        i64::decode(value).filter(|n| (0..=2_147_483_647).contains(n))
    })
}

fn hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Engine {
    /// `_clean_engine(value)`.
    pub(super) fn read(value: &Value) -> Clean<Engine> {
        let Value::Bool(found) = get(value, "found") else {
            return Err(Refused::No);
        };
        Ok(Engine {
            found: *found,
            version: optional(get(value, "version"), |version| {
                safe_version(version)
                    .and_then(|_| pyval::text(version))
                    .map(str::to_owned)
            })?,
            signature: optional(get(value, "signature"), Signature::decode)?.map(Lax::Typed),
            path_digest: optional(get(value, "path_digest"), |digest| {
                String::decode(digest).filter(|digest| hex64(digest))
            })?,
            candidates: optional(get(value, "candidates"), |count| {
                i64::decode(count).filter(|n| (0..=1000).contains(n))
            })?,
        })
    }
}

impl Data {
    /// `_clean_data(value)`.
    fn read(value: &Value) -> Clean<Data> {
        if !matches!(value, Value::Object(_)) {
            return Err(Refused::No);
        }
        let bundled_sequence = small_int_or_none(get(value, "bundled_sequence"))?;
        let cache_sequence = small_int_or_none(get(value, "cache_sequence"))?;
        let fetched_at = epoch_or_none(get(value, "fetched_at"))?;
        let word = |key: &str, members| word_of(get(value, key), members).ok_or(Refused::No);
        let Value::Bool(expired) = get(value, "expired") else {
            return Err(Refused::No);
        };
        Ok(Data {
            bundled: word("bundled", words::BUNDLED_STATES)?,
            bundled_sequence,
            cache: word("cache", words::CACHE_STATES)?,
            cache_sequence,
            cache_origin: optional(get(value, "cache_origin"), |origin| {
                word_of(origin, words::CACHE_ORIGINS)
            })?,
            fetched_at,
            source: word("source", words::DATA_SOURCES)?,
            expired: *expired,
        })
    }
}

impl Standing {
    fn read(name: &'static str, tier: &'static str, entry: &Value) -> Clean<Standing> {
        if matches!(entry, Value::Null) {
            return Ok(Standing::unknown(name, tier, "local_check_unavailable"));
        }
        let Value::Object(fields) = entry else {
            return Err(Refused::No);
        };
        let field = |key: &str| fields.get(key).unwrap_or(&car_machine::json::NULL);
        let word = |key: &str, members| word_of(field(key), members).ok_or(Refused::No);
        let state = word("state", words::STATES)?;
        let reason = word("reason", words::RESOLUTION_REASONS)?;
        let source = word("source", words::SOURCES)?;
        if !pyval::is(field("tier"), tier) || own_reason(state).is_some_and(|own| own != reason) {
            return Err(Refused::No);
        }
        let registry_reason = match fields.get("registry_reason") {
            Some(why) => Some(word_of(why, words::REGISTRY_REASONS).ok_or(Refused::No)?),
            None => None,
        };
        Ok(Standing {
            name,
            state,
            reason,
            source: Some(source.to_owned()),
            tier,
            registry_reason: registry_reason.map(str::to_owned),
        })
    }
}

impl Capabilities {
    /// `_clean_capabilities(value)`.
    fn read(value: &Value) -> Clean<Capabilities> {
        let Value::Object(map) = value else {
            return Err(Refused::No);
        };
        let entries = CAPABILITIES.iter().map(|(name, _, tier)| {
            Standing::read(
                name,
                tier,
                map.get(*name).unwrap_or(&car_machine::json::NULL),
            )
        });
        entries.collect::<Clean<_>>().map(Capabilities)
    }
}

/// A report that passed every check a reader makes of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub checked_at: f64,
    pub product: String,
    pub engine: Engine,
    pub data: Data,
    pub overall: &'static str,
    pub checks: Checks,
    pub capabilities: Capabilities,
    /// The gate's word, where the watcher said it.
    pub acting: Option<&'static str>,
}

impl Report {
    pub fn to_value(&self) -> Value {
        let mut report = Map::new();
        report.insert(Str::lit("format"), Value::lit(REPORT_FORMAT));
        report.insert(Str::lit("checked_at"), Value::Float(self.checked_at));
        report.insert(Str::lit("product"), Value::from(self.product.as_str()));
        report.insert(Str::lit("engine"), self.engine.to_value());
        report.insert(Str::lit("data"), self.data.to_value());
        report.insert(Str::lit("overall"), Value::lit(self.overall));
        report.insert(Str::lit("checks"), Value::Object(self.checks.to_map()));
        report.insert(
            Str::lit("capabilities"),
            Value::Object(self.capabilities.to_map()),
        );
        if let Some(acting) = self.acting {
            report.insert(Str::lit("acting"), Value::lit(acting));
        }
        Value::Object(report)
    }
}

/// How far in the future a report may be dated: a reader's clock against the watcher's.
pub const AHEAD_SECONDS: f64 = 300.0;

/// `validate_report(value, now=)`: the report as a reader may use it, or None. `Err` is an exception the reference
/// lets out (an OverflowError).
pub fn validate_report(value: &Value, now: Option<f64>) -> Py<Option<Report>> {
    match validated(value, now) {
        Ok(report) => Ok(Some(report)),
        Err(Refused::No) => Ok(None),
        Err(Refused::Raised(class)) => Err(class),
    }
}

fn validated(value: &Value, now: Option<f64>) -> Clean<Report> {
    if !matches!(value, Value::Object(_)) || !pyval::is(get(value, "format"), REPORT_FORMAT) {
        return Err(Refused::No);
    }
    let checked = get(value, "checked_at");
    if !epoch(checked, EPOCH_MIN, EPOCH_MAX, false, true).map_err(raised)? {
        return Err(Refused::No);
    }
    if let Some(now) = now
        && pyval::greater(checked, &Value::Float(now + AHEAD_SECONDS)).map_err(raised)?
    {
        return Err(Refused::No);
    }
    let product = get(value, "product");
    let product = pyval::text(product)
        .filter(|text| *text == "unknown" || product_key(product).is_some())
        .ok_or(Refused::No)?;
    let Value::Object(given) = get(value, "checks") else {
        return Err(Refused::No);
    };
    let given = Checks::of_map(given);
    let mut checks = Checks::default();
    for name in words::CHECKS {
        let result = given.get(name).unwrap_or(Verdict::Unavailable);
        if !result.is_result() {
            return Err(Refused::No);
        }
        checks.put(name, result);
    }
    beta_checks(&given, &mut checks);
    let capabilities = Capabilities::read(get(value, "capabilities"))?;
    let engine = Engine::read(get(value, "engine"))?;
    // Positive evidence can lift only a capability proven locally. Reuse
    // the evaluator so the alternate route retains its own checks and cap.
    let local = evaluate_typed(&checks, &engine.version_value(), &[]);
    // A discovered engine is bound by its path and signature. Only an unbound
    // observation relies on the separate enumeration of candidate paths.
    let bound = engine.bound() || engine.candidates.is_some_and(|count| count != 0);
    for (claimed, proven) in capabilities.iter().zip(local.iter()) {
        if !matches!(claimed.state, "COMPATIBLE" | "VERIFIED" | "CHECKED") {
            continue;
        }
        if proven.state != "COMPATIBLE"
            || (SEND_GATE.contains(&claimed.name) && !bound)
            || (claimed.name == "exact_thread_recovery"
                && second_way(&checks)
                && claimed.state != "COMPATIBLE")
        {
            return Err(Refused::No);
        }
    }
    Ok(Report {
        checked_at: as_float(checked),
        product: product.to_owned(),
        engine,
        data: Data::read(get(value, "data"))?,
        overall: capabilities.overall(),
        checks,
        capabilities,
        acting: optional(get(value, "acting"), |acting| {
            word_of(acting, words::ENGINE_STATES)
        })?,
    })
}

/// `build_report(...)`: a report ready to write, validated before it is returned. `Err` is the ValueError of a
/// report that failed its own validation (or an exception let through).
pub fn build_report(
    checked_at: f64,
    product: &str,
    engine: Value,
    data: Value,
    checks: &Map,
    capabilities: Value,
    acting: Option<&str>,
) -> Py<Value> {
    let product = if product_key(&Value::from(product)).is_some() {
        product
    } else {
        "unknown"
    };
    let mut all: Map = words::CHECKS
        .iter()
        .map(|name| {
            let result = checks.get(*name).cloned();
            (
                Str::lit(name),
                result.unwrap_or_else(|| Value::lit(UNAVAILABLE)),
            )
        })
        .collect();
    let mut kept = Checks::of_map(&all);
    beta_checks(&Checks::of_map(checks), &mut kept);
    for name in BETA_CHECKS {
        if let Some(result) = kept.get(name) {
            all.insert(Str::lit(name), Value::lit(result.word()));
        }
    }
    let mut report = Map::new();
    report.insert(Str::from("format"), Value::from(REPORT_FORMAT));
    report.insert(Str::from("checked_at"), Value::Float(checked_at));
    report.insert(Str::from("product"), Value::from(product));
    report.insert(Str::from("engine"), engine);
    report.insert(Str::from("data"), data);
    report.insert(
        Str::from("overall"),
        Value::from(aggregate(&capabilities, &SEND_GATE)?),
    );
    report.insert(Str::from("checks"), Value::Object(all));
    report.insert(Str::from("capabilities"), capabilities);
    if let Some(acting) = acting {
        report.insert(Str::from("acting"), Value::from(acting));
    }
    validate_report(&Value::Object(report), None)?
        .map(|report| report.to_value())
        .ok_or("ValueError")
}

/// `_all_unknown(reason)`.
pub fn all_unknown(reason: &'static str) -> Value {
    Value::Object(Capabilities::unknown(reason).to_map())
}

/// A report as readers see it, without the path digest or the signature.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub status: &'static str,
    pub overall: &'static str,
    pub acting: Option<&'static str>,
    pub checked_at: Option<f64>,
    pub found: bool,
    pub version: Option<String>,
    pub data: Option<Data>,
    pub checks: Checks,
    pub capabilities: Capabilities,
}

impl View {
    pub fn of(report: &Report) -> View {
        View {
            status: "ok",
            overall: report.overall,
            acting: report.acting,
            checked_at: Some(report.checked_at),
            found: report.engine.found,
            version: report.engine.version.clone(),
            data: Some(report.data.clone()),
            checks: report.checks.clone(),
            capabilities: report.capabilities.clone(),
        }
    }

    /// UNKNOWN for everything. `report` is the one that cannot be used any more, where there is one.
    pub fn unusable(status: &str, report: Option<&Report>) -> View {
        let (status, reason) = match status {
            "absent" => ("absent", "report_absent"),
            "stale" => ("stale", "report_stale"),
            "engine_changed" => ("engine_changed", "engine_changed"),
            "ok" => ("ok", "report_invalid"),
            _ => ("invalid", "report_invalid"),
        };
        let mut checks = Checks::default();
        for name in words::CHECKS {
            checks.put(name, Verdict::Unavailable);
        }
        View {
            status,
            overall: "unknown",
            acting: None,
            checked_at: report.map(|report| report.checked_at),
            found: report.is_some_and(|report| report.engine.found),
            version: report.and_then(|report| report.engine.version.clone()),
            data: report.map(|report| report.data.clone()),
            checks,
            capabilities: Capabilities::unknown(reason),
        }
    }

    pub fn to_map(&self) -> Map {
        let mut view = Map::new();
        view.insert(Str::lit("status"), Value::lit(self.status));
        view.insert(Str::lit("overall"), Value::lit(self.overall));
        view.insert(Str::lit("acting"), text(self.acting));
        view.insert(
            Str::lit("checked_at"),
            self.checked_at.map_or(Value::Null, Value::Float),
        );
        view.insert(
            Str::lit("engine"),
            object(vec![
                ("found", Value::Bool(self.found)),
                ("version", text(self.version.as_deref())),
            ]),
        );
        view.insert(
            Str::lit("data"),
            self.data.as_ref().map_or(Value::Null, Data::to_value),
        );
        view.insert(Str::lit("checks"), Value::Object(self.checks.to_map()));
        view.insert(
            Str::lit("capabilities"),
            Value::Object(self.capabilities.to_map()),
        );
        view
    }
}

/// `unusable_view(status, data=, checked_at=, engine=)`: [`View::unusable`] beside fields handed over as they are.
pub fn unusable_view(
    status: &str,
    data: Value,
    checked_at: Value,
    engine: Option<&Value>,
) -> Value {
    let mut view = View::unusable(status, None).to_map();
    view.insert(Str::lit("checked_at"), checked_at);
    view.insert(Str::lit("data"), data);
    if let Some(engine) = engine.filter(|engine| pyval::truthy(engine)) {
        view.insert(
            Str::lit("engine"),
            object(vec![
                ("found", Value::Bool(pyval::truthy(get(engine, "found")))),
                ("version", get(engine, "version").clone()),
            ]),
        );
    }
    Value::Object(view)
}

/// `view_of(report)`: [`View::of`] a report handed over by its fields' names, each as it is.
pub fn view_of(report: &Value) -> Value {
    let engine = get(report, "engine");
    let field = |key| (key, get(report, key).clone());
    object(vec![
        ("status", Value::from("ok")),
        field("overall"),
        field("acting"),
        field("checked_at"),
        (
            "engine",
            object(vec![
                ("found", get(engine, "found").clone()),
                ("version", get(engine, "version").clone()),
            ]),
        ),
        field("data"),
        field("checks"),
        field("capabilities"),
    ])
}

/// What a model may read of a view: codes, one small number and one timestamp.
#[derive(Clone, Debug, PartialEq)]
struct Summary {
    status: &'static str,
    overall: &'static str,
    acting: Option<&'static str>,
    source: &'static str,
    sequence: Option<Int>,
    cache: Option<&'static str>,
    checked_at: Option<Number>,
    /// Each capability's state and reason, in the view's order.
    capabilities: Vec<(Str, &'static str, &'static str)>,
}

impl Summary {
    /// A view can come from another program: what it does not say in this version's words is left out.
    fn read(view: &Value) -> Py<Summary> {
        let data = get(view, "data");
        let source = word_of(get(data, "source"), words::DATA_SOURCES).unwrap_or("none");
        let sequence = match source {
            "cache" => get(data, "cache_sequence"),
            "bundled" => get(data, "bundled_sequence"),
            _ => &car_machine::json::NULL,
        };
        let checked = get(view, "checked_at");
        let checked_at = if finite_number(checked)? {
            Number::decode(checked)
        } else {
            None
        };
        let listed = get(view, "capabilities");
        let empty = Map::new();
        let entries = match listed {
            Value::Object(entries) => entries,
            _ if !pyval::truthy(listed) => &empty,
            _ => return Err("AttributeError"),
        };
        let mut capabilities = Vec::new();
        for (name, entry) in entries {
            if !CAPABILITIES
                .iter()
                .any(|(each, _, _)| name.as_str() == Some(each))
            {
                continue;
            }
            let Value::Object(_) = entry else {
                return Err("AttributeError");
            };
            let Some(state) = word_of(get(entry, "state"), words::STATES) else {
                continue;
            };
            let reason = get(entry, "reason");
            pyval::hashable(reason)?;
            if let Some(reason) = word_of(reason, words::REASONS) {
                capabilities.push((name.clone(), state, reason));
            }
        }
        Ok(Summary {
            status: word_of(get(view, "status"), words::VIEW_STATUSES).unwrap_or("invalid"),
            overall: word_of(get(view, "overall"), words::ENGINE_STATES).unwrap_or("unknown"),
            acting: word_of(get(view, "acting"), words::ENGINE_STATES),
            source,
            sequence: match sequence {
                Value::Int(number) if !number.to_string().starts_with('-') => Some(number.clone()),
                _ => None,
            },
            cache: word_of(get(data, "cache"), words::CACHE_STATES),
            checked_at,
            capabilities,
        })
    }

    fn to_value(&self) -> Value {
        let capabilities: Map = self
            .capabilities
            .iter()
            .map(|(name, state, reason)| {
                let entry = object(vec![
                    ("state", Value::lit(state)),
                    ("reason", Value::lit(reason)),
                ]);
                (name.clone(), entry)
            })
            .collect();
        object(vec![
            ("status", Value::lit(self.status)),
            ("overall", Value::lit(self.overall)),
            ("acting", text(self.acting)),
            ("source", Value::lit(self.source)),
            (
                "sequence",
                self.sequence.clone().map_or(Value::Null, Value::Int),
            ),
            ("cache", text(self.cache)),
            (
                "checked_at",
                self.checked_at.as_ref().map_or(Value::Null, Number::encode),
            ),
            ("capabilities", Value::Object(capabilities)),
        ])
    }
}

/// `mcp_view(view)`: the compatibility summary a model may read.
pub fn mcp_view(view: &Value) -> Py<Value> {
    if matches!(view, Value::Object(_)) {
        return Ok(Summary::read(view)?.to_value());
    }
    let unusable = Value::Object(View::unusable("invalid", None).to_map());
    Ok(Summary::read(&unusable)?.to_value())
}

#[test]
fn an_unsupported_capability_cannot_claim_a_checked_tier() {
    let entry = car_machine::json::from_str(r#"{"state":"UNKNOWN","reason":"local_check_unavailable","source":"local","tier":"conservative"}"#).unwrap();
    for (name, checks, _) in CAPABILITIES {
        if checks.is_empty() {
            let value = Value::Object(Map::from([(Str::from(name), entry.clone())]));
            assert!(Capabilities::read(&value).is_err(), "{name}");
        }
    }
}
