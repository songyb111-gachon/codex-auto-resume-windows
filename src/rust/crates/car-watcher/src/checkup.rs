//! `checkup.py`: the Diagnostics check (v0.6.16-beta.3) - why a failed turn is not taken up, answered by the
//! watcher's own rules.
//!
//! Here: every verdict and every word of it that does not read Codex - the usage reading (`_usage`), the summary
//! (`_summary`, its FIRST order), the times in words (`_ago`, `_within`), a reason's words (`_reason`) and the result
//! said line by line (`lines`), in every language the catalogs hold; and (S6.2b4) what reads Codex and the records -
//! `_conversations` (the failure scan's `passed_over`, the engine's `not_taken_up` and `detection_since`),
//! `_presence`, `_skip_lines`, `sources_for` and `run` gathering it, which car-control's `Host::checkup` answers
//! through [`crate::checkhost::WatcherHost`].

mod logs;
mod said;
pub use said::lines;

use car_machine::json::{Map, NULL, Value};
use car_machine::lax::{Decode, FaultKind, Number};
use car_machine::pyval;

/// How far back conversations are looked at, and how many at most.
pub const HOURS: i64 = 72;
pub const NEWEST: i64 = 200;
pub const SECONDS: f64 = 10.0;
pub const SKIP_LINES: usize = 20;
pub const FIVE_HOURS: i64 = 300;
pub const WEEK: i64 = 10_080;
/// The summary's reasons, most likely first.
pub const FIRST: &[&str] = &[
    "recovery_off",
    "watcher_stopped",
    "conversation_off",
    "category_off",
    "before_window",
    "other_kind",
    "continued_elsewhere",
    "unknown_conversation",
    "not_recovered",
    "newer_turn",
];

fn t(key: &str, locale: &str, fields: &[(&str, String)]) -> String {
    car_words::l10n::text(key, locale, fields).unwrap_or_else(|| key.to_owned())
}

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    match value {
        Value::Object(map) => map.get(key).unwrap_or(&NULL),
        _ => &NULL,
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::Str(found) => Some(crate::fail::lossy(found)),
        _ => None,
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(_) | Value::Float(_) => car_machine::pytext::to_float(value).ok(),
        _ => None,
    }
}

/// `_ago(seconds, locale)`.
pub fn ago(seconds: Option<f64>, locale: &str) -> String {
    let Some(seconds) = seconds else {
        return t("check.never", locale, &[]);
    };
    let seconds = (seconds.trunc() as i64).max(0);
    if seconds < 3600 {
        return t(
            "check.ago_minutes",
            locale,
            &[("n", (seconds / 60).to_string())],
        );
    }
    if seconds < 2 * 86_400 {
        return t(
            "check.ago_hours",
            locale,
            &[("n", (seconds / 3600).to_string())],
        );
    }
    t(
        "check.ago_days",
        locale,
        &[("n", (seconds / 86_400).to_string())],
    )
}

/// `_within(seconds, locale)`.
pub fn within(seconds: f64, locale: &str) -> String {
    let seconds = (seconds.trunc() as i64).max(0);
    if seconds < 3600 {
        return t(
            "check.in_minutes",
            locale,
            &[("n", (seconds / 60).to_string())],
        );
    }
    t(
        "check.in_hours",
        locale,
        &[("n", (seconds / 3600).to_string())],
    )
}

/// `_reason(code, kind, locale)`: a reason's words; its kind word, where it has one, after them.
pub fn reason(code: &str, kind: Option<&str>, locale: &str) -> String {
    let key = format!("check.reason.{code}");
    let Some(words) = car_words::l10n::text(&key, locale, &[]) else {
        return code.to_owned();
    };
    match kind.filter(|kind| !kind.is_empty()) {
        Some(kind) => format!("{words} ({kind})"),
        None => words,
    }
}

