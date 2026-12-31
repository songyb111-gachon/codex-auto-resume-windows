//! `control/analytics.py` (seat S7.3a2): the Dashboard's usage and token analytics (v0.6.20, usage_analytics) - its
//! card read (`advanced-analytics {days}`) and its CSV saved where the person chose (`advanced-analytics-csv {days,
//! path, replace}`). Each the long-lived bridge's, the Dashboard's alone; neither writes anything of the edition's
//! state. Labels are resolved now by core's own reader of each watched Codex home, never stored (B8).

use std::collections::{BTreeSet, HashMap};

use car_machine::json::{Int, Map, Str, Value};
use car_machine::localclock::LocalClock;
use car_machine::pyval;

use super::context::Context;
use super::kit::{field, get, int, object, text};
use super::meter::WINDOWS;
use super::resets::{Result, refusal, standing, state};
use crate::codex::finished::finished;
use crate::codex::home::codex_os;
use crate::codex::tokens;
use crate::state::Error;
use crate::vocabulary::{Measurement, OptionKey, Refusal, ReportRefusal};

pub mod rules;
use rules::{DAYS, DEFAULT_DAYS, MTOK, pace, route};

pub const CAPABILITY: &str = "usage_analytics";
pub const PROJECTS_LIMIT: usize = 50;
pub const CONVERSATIONS_LIMIT: usize = 50;
pub const COLUMNS: [&str; 8] = [
    "day",
    "project",
    "input",
    "cached",
    "output",
    "reasoning",
    "turns",
    "lifetime",
];
pub const FORMULA: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];
pub const NUMBERS: [&str; 5] = ["input", "cached", "output", "reasoning", "turns"];

/// `_days(runtime, value)`: the days asked for, or the capability's own choice where none was asked; None for a wrong
/// one.
pub fn days_of(runtime: &dyn Context, value: &Value) -> Option<i64> {
    let value = if matches!(value, Value::Null) {
        state(runtime, "options")
            .and_then(|state| state.options(&text(CAPABILITY)))
            .map(|options| {
                options
                    .get(OptionKey::AnalyticsDays.as_str())
                    .cloned()
                    .unwrap_or(int(DEFAULT_DAYS))
            })
            .unwrap_or(int(DEFAULT_DAYS))
    } else {
        value.clone()
    };
    match &value {
        Value::Int(days) => days.as_i64().filter(|days| DAYS.contains(days)),
        _ => None,
    }
}

/// `_verdict(runtime)`.
fn verdict(runtime: &dyn Context) -> Value {
    match runtime.arming().verdict(MTOK) {
        Ok(Some(word)) => text(word),
        _ => Value::Null,
    }
}

/// The token rows of the last `days` days up to today: a day after it - the clock was set back since - is none of them.
fn token_days(runtime: &dyn Context, now: f64, days: i64) -> Result<Vec<Map>> {
    let clock = car_platform::localclock::Crt;
    let (first, today) = (first_day(&clock, now, days)?, first_day(&clock, now, 1)?);
    let rows = state(runtime, "token_days")?.token_days(&text(&first))?;
    Ok(up_to(rows, &today))
}

/// The rows of no later day than `today`.
pub fn up_to(mut rows: Vec<Map>, today: &str) -> Vec<Map> {
    let today = Str::from(today);
    rows.retain(|row| !matches!(row.get("day"), Some(Value::Str(day)) if *day > today));
    rows
}

/// `first_day(now, days)`: the first local day of the last `days` days up to `now`'s. Days of the calendar: one of 23 or
/// 25 hours, where the clocks change, is one day.
pub fn first_day(local: &dyn LocalClock, now: f64, days: i64) -> Result<String> {
    let tm = local
        .localtime(now)
        .map_err(|_| Error::python("OSError", "localtime"))?;
    let today = crate::pytime::days_from_civil(tm.year, tm.mon, tm.mday);
    Ok(crate::state::journal::utc_day(
        ((today - (days - 1)) * 86400) as f64,
    ))
}

