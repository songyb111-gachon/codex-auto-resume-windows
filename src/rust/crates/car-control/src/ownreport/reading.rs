//! `ownreport/reading.py`: this PC's own records, read for a compatibility report - never written, migrated or
//! locked. The state is opened read-only (no `-journal`, no folder), `query_only` on, `trusted_schema` off, with a
//! three-second busy timeout; a link, a reparse point or a path out of the home is refused. A refusal is one closed
//! code and nothing else.
//!
//! One port for both readers. The functions the other edition's in-app report
//! (which re-exports this module) imports take the home's `Paths` and what a `Control` would give -
//! the local clock, the watcher's report ([`WatcherView`], `compatio.reader_view`) and the reader of a file - as
//! arguments; [`read_all`] and [`watcher_view`] (the Dashboard's every-version report) take the `Control` and hand
//! them its Host's.

use std::path::{Path, PathBuf};
use std::time::Duration;

use car_config::Paths;
use car_machine::json::{Map, Str, Value};
use car_machine::localclock::LocalClock;
use car_machine::pyval;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use super::evidence::{self, ReportBody, Row, object};
use crate::layer::Control;

/// `STATE_SCHEMAS`: the state database's `user_version`s read: 3, 4 and 5.
pub const STATE_SCHEMAS: &[i64] = &[3, 4, 5];
/// `COLUMNS`: the columns read from the state, and nothing else.
pub const COLUMNS: &[&str] = &[
    "thread_id",
    "category",
    "state",
    "last_error",
    "detected_at",
    "resumed_at",
    "outcome_at",
    "submitted_at",
    "recovery_turn_id",
    "recovery_turn_status",
    "gate_eval",
    "reset_at",
    "limit_type",
    "history_hidden_at",
    "interruption_id",
    "recovery_client_id",
    "last_claim_at",
];
/// `TIMEOUT`: seconds a database may be busy before it is refused.
pub const TIMEOUT: u64 = 3;
/// `MAX_VERSIONS`: the most versions one report covers.
pub const MAX_VERSIONS: usize = 64;
/// `MAX_LOG_BYTES`.
pub const MAX_LOG_BYTES: u64 = 8 * 1024 * 1024;

/// `ReadRefusal`'s words.
pub const NO_STATE: &str = "no_state";
pub const STATE_NEWER: &str = "state_newer";
pub const STATE_OLDER: &str = "state_older";
pub const STATE_UNREADABLE: &str = "state_unreadable";
pub const STATE_BUSY: &str = "state_busy";
/// A log that is there and cannot be read may name another version around any of the records.
pub const LOG_UNREADABLE: &str = "log_unreadable";
pub const LEDGER_NEWER: &str = "ledger_newer";
pub const LEDGER_UNREADABLE: &str = "ledger_unreadable";
pub const NO_ENGINE_VERSION: &str = "no_engine_version";
pub const VERSION_INVALID: &str = "version_invalid";
pub const TOO_MANY_RECORDS: &str = "too_many_records";

/// Why no report could be read (`ReadRefused`), or the class of an exception the reader lets through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Code(&'static str),
    Raised(&'static str),
}

/// What the watcher's own report is, as a reader takes it (`compatio.reader_view`): car-codex's `compat/*` fills it.
/// `None`: the reader could not be had (`watcher_view`'s `except Exception`), which `current_engine` reads as no view.
pub trait WatcherView {
    fn view(&self) -> Option<Value>;
}

impl<F: Fn() -> Option<Value>> WatcherView for F {
    fn view(&self) -> Option<Value> {
        self()
    }
}

fn link(path: &Path) -> bool {
    car_config::paths::is_link(&path.to_string_lossy())
}

/// `_present(paths, path, unreadable)`: whether one of the home's databases is there - false when it is not, true for a
/// plain file inside the home; a link or a reparse point (the file's or its folder's) or a path out of the home is
/// refused with `unreadable`, never followed.
pub fn present(paths: &Paths, path: &Path, unreadable: &'static str) -> Result<bool, Refused> {
    let parent = path.parent().unwrap_or(Path::new(""));
    if link(path) || link(parent) {
        return Err(Refused::Code(unreadable));
    }
    if !path.exists() {
        return Ok(false);
    }
    if !path.is_file() || !paths.confined(&path.to_string_lossy()) {
        return Err(Refused::Code(unreadable));
    }
    Ok(true)
}