/// `_usage(status, now)`: the last usage reading the watcher's heartbeat kept.
pub fn usage(status: &Value, now: f64) -> Value {
    let reading = get(get(status, "watcher"), "usage");
    let Value::Array(windows) = get(reading, "windows") else {
        return Usage::default().to_value();
    };
    let mut found = Usage {
        read_at: Some(get(reading, "read_at").clone()),
        ..Default::default()
    };
    for window in windows {
        let minutes = number(get(window, "window_minutes"));
        let kept = if minutes == Some(FIVE_HOURS as f64) {
            Some(&mut found.five_hour)
        } else if minutes == Some(WEEK as f64) {
            Some(&mut found.weekly)
        } else {
            None
        };
        // The first window of a length that says a number.
        if let Some(kept) = kept
            && kept.is_none()
        {
            *kept = Number::decode(get(window, "used_percent"));
        }
        // Compared as they were written: a time can be past what a float tells apart.
        let reset = get(window, "reset_at");
        if Number::decode(reset).is_some()
            && pyval::greater(reset, &Value::Float(now)).unwrap_or(false)
            && found
                .reset_at
                .is_none_or(|least| pyval::less(reset, least).unwrap_or(false))
        {
            found.reset_at = Some(reset);
        }
    }
    found.to_value()
}

/// The kept reading: what each window used, and the next reset ahead.
#[derive(Default)]
struct Usage<'a> {
    /// When it was read, as the heartbeat holds it; absent where nothing was read.
    read_at: Option<Value>,
    five_hour: Option<Number>,
    weekly: Option<Number>,
    reset_at: Option<&'a Value>,
}

impl Usage<'_> {
    fn to_value(&self) -> Value {
        let used = |found: &Option<Number>| Value::from(found.as_ref().map(Number::encode));
        Value::Object(obj(vec![
            ("read", Value::Bool(self.read_at.is_some())),
            ("read_at", Value::from(self.read_at.clone())),
            ("five_hour", used(&self.five_hour)),
            ("weekly", used(&self.weekly)),
            ("reset_at", Value::from(self.reset_at.cloned())),
        ]))
    }
}

fn truthy(value: &Value) -> bool {
    pyval::truthy(value)
}

/// `_summary(rows, watcher_running, cloud)`: the most likely reason, as a code.
pub fn summary(rows: &[Value], watcher_running: bool, cloud: &Value) -> String {
    let latest = rows
        .iter()
        .rfind(|row| text(get(row, "status")).as_deref() == Some("failed"));
    let Some(latest) = latest else {
        return if truthy(cloud) { "cloud" } else { "nothing" }.to_owned();
    };
    if truthy(get(latest, "records")) {
        return "taken".to_owned();
    }
    let remaining = match get(latest, "remaining") {
        Value::Array(remaining) => remaining.as_slice(),
        _ => &[],
    };
    let stopped = truthy(get(latest, "brought")) && !watcher_running;
    let rank = |code: &String| {
        FIRST
            .iter()
            .position(|each| *each == code.as_str())
            .unwrap_or(FIRST.len())
    };
    // The first of the likeliest, as they are said.
    text(get(latest, "reason"))
        .filter(|code| !code.is_empty())
        .into_iter()
        .chain(remaining.iter().filter_map(text))
        .chain(stopped.then(|| "watcher_stopped".to_owned()))
        .min_by_key(rank)
        .unwrap_or_else(|| "ready".to_owned())
}