/// `_Labels(homes)`: labels resolved at display time, never stored.
struct Labels {
    homes: Vec<String>,
    sources: Vec<(String, Option<car_codex::source::LocalSource>)>,
    seen: HashMap<String, Map>,
}

impl Labels {
    fn new(homes: &[String]) -> Labels {
        Labels {
            homes: homes.to_vec(),
            sources: Vec::new(),
            seen: HashMap::new(),
        }
    }

    /// The labels of `threads`, each home's database opened once for all of them.
    fn learn<'a>(&mut self, threads: impl Iterator<Item = &'a str>) {
        let mut left: BTreeSet<&str> = threads.collect();
        for home in self.homes.clone() {
            let Some(source) = self.source(&home) else {
                continue;
            };
            for (thread, mut seen) in source.identities(left.iter().copied()) {
                let named = ["name", "project", "cwd_basename"]
                    .iter()
                    .any(|name| seen.get(*name).is_some_and(pyval::truthy));
                if named {
                    seen.insert(Str::new("home"), text(&home));
                    left.remove(thread);
                    self.seen.insert(thread.to_owned(), seen);
                }
            }
        }
    }

    fn source(&mut self, home: &str) -> Option<&car_codex::source::LocalSource> {
        if !self.sources.iter().any(|(each, _)| each == home) {
            let made = car_codex::source::LocalSource::new(
                std::sync::Arc::new(car_codex::system::PolicyOs),
                home,
                None,
            )
            .ok();
            self.sources.push((home.to_owned(), made));
        }
        self.sources
            .iter()
            .find(|(each, _)| each == home)
            .and_then(|(_, source)| source.as_ref())
    }

    fn identity(&mut self, thread: &str) -> Map {
        if !self.seen.contains_key(thread) {
            self.learn(std::iter::once(thread));
        }
        let unnamed = || {
            blank(vec![
                ("name", Value::Null),
                ("project", Value::Null),
                ("cwd_basename", Value::Null),
            ])
        };
        let seen = self.seen.entry(thread.to_owned());
        seen.or_insert_with(unnamed).clone()
    }

    fn project(&mut self, thread: &str) -> Value {
        let seen = self.identity(thread);
        let project = seen.get("project").cloned().unwrap_or(Value::Null);
        if pyval::truthy(&project) {
            project
        } else {
            seen.get("cwd_basename").cloned().unwrap_or(Value::Null)
        }
    }
}

fn thread_text(value: &Value) -> String {
    match value {
        Value::Str(text) => text.as_str().unwrap_or_default().to_owned(),
        _ => String::new(),
    }
}

/// `_lifetime(...)`: (thread, project key, lifetime tokens) of each conversation that finished a turn in the last
/// `days` and is not one of `known`.
fn lifetime(
    homes: &[String],
    labels: &mut Labels,
    now: f64,
    days: i64,
    known: &[String],
) -> Vec<(String, Value, Value)> {
    let mut found = Vec::new();
    let mut seen: BTreeSet<String> = known.iter().cloned().collect();
    let since = (now - (days * 86400) as f64).trunc() as i64;
    for home in homes {
        let Some(source) = labels.source(home) else {
            continue;
        };
        let read = finished(codex_os().as_ref(), home, source, since).unwrap_or_default();
        for each in read {
            if seen.insert(each.thread.clone()) {
                let key = each.project.as_deref().map_or(Value::Null, text);
                found.push((each.thread, key, int(each.tokens)));
            }
        }
    }
    found
}

fn numbers() -> Vec<(&'static str, Value)> {
    NUMBERS.iter().map(|name| (*name, int(0))).collect()
}

fn add(a: &Value, b: &Value) -> Result<Value> {
    match super::kit::plus(a, b) {
        Value::Null => Err(Error::type_error("unsupported operand type(s) for +=")),
        sum => Ok(sum),
    }
}

fn number(map: &Map, name: &str) -> f64 {
    crate::state::freshness::number_of(map.get(name).unwrap_or(&Value::Null)).unwrap_or(0.0)
}

/// `(x or 0)` as a number.
fn or_zero(value: &Value) -> f64 {
    super::kit::or_zero(value).unwrap_or(0.0)
}