/// `readonly(path)`: a SQLite file opened so that nothing can be written to it.
pub fn readonly(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open_with_flags(
        car_machine::files::extended(path),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(Duration::from_secs(TIMEOUT))?;
    connection.execute_batch("PRAGMA query_only = ON")?;
    connection.execute_batch("PRAGMA trusted_schema = OFF")?;
    Ok(connection)
}

/// `_busy(error)`: SQLITE_BUSY or SQLITE_LOCKED, or "locked" in the message.
pub fn busy(error: &rusqlite::Error) -> bool {
    if let rusqlite::Error::SqliteFailure(failure, _) = error
        && matches!(failure.extended_code & 0xFF, 5 | 6)
    {
        return true;
    }
    error.to_string().contains("locked")
}

/// A column as Python's sqlite3 hands it: text that is not UTF-8 is an error (it cannot be decoded); a blob is
/// bytes, which no reader here takes as a word or a time - except `gate_eval`, which `json.loads` reads as UTF-8.
pub fn column(value: ValueRef<'_>, name: &str) -> rusqlite::Result<Value> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(number) => Value::Float(number),
        ValueRef::Text(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => Value::from(text),
            Err(_) => {
                return Err(rusqlite::Error::InvalidColumnType(
                    0,
                    name.to_owned(),
                    rusqlite::types::Type::Text,
                ));
            }
        },
        ValueRef::Blob(bytes) => match (name, std::str::from_utf8(bytes)) {
            ("gate_eval", Ok(text)) => Value::from(text),
            _ => Value::Array(
                bytes
                    .iter()
                    .map(|byte| Value::from(i64::from(*byte)))
                    .collect(),
            ),
        },
    })
}