/// `"%g" % x`: six significant digits, trailing zeros dropped, an exponent below 1e-4 and from 1e6.
pub fn percent_g(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    let text = format!("{x:.5e}");
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    let (mantissa, exponent) = rest.split_once('e').unwrap_or((rest, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let point = exponent + 1;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if point <= -4 || point > 6 {
        let kept = digits.trim_end_matches('0');
        let kept = if kept.is_empty() { "0" } else { kept };
        out.push_str(&kept[..1]);
        if kept.len() > 1 {
            out.push('.');
            out.push_str(&kept[1..]);
        }
        let sign = if exponent < 0 { '-' } else { '+' };
        out.push_str(&format!("e{sign}{:02}", exponent.unsigned_abs()));
    } else {
        let mut fixed = String::new();
        if point <= 0 {
            fixed.push_str("0.");
            fixed.extend(std::iter::repeat_n('0', point.unsigned_abs() as usize));
            fixed.push_str(&digits);
        } else {
            let point = point as usize;
            fixed.push_str(&digits[..point]);
            fixed.push('.');
            fixed.push_str(&digits[point..]);
        }
        out.push_str(fixed.trim_end_matches('0').trim_end_matches('.'));
    }
    out
}

// ------------------------------------------------------------------------------------------- run (S6.2b4)

use std::collections::BTreeSet;
use std::rc::Rc;

use car_codex::source::LocalSource;
use car_control::Control;
use car_control::diagnostics::Redactor;
use car_control::error::Failure;
use car_control::host::Raised;

/// What `run` lets out, as the reference raises it: a ControlError whole, anything else by its class.
fn failure(failed: Failure) -> Raised {
    match failed {
        Failure::Control(refused) => Raised::control(&refused),
        Failure::Other(class) => Raised::new(&class, ""),
    }
}

fn store_failed(error: car_store::errors::Error) -> Raised {
    Raised::new(error.class(), error.message())
}

/// `except HistoryNotYet:` (v0.6.26 final): a fresh home whose history Codex has not made yet - read, and holding
/// nothing - is passed by, not unreadable. car-codex's `Error::is_history_not_yet()` (the final port's HistoryNotYet,
/// a SourceError that says so; joined by Integration 11).
pub fn history_not_yet(error: &car_codex::errors::Error) -> bool {
    error.is_history_not_yet()
}

/// `sources_for(control)`: (label, reader) for each Codex home the watcher knows - the default (label None) first,
/// then each one Settings add, by its number (2, 3, ...).
pub fn sources_for(control: &Control) -> Result<Vec<(Option<i64>, LocalSource)>, Raised> {
    let chains = control.paths.split_chains_file.clone();
    let host = &control.host;
    let mut found = vec![(
        None,
        crate::reading::source(host, &chains, &host.codex_home())?,
    )];
    let named = control
        .get_settings()
        .ok()
        .and_then(|values| values.get(car_policy::settings::homes::FIELD).cloned())
        .unwrap_or(Value::Null);
    if let Value::Array(entries) = &named {
        for (number, entry) in (2i64..).zip(entries) {
            if let Value::Object(entry) = entry
                && let Some(Value::Str(path)) = entry.get("path")
            {
                let path = crate::fail::lossy(path);
                // F19 (AUDIT-v0628): a named home whose reader cannot be made (a path Settings should have refused) is
                // left out, as Rescan leaves it out - v0.6.26 ended the whole check on it.
                if let Ok(source) = crate::reading::source(host, &chains, &path) {
                    found.push((Some(number), source));
                }
            }
        }
    }
    Ok(found)
}

/// `_presence()` over the probes' answers: how a notice reaches the person now - card or toast, Do not disturb,
/// this app's notifications, each None where Windows cannot say.
pub fn presence(found: &Map) -> Value {
    let card = car_surface::notice_presence::card_allowed(
        &car_surface::notice_presence::Answers::from_probes(found),
    );
    let probe = |name: &str| found.get(name).and_then(i64::decode);
    Value::Object(obj(vec![
        ("route", Value::from(if card { "card" } else { "toast" })),
        (
            "do_not_disturb",
            probe("notification_mode")
                .map(|mode| mode != car_surface::notice_presence::MODE_UNRESTRICTED)
                .into(),
        ),
        (
            "app_allowed",
            probe("app_notifications")
                .map(|allowed| allowed == car_surface::notice_presence::APP_ENABLED)
                .into(),
        ),
    ]))
}

/// This PC's `_presence()`: the probes read now under the product's AUMID.
pub fn system_presence() -> Result<Value, Raised> {
    match &crate::notices::presence().map_err(|_| Raised::new(FaultKind::Io.class(), ""))? {
        Value::Object(found) => Ok(presence(found)),
        _ => Err(Raised::new(FaultKind::WrongKind.class(), "")),
    }
}

fn obj(pairs: Vec<(&str, Value)>) -> Map {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(key.into(), value);
    }
    map
}

/// One Codex home as the check found it.
struct Home {
    /// The number of one that Settings add; the default has none.
    label: Option<i64>,
    state_written: Option<f64>,
    history_written: Option<f64>,
    current: bool,
    readable: bool,
    cloud_tasks: Option<i64>,
}

impl Home {
    fn to_value(&self) -> Value {
        Value::Object(obj(vec![
            ("home", self.label.into()),
            ("state_written", self.state_written.into()),
            ("history_written", self.history_written.into()),
            ("current", self.current.into()),
            ("readable", self.readable.into()),
            ("cloud_tasks", self.cloud_tasks.into()),
        ]))
    }
}

/// One conversation's latest turn. `cells` are the reader's own, said on as they came.
struct Turn {
    cells: Map,
    thread: String,
    home: Option<i64>,
    under: Option<String>,
    brought: bool,
    remaining: Vec<String>,
    taken: Vec<Value>,
}

impl Turn {
    /// A turn that never completed is the oldest.
    fn completed_at(&self) -> f64 {
        self.cells
            .get("completed_at")
            .and_then(number)
            .unwrap_or(0.0)
    }

    fn to_value(&self) -> Value {
        let cell = |name: &str| self.cells.get(name).cloned().into();
        let remaining = self.remaining.iter().map(|why| Value::from(why.as_str()));
        Value::Object(obj(vec![
            ("thread", self.thread.as_str().into()),
            ("home", self.home.into()),
            ("status", cell("status")),
            ("category", cell("category")),
            ("completed_at", cell("completed_at")),
            ("reason", cell("reason")),
            ("kind", cell("kind")),
            ("turns_under", self.under.as_deref().into()),
            ("brought", self.brought.into()),
            ("remaining", Value::Array(remaining.collect())),
            ("records", Value::Array(self.taken.clone())),
        ]))
    }
}

/// What `_conversations` hands back: the turns, the homes, and how many were left out and unchecked.
struct Read {
    turns: Vec<Turn>,
    homes: Vec<Home>,
    left: (i64, i64),
}

/// `_conversations(control, sources, engine_for, now, redact)`: each recent conversation's latest turn in every
/// home, and for one the failure scan brings, the engine's own remaining reasons and the records of that turn.
fn conversations(
    control: &Control,
    sources: &[(Option<i64>, LocalSource)],
    values: &Value,
    held: &car_policy::settings::managed::Managed,
    now: f64,
    redact: &Redactor,
) -> Result<Read, Raised> {
    let (mut found, mut homes, mut left) = (Vec::new(), Vec::new(), (0i64, 0i64));
    let deadline = car_codex::rollout::monotonic() + SECONDS;
    let store = Rc::new(control.open_current().map_err(failure)?);
    let facts = store.settings_facts().map_err(store_failed)?;
    let enabled = facts.enabled;
    let stored = facts.into_row(); // Engine::detection_since still takes the ordered store row.
    let records = store.all_records().map_err(store_failed)?;
    for (label, source) in sources {
        let written = source.written().ok();
        homes.push(Home {
            label: *label,
            state_written: written.as_ref().and_then(|at| at.state_written),
            history_written: written.as_ref().and_then(|at| at.history_written),
            current: false,
            readable: written.is_some(),
            cloud_tasks: written.and_then(|_| source.cloud_tasks()),
        });
        let at = homes.len() - 1;
        // `engine_for(store, source)`: the engine reads through a reader of its own over the same home.
        let reader = crate::reading::source(
            &control.host,
            &control.paths.split_chains_file,
            &source.home,
        )?;
        let mut engine =
            crate::reading::engine(&control.host, Some(Rc::clone(&store)), reader, now, "");
        engine.apply_policy(values, Some(held.clone()));
        let since = engine
            .detection_since(&stored)
            .map_err(|class| Raised::new(class, ""))?;
        let read = match source.passed_over(
            &Value::Float(since),
            &Value::Float(now - (HOURS * 3600) as f64),
            true,
            &BTreeSet::new(),
            Some(NEWEST as usize),
            Some(deadline),
        ) {
            Ok(read) => read,
            Err(error) if history_not_yet(&error) => continue,
            Err(_) => {
                homes[at].readable = false;
                continue;
            }
        };
        let count = |name: &str| read.get(name).and_then(i64::decode).unwrap_or(0);
        left.0 += count("more");
        left.1 += count("unchecked");
        let Some(Value::Array(passed)) = read.get("passed") else {
            continue;
        };
        for entry in passed {
            let Value::Object(fields) = entry else {
                continue;
            };
            let field = |name: &str| fields.get(name).unwrap_or(&NULL);
            let brought = text(field("status")).as_deref() == Some("failed")
                && matches!(field("reason"), Value::Null);
            let mut remaining = Vec::new();
            let mut taken = Vec::new();
            if brought {
                if !enabled || engine.managed.disable_auto_resume {
                    remaining.push(car_machine::vocab_gen::domain_skips::RECOVERY_OFF.to_owned());
                }
                if let Some((why, _)) = engine
                    .not_taken_up(fields)
                    .map_err(|class| Raised::new(class, ""))?
                {
                    remaining.push(why.as_str().to_owned());
                }
                for record in &records {
                    let of = |name: &str| record.get(name).unwrap_or(&NULL);
                    if of("thread_id") == field("thread_id") && of("turn_id") == field("turn_id") {
                        taken.push(of("state").clone());
                    }
                }
            }
            let turns = field("turns_id");
            found.push(Turn {
                thread: redact.alias(field("thread_id"), "thread"),
                home: *label,
                under: truthy(turns).then(|| redact.alias(turns, "thread")),
                brought,
                remaining,
                taken,
                cells: fields.clone(),
            });
        }
    }
    let newest = homes
        .iter()
        .filter_map(|home| home.history_written)
        .reduce(f64::max);
    for home in &mut homes {
        home.current = home.history_written.is_some() && home.history_written == newest;
    }
    pyval::sort_by(&mut found, &mut |a, b| {
        a.completed_at()
            .partial_cmp(&b.completed_at())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(Read {
        turns: found,
        homes,
        left,
    })
}

/// How `run` is asked: the clock, the aliases' key (a fresh one where None), the language (the Interface
/// language where None) and how a notice reaches the person now.
pub struct Asked<'a> {
    pub now: f64,
    pub key: Option<&'a [u8]>,
    pub locale: Option<&'a str>,
    pub presence: &'a dyn Fn() -> Result<Value, Raised>,
}

fn interface_locale(control: &Control) -> String {
    match control.get_settings() {
        Ok(values) => {
            let host = &control.host;
            let environ = |name: &str| host.environ(name);
            let windows = || host.windows_languages();
            let preference = car_policy::settings::keys::interface_language()
                .lookup(&values)
                .and_then(text);
            car_words::l10n::resolve(preference.as_deref(), &environ, &windows).to_owned()
        }
        Err(_) => car_words::l10n::DEFAULT.to_owned(),
    }
}

/// `run(control, sources=None, *, now=None, redact=None, locale=None, presence=None)`: the check, run now - the
/// structured result and `lines`, the summary first.
pub fn run(control: &Control, asked: &Asked<'_>) -> Result<Value, Raised> {
    let now = asked.now;
    let sources = sources_for(control)?;
    let redact = match asked.key {
        Some(key) => Redactor::with_key(control, key),
        None => Redactor::new(control),
    };
    let locale = match asked.locale {
        Some(locale) => locale.to_owned(),
        None => interface_locale(control),
    };
    let os = control.host.os();
    let path = control.settings_path();
    let settings_failed = |error: car_policy::settings::SettingsError| {
        Raised::new(error.class(), lossy_text(&error.message()))
    };
    // The display-only fallback and its warning must describe the same read.
    let (values, unread) = match car_policy::settings::read(&*os, &path) {
        Ok(values) => (values, None),
        Err(car_policy::settings::SettingsError::Unreadable { reason, .. }) => {
            (car_policy::settings::defaults(), Some(reason))
        }
        Err(error) => return Err(settings_failed(error)),
    };
    let held = control.managed();
    let read = conversations(
        control,
        &sources,
        &Value::Object(values),
        &held,
        now,
        &redact,
    )?;
    let status = control
        .get_status()
        .unwrap_or_else(|_| Value::Object(Map::new()));
    let running = truthy(get(&status, "watcher_running"));
    let notices = (asked.presence)().unwrap_or_else(|_| {
        Value::Object(obj(vec![
            ("route", Value::Null),
            ("do_not_disturb", Value::Null),
            ("app_allowed", Value::Null),
        ]))
    });
    let codex = codex_of(&control.bundle_compatibility());
    // No home that could say is not the same as none.
    let cloud = read
        .homes
        .iter()
        .filter_map(|home| home.cloud_tasks)
        .reduce(|sum, more| sum + more);
    let mut split: Vec<(&str, &str)> = read
        .turns
        .iter()
        .filter_map(|turn| Some((turn.thread.as_str(), turn.under.as_deref()?)))
        .collect();
    split.sort_unstable();
    split.dedup();
    let split = split
        .iter()
        .map(|(thread, other)| {
            Value::Object(obj(vec![
                ("thread", Value::from(*thread)),
                ("turns_under", Value::from(*other)),
            ]))
        })
        .collect();
    let rows: Vec<Value> = read.turns.iter().map(Turn::to_value).collect();
    let said = summary(&rows, running, &cloud.into());
    let mut result = obj(vec![
        ("summary", Value::from(said.as_str())),
        ("watcher_running", Value::Bool(running)),
        ("conversations", Value::Array(rows)),
        (
            "left_out",
            Value::Object(obj(vec![
                ("conversations", Value::from(read.left.0)),
                ("unchecked", Value::from(read.left.1)),
            ])),
        ),
        ("split", Value::Array(split)),
        (
            "homes",
            Value::Array(read.homes.iter().map(Home::to_value).collect()),
        ),
        ("cloud_tasks", cloud.into()),
        ("usage", usage(&status, now)),
        ("notices", notices),
        ("codex", codex),
        ("skips", Value::Array(logs::skip_lines(control, &redact))),
    ]);
    let mut words: Vec<Value> = lines(&Value::Object(result.clone()), now, &locale)
        .into_iter()
        .map(Value::from)
        .collect();
    if let Some(reason) = unread {
        // The verdicts above are on the defaults, which the watcher does not act on while the file cannot be read.
        let line = t("check.settings_unreadable", &locale, &[("reason", reason)]);
        words.insert(1.min(words.len()), Value::from(line));
    }
    result.insert("lines".into(), Value::Array(words));
    Ok(Value::Object(result))
}

/// `{"version", "tier", "engine_found"}` of the registry's view (`_compatibility(control)`); the defaults for a view
/// that is not a dict, or whose engine is neither a dict nor empty (the reference's `AttributeError`, caught).
fn codex_of(compat: &Value) -> Value {
    let said = |version: &Value, tier: &Value, found: bool| {
        Value::Object(obj(vec![
            ("version", version.clone()),
            ("tier", tier.clone()),
            ("engine_found", Value::Bool(found)),
        ]))
    };
    let engine = get(compat, "engine");
    if !matches!(compat, Value::Object(_)) || truthy(engine) && !matches!(engine, Value::Object(_))
    {
        return said(&NULL, &NULL, false);
    }
    said(
        get(engine, "version"),
        get(compat, "overall"),
        truthy(get(engine, "found")),
    )
}

fn lossy_text(text: &car_machine::json::Str) -> String {
    crate::fail::lossy(text)
}

/// `for_bundle(control)(redact)`: the check as the diagnostics bundle runs it - in English, under the bundle's key.
pub fn for_bundle(
    control: &Control,
    key: &[u8],
    now: f64,
    presence: &dyn Fn() -> Result<Value, Raised>,
) -> Result<Value, Raised> {
    run(
        control,
        &Asked {
            now,
            key: Some(key),
            locale: Some(car_words::l10n::DEFAULT),
            presence,
        },
    )
}

#[cfg(test)]
mod count_tests {
    #[test]
    fn one_conversation_in_each_checkup_count() {
        let result =
            car_machine::compat::loads(r#"{"left_out":{"conversations":1,"unchecked":1}}"#)
                .unwrap();
        let lines = super::lines(&result, 0., "en");
        assert!(
            lines
                .iter()
                .any(|line| line.contains("Older conversations not shown: 1 (only the newest"))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains("Conversations not checked in time: 1."))
        );
    }
}