/// A project as the card shows it, while it is built.
struct Project {
    key: Value,
    fields: Map,
    conversations: Vec<(String, Map)>,
}

fn blank(pairs: Vec<(&str, Value)>) -> Map {
    object(pairs).into_object().unwrap_or_default()
}

fn project_of<'a>(projects: &'a mut Vec<Project>, key: &Value) -> &'a mut Project {
    let at = match projects
        .iter()
        .position(|project| pyval::eq(&project.key, key) && same_kind(&project.key, key))
    {
        Some(at) => at,
        None => {
            let mut pairs = vec![("key", key.clone()), ("label", Value::Null)];
            pairs.extend(numbers());
            pairs.push(("lifetime", Value::Null));
            projects.push(Project {
                key: key.clone(),
                fields: blank(pairs),
                conversations: Vec::new(),
            });
            projects.len() - 1
        }
    };
    &mut projects[at]
}

/// Dict keys: None and a text are never equal.
fn same_kind(a: &Value, b: &Value) -> bool {
    matches!(
        (a, b),
        (Value::Null, Value::Null) | (Value::Str(_), Value::Str(_))
    ) || !matches!(a, Value::Null | Value::Str(_))
}

fn conversation(thread: &Value, lifetime: Value) -> Map {
    let mut pairs = vec![("thread_id", thread.clone()), ("label", Value::Null)];
    pairs.extend(numbers());
    pairs.push(("lifetime", lifetime));
    blank(pairs)
}