/// `_paused(db)`: the switch off, or None when it cannot be read.
fn paused_in(db: &Connection) -> Option<bool> {
    let found: rusqlite::Result<Option<Value>> = db
        .query_row(
            "SELECT enabled FROM settings WHERE singleton = 1",
            [],
            |row| column(row.get_ref(0)?, "enabled"),
        )
        .map(Some)
        .or_else(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        });
    match &found {
        Ok(Some(Value::Int(int))) => match int.as_i64() {
            Some(0) => Some(true),
            Some(1) => Some(false),
            _ => None,
        },
        // `row[0] not in (0, 1)`: a float 0.0 or 1.0 equals them; the answer is `not row[0]`, a bool.
        Ok(Some(Value::Float(x))) => match *x {
            0.0 => Some(true),
            1.0 => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// What `state` reads: (schema, rows, hidden, paused).
pub type StateRead = (i64, Vec<Row>, i64, Option<bool>);

fn state_file(paths: &Paths) -> PathBuf {
    PathBuf::from(&paths.state_dir).join("state.sqlite")
}

/// `state(paths)`: (schema, rows, hidden, paused): the records not hidden with Clear history that have a time they
/// were found at, as maps of COLUMNS; how many are hidden; and whether recovery is paused.
pub fn state(paths: &Paths) -> Result<StateRead, Refused> {
    let path = state_file(paths);
    if !present(paths, &path, STATE_UNREADABLE)? {
        return Err(Refused::Code(NO_STATE));
    }
    let read = || -> Result<Result<StateRead, Refused>, rusqlite::Error> {
        let db = readonly(&path)?;
        let found: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if found > *STATE_SCHEMAS.iter().max().unwrap_or(&5) {
            return Ok(Err(Refused::Code(STATE_NEWER)));
        }
        if !STATE_SCHEMAS.contains(&found) {
            return Ok(Err(Refused::Code(STATE_OLDER)));
        }
        let mut statement = db.prepare("PRAGMA table_info(interruptions)")?;
        let present: Vec<String> = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<_>>()?;
        drop(statement);
        if !COLUMNS
            .iter()
            .all(|name| present.iter().any(|each| each == name))
        {
            return Ok(Err(Refused::Code(STATE_UNREADABLE)));
        }
        let sql = format!(
            "SELECT {} FROM interruptions WHERE history_hidden_at IS NULL",
            COLUMNS.join(", ")
        );
        let mut statement = db.prepare(&sql)?;
        let rows: Vec<Row> = statement
            .query_map([], |row| {
                let mut map = Map::new();
                for (index, name) in COLUMNS.iter().enumerate() {
                    map.insert(Str::from(*name), column(row.get_ref(index)?, name)?);
                }
                Ok(map)
            })?
            .collect::<rusqlite::Result<_>>()?;
        drop(statement);
        let hidden: i64 = db.query_row(
            "SELECT count(*) FROM interruptions WHERE history_hidden_at IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        let paused = paused_in(&db);
        Ok(Ok((found, rows, hidden, paused)))
    };
    match read() {
        Ok(Ok((found, rows, hidden, paused))) => Ok((
            found,
            rows.into_iter()
                .filter(|row| {
                    evidence::moment(row.get("detected_at").unwrap_or(&Value::Null)).is_some()
                })
                .collect(),
            hidden,
            paused,
        )),
        Ok(Err(refused)) => Err(refused),
        Err(error) => Err(Refused::Code(if busy(&error) {
            STATE_BUSY
        } else {
            STATE_UNREADABLE
        })),
    }
}

/// `paused(paths)`: whether recovery is paused now - the state's switch off - or None where that cannot be told: no
/// state, a link, a damaged file or a switch that is not 0 or 1. Read as the rest is, so nothing is written.
pub fn paused(paths: &Paths) -> Option<bool> {
    let path = state_file(paths);
    if !present(paths, &path, STATE_UNREADABLE).ok()? {
        return None;
    }
    paused_in(&readonly(&path).ok()?)
}

/// `log_names(paths)`: the log and its rotated copies (`logbook.BACKUP_COUNT`), oldest first.
pub fn log_names(paths: &Paths) -> Vec<String> {
    let name = Path::new(&paths.log_file)
        .file_name()
        .map(|each| each.to_string_lossy().into_owned())
        .unwrap_or_default();
    let backups = car_config::logbook::BACKUP_COUNT;
    let mut names: Vec<String> = (1..=backups)
        .rev()
        .map(|number| format!("{name}.{number}"))
        .collect();
    names.push(name);
    names
}

/// `log_lines(paths)`: (time, text) for every line of the logs, oldest first. A copy that is missing, a link, out of
/// the home, unreadable or far larger than the product writes is passed over. Each copy is read with `std::fs::read`
/// (the advanced reader's own); [`log_lines_with`] takes the reader (the Dashboard's report hands it its Host's).
pub fn log_lines(paths: &Paths, clock: &dyn LocalClock) -> Vec<(f64, String)> {
    log_lines_with(paths, clock, &|path| std::fs::read(path))
}

/// `log_lines(paths)` with `read` the reader of one log file.
pub fn log_lines_with(
    paths: &Paths,
    clock: &dyn LocalClock,
    read: &dyn Fn(&Path) -> std::io::Result<Vec<u8>>,
) -> Vec<(f64, String)> {
    let mut texts = Vec::new();
    for name in log_names(paths) {
        let path = PathBuf::from(&paths.logs_dir).join(&name);
        if link(&path)
            || !path.is_file()
            || !paths.confined(&path.to_string_lossy())
            || std::fs::metadata(&path).map_or(true, |info| info.len() > MAX_LOG_BYTES)
        {
            continue;
        }
        if let Ok(bytes) = read(&path) {
            texts.push(String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    evidence::log_lines(&texts, clock)
}

/// The log's lines, or None where a copy that is there cannot be read now.
pub fn whole_log(control: &Control, clock: &dyn LocalClock) -> Option<Vec<(f64, String)>> {
    let failed = std::cell::Cell::new(false);
    let lines = log_lines_with(&control.paths, clock, &|path| {
        let read = control.host.read_file(path);
        failed.set(failed.get() || read.is_err());
        read
    });
    (!failed.get()).then_some(lines)
}

/// `watcher_view(paths)`: the watcher's own report as every reader takes it, or None.
pub fn watcher_view(control: &Control) -> Option<Value> {
    let os = control.host.os();
    let loaded = car_policy::settings::load(&*os, &control.settings_path()).ok()?;
    Some(control.host.compat_view(&control.state_dir(), &loaded))
}

#[derive(Clone, Copy)]
enum Source {
    Watcher,
    Log,
}

impl Source {
    fn word(self) -> &'static str {
        match self {
            Self::Watcher => "watcher_report",
            Self::Log => "log",
        }
    }
}

pub(super) struct Engine {
    current: String,
    source: Source,
}

impl Engine {
    pub(super) fn value(&self) -> Value {
        object([
            ("current", self.current.as_str().into()),
            ("from", self.source.word().into()),
        ])
    }
}

fn read_engine<'a>(
    view: Option<&'a Value>,
    lines: &[(f64, String)],
) -> Result<(Engine, Option<&'a Value>), Refused> {
    if let Some(Value::Object(view)) = view
        && view
            .get("status")
            .is_some_and(|status| pyval::is(status, "ok"))
        && let Some(Value::Object(engine)) = view.get("engine")
        && let Some(version) = engine.get("version").and_then(pyval::text)
        && !car_machine::chars::strip(version).is_empty()
    {
        let current = evidence::full(version);
        if evidence::version_matches(&current) {
            let capabilities = view
                .get("capabilities")
                .filter(|value| matches!(value, Value::Object(_)));
            return Ok((
                Engine {
                    current,
                    source: Source::Watcher,
                },
                capabilities,
            ));
        }
    }
    let current = evidence::latest_engine(lines).ok_or(Refused::Code(NO_ENGINE_VERSION))?;
    Ok((
        Engine {
            current,
            source: Source::Log,
        },
        None,
    ))
}

/// The current version, its source, and the borrowed watcher evidence.
pub fn engine_evidence<'a>(
    view: Option<&'a Value>,
    lines: &[(f64, String)],
) -> Result<(String, &'static str, Option<&'a Value>), Refused> {
    let (engine, capabilities) = read_engine(view, lines)?;
    Ok((engine.current, engine.source.word(), capabilities))
}

/// Current engine and watcher evidence, using the last engine log line as fallback.
pub fn current_engine(
    view: Option<&Value>,
    lines: &[(f64, String)],
) -> Result<(String, &'static str, Option<Value>), Refused> {
    let (engine, capabilities) = read_engine(view, lines)?;
    let capabilities = match engine.source {
        Source::Watcher => Some(capabilities.cloned().unwrap_or_else(|| object([]))),
        Source::Log => None,
    };
    Ok((engine.current, engine.source.word(), capabilities))
}

pub(super) struct Exclusions {
    hidden: i64,
    routed: i64,
    unknown: i64,
    unplaced: Vec<(&'static str, i64)>,
}

impl Exclusions {
    pub(super) fn value(&self) -> Value {
        let codes = object(evidence::UNPLACED.iter().map(|&code| {
            let count = self
                .unplaced
                .iter()
                .find(|(name, _)| *name == code)
                .map_or(0, |entry| entry.1);
            (code, count.into())
        }));
        object([
            ("hidden", self.hidden.into()),
            ("another_route", self.routed.into()),
            ("beyond_reach", self.unknown.into()),
            ("unplaced", codes),
        ])
    }
}

pub(super) struct VersionEvidence {
    pub(super) version: String,
    pub(super) body: Option<ReportBody<'static>>,
}

pub(super) struct FoundReport {
    pub(super) engine: Engine,
    pub(super) excluded: Exclusions,
    pub(super) versions: Vec<VersionEvidence>,
}

/// A read-only collection of the evidence for each engine version.
pub(super) fn collect_report(
    control: &Control,
    view: Option<Option<Value>>,
) -> Result<FoundReport, Refused> {
    let (_schema, rows, hidden, _paused) = state(&control.paths)?;
    let reach = if control.paths.owned_advanced_files().is_empty() {
        None
    } else {
        Some(f64::INFINITY)
    };
    // The Dashboard's report reads no spend ledger: `by_route(rows, {}, reach)`.
    let (rows, routed, unknown) = evidence::by_route(rows, &evidence::Paid::new(), reach);
    let clock = control.host.local_clock();
    let lines = whole_log(control, &*clock).ok_or(Refused::Code(LOG_UNREADABLE))?;
    let view = match view {
        Some(given) => given,
        None => watcher_view(control),
    };
    let (engine, capabilities) = read_engine(view.as_ref(), &lines)?;
    let current = engine.current.as_str();
    let timeline = evidence::engine_timeline(&lines);
    let mut named: Vec<String> = Vec::new();
    let mut add = |found: Option<String>| {
        if let Some(found) = found
            && !named.contains(&found)
        {
            named.push(found);
        }
    };
    for (_, version) in &timeline {
        add(evidence::canonical_version(&Value::from(version.as_str())));
    }
    add(evidence::canonical_version(&Value::from(current)));
    named.sort_by_key(|version| std::cmp::Reverse(evidence::order(version)));
    named.truncate(MAX_VERSIONS);
    let mut found = Vec::new();
    let mut unplaced: Vec<(&'static str, i64)> = Vec::new();
    for version in named {
        let (placed, _elsewhere, missed) = evidence::place(&rows, &timeline, current, &version);
        unplaced = missed;
        let body = if placed.len() > evidence::MAX_RECORDS {
            None
        } else {
            let watcher = (version == current).then_some(capabilities).flatten();
            let body = evidence::report_body(
                &version,
                &placed,
                &lines,
                watcher,
                std::iter::repeat_n(None, placed.len()),
            )
            .map_err(Refused::Raised)?;
            Some(body)
        };
        found.push(VersionEvidence { version, body });
    }
    Ok(FoundReport {
        engine,
        excluded: Exclusions {
            hidden,
            routed,
            unknown,
            unplaced,
        },
        versions: found,
    })
}

/// The evidence before the Dashboard adds the report envelope.
pub fn read_all(control: &Control, view: Option<Option<Value>>) -> Result<Value, Refused> {
    let found = collect_report(control, view)?;
    let versions = found
        .versions
        .iter()
        .map(|entry| {
            let version = entry.version.as_str();
            let fields = match &entry.body {
                Some(body) => ("body", body.to_value(version)),
                None => ("refusal", TOO_MANY_RECORDS.into()),
            };
            object([("codex_version", version.into()), fields])
        })
        .collect();
    Ok(object([
        ("engine", found.engine.value()),
        ("left_out", found.excluded.value()),
        ("versions", Value::Array(versions)),
    ]))
}