/// `aggregate(runtime, days, now=)`: the card's numbers with the first `limit` projects, and the homes read. The sums and
/// `more` count them all.
pub fn aggregate(
    runtime: &dyn Context,
    days: i64,
    now: f64,
    limit: usize,
) -> Result<(Map, Vec<String>)> {
    let measured = verdict(runtime);
    // beta.2 (seat nt-c, Q-B): where this PC keeps local evidence, only a FAIL made on the Codex in force, or two passes
    // in a row whose counts did not hold up, show lifetime totals; every other world answers v0.6.26's route.
    // beta.6 (seat ntc): `route_by` "check" where those lifetime totals were decided by this PC's own check, for the
    // card's sentence (NARROW-TRY-DESIGN 2.6: "the narrower route, decided at runtime"); absent everywhere else.
    let (way, by_check) = match runtime.arming().local_standing(Measurement::Mtok) {
        Some(here) => {
            let record = here.record(rules::ROUTE);
            let readable = here.seen.is_some();
            (
                rules::route_here(here.standing, record, readable),
                rules::decided_by_check(here.standing, record, readable),
            )
        }
        None => (route(&measured), false),
    };
    let homes = rules::watched(runtime.paths());
    let mut labels = Labels::new(&homes);
    let rows = if way == "per_day" {
        token_days(runtime, now, days)?
    } else {
        Vec::new()
    };
    let mut projects: Vec<Project> = Vec::new();
    let mut known: Vec<String> = Vec::new();
    for row in &rows {
        let key = get(row, "project_digest");
        let thread = get(row, "thread_id");
        let project = project_of(&mut projects, &key);
        let at = match project
            .conversations
            .iter()
            .position(|(each, _)| *each == thread_text(&thread))
        {
            Some(at) => at,
            None => {
                project
                    .conversations
                    .push((thread_text(&thread), conversation(&thread, Value::Null)));
                project.conversations.len() - 1
            }
        };
        for name in NUMBERS {
            let value = get(row, name);
            let sum = add(project.fields.get(name).unwrap_or(&Value::Null), &value)?;
            project.fields.insert(Str::new(name), sum);
            let item = &mut project.conversations[at].1;
            let sum = add(item.get(name).unwrap_or(&Value::Null), &value)?;
            item.insert(Str::new(name), sum);
        }
        let id = thread_text(&thread);
        if !known.contains(&id) {
            known.push(id);
        }
    }
    for (thread, key, count) in lifetime(&homes, &mut labels, now, days, &known) {
        let project = project_of(&mut projects, &key);
        let had = project
            .fields
            .get("lifetime")
            .cloned()
            .unwrap_or(Value::Null);
        let base = if pyval::truthy(&had) { had } else { int(0) };
        let sum = add(&base, &count)?;
        project.fields.insert(Str::new("lifetime"), sum);
        let item = conversation(&text(&thread), count);
        match project
            .conversations
            .iter()
            .position(|(each, _)| *each == thread)
        {
            Some(at) => project.conversations[at].1 = item,
            None => project.conversations.push((thread, item)),
        }
    }
    labels.learn(
        projects
            .iter()
            .flat_map(|project| project.conversations.iter().map(|each| each.0.as_str())),
    );
    let mut shown: Vec<Map> = Vec::new();
    for project in projects {
        let mut items: Vec<Map> = project
            .conversations
            .into_iter()
            .map(|(_, item)| item)
            .collect();
        items.sort_by(|a, b| {
            let left = (
                -(number(a, "input") + number(a, "output")),
                -or_zero(a.get("lifetime").unwrap_or(&Value::Null)),
            );
            let right = (
                -(number(b, "input") + number(b, "output")),
                -or_zero(b.get("lifetime").unwrap_or(&Value::Null)),
            );
            left.partial_cmp(&right)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut fields = project.fields;
        for item in items.iter_mut().take(CONVERSATIONS_LIMIT) {
            let thread = thread_text(item.get("thread_id").unwrap_or(&Value::Null));
            let name = labels
                .identity(&thread)
                .get("name")
                .cloned()
                .unwrap_or(Value::Null);
            item.insert(Str::new("label"), name);
        }
        for item in &items {
            if matches!(fields.get("label"), None | Some(Value::Null)) {
                let thread = thread_text(item.get("thread_id").unwrap_or(&Value::Null));
                fields.insert(Str::new("label"), labels.project(&thread));
            }
        }
        let more = items.len().saturating_sub(CONVERSATIONS_LIMIT);
        items.truncate(CONVERSATIONS_LIMIT);
        fields.insert(
            Str::new("conversations"),
            Value::Array(items.into_iter().map(Value::Object).collect()),
        );
        fields.insert(Str::new("more"), int(more as i64));
        shown.push(fields);
    }
    let order_key = |item: &Map| match item.get("key") {
        Some(Value::Str(key)) if !key.is_empty() => key.clone(),
        _ => Str::new("~"),
    };
    shown.sort_by(|a, b| {
        let left = (
            -(number(a, "input") + number(a, "output")),
            -or_zero(a.get("lifetime").unwrap_or(&Value::Null)),
        );
        let right = (
            -(number(b, "input") + number(b, "output")),
            -or_zero(b.get("lifetime").unwrap_or(&Value::Null)),
        );
        left.partial_cmp(&right)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| order_key(a).cmp(&order_key(b)))
    });
    let mut total = blank(numbers());
    let mut lifetime_total = Value::Null;
    for project in &shown {
        for name in NUMBERS {
            let sum = add(
                total.get(name).unwrap_or(&Value::Null),
                project.get(name).unwrap_or(&Value::Null),
            )?;
            total.insert(Str::new(name), sum);
        }
        let own = project.get("lifetime").cloned().unwrap_or(Value::Null);
        if !matches!(own, Value::Null) {
            let base = if pyval::truthy(&lifetime_total) {
                lifetime_total
            } else {
                int(0)
            };
            lifetime_total = add(&base, &own)?;
        }
    }
    total.insert(Str::new("lifetime"), lifetime_total);
    let more = shown.len().saturating_sub(limit);
    shown.truncate(limit);
    let mut found = blank(vec![
        ("route", text(way)),
        ("measured", measured),
        (
            "projects",
            Value::Array(shown.into_iter().map(Value::Object).collect()),
        ),
        ("more", int(more as i64)),
        ("total", Value::Object(total)),
    ]);
    if by_check && way == "lifetime" {
        found.insert(Str::new("route_by"), text("check"));
    }
    Ok((found, homes))
}

/// `_paces(runtime, now)`: each five-hour and weekly window the meter last read, with its pace.
fn paces(runtime: &dyn Context, now: f64) -> Result<Vec<Value>> {
    let read = (|| -> Result<_> {
        let rows = state(runtime, "meter")?.meter()?;
        let samples =
            state(runtime, "usage_samples")?.usage_samples(&Value::Float(now - 3600.0))?;
        Ok((rows, samples))
    })();
    let Ok((rows, samples)) = read else {
        return Ok(Vec::new());
    };
    let samples: Vec<Value> = samples.into_iter().map(Value::Object).collect();
    let mut found = Vec::new();
    for (_, row) in rows {
        let minutes = get(&row, "minutes");
        if !WINDOWS
            .iter()
            .any(|window| pyval::eq(&minutes, &int(*window)))
        {
            continue;
        }
        found.push(
            pace(&samples, &Value::Object(row), now)
                .map_err(|class| Error::python(class, "pace"))?,
        );
    }
    found.sort_by(|a, b| {
        let minutes = |item: &Value| {
            crate::state::freshness::number_of(&field(item, "minutes")).unwrap_or(0.0)
        };
        let bucket = |item: &Value| {
            field(item, "bucket")
                .into_text()
                .unwrap_or_else(|_| Str::new(""))
        };
        minutes(a)
            .partial_cmp(&minutes(b))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| bucket(a).cmp(&bucket(b)))
    });
    Ok(found)
}

/// `_behind(runtime, homes, now)`: whether more is left to read than one pass reads.
fn behind(runtime: &dyn Context, homes: &[String], now: f64) -> bool {
    let read = || -> Option<bool> {
        let known = state(runtime, "token_files").ok()?.token_files().ok()?;
        let rollouts =
            tokens::rollouts(&car_codex::system::PolicyOs, homes, now, tokens::KEEP_DAYS).ok()?;
        let mut left: i64 = 0;
        for rollout in rollouts {
            let row = known
                .get(rollout.key.as_str())
                .cloned()
                .unwrap_or(Value::Null);
            let offset =
                if matches!(row, Value::Object(_)) && pyval::truthy(&field(&row, "thread_id")) {
                    match &field(&row, "offset") {
                        Value::Int(offset) => offset.as_i64()?,
                        _ => return None,
                    }
                } else {
                    0
                };
            left += rollout.size - offset;
            if left > tokens::PASS_BYTES {
                return Some(true);
            }
        }
        Some(false)
    };
    read().unwrap_or(false)
}

/// `view(runtime, days=None)`: advanced-analytics.
pub fn view(runtime: &dyn Context, days: &Value) -> Result<Value> {
    let Some(days) = days_of(runtime, days) else {
        return Ok(refusal(Refusal::InvalidRequest));
    };
    if !standing(runtime, CAPABILITY) {
        return Ok(refusal(Refusal::NotOn));
    }
    let now = runtime.now();
    let read = (|| -> Result<_> {
        let found = aggregate(runtime, days, now, PROJECTS_LIMIT)?;
        let last = state(runtime, "stamped")?
            .stamped(&text(CAPABILITY), &text(OptionKey::LastIngest.as_str()))?;
        Ok((found, last))
    })();
    let Ok(((mut found, homes), last)) = read else {
        return Ok(refusal(Refusal::StateUnavailable));
    };
    let per_day =
        matches!(found.get("route"), Some(Value::Str(way)) if way.as_str() == Some("per_day"));
    found.insert(Str::new("done"), Value::Bool(true));
    found.insert(Str::new("refusal"), Value::Null);
    found.insert(Str::new("days"), int(days));
    found.insert(
        Str::new("choices"),
        Value::Array(DAYS.iter().map(|days| int(*days)).collect()),
    );
    found.insert(Str::new("paces"), Value::Array(paces(runtime, now)?));
    found.insert(Str::new("last_ingest"), last);
    found.insert(
        Str::new("behind"),
        Value::Bool(per_day && behind(runtime, &homes, now)),
    );
    Ok(Value::Object(found))
}

mod csv;
pub use csv::save_csv;
