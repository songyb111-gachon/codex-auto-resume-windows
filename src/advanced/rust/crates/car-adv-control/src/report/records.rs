//! This PC's own records, read for a compatibility report (`report/records.py`) - and never written, migrated or
//! locked.
//!
//! The same files codex-compat-reporter 1.5.0 reads, read the same way, so that the two write the same report of the
//! same records (`src/advanced/tests/test_advanced_report_records.py` holds them to what 1.5.0 wrote, through the six
//! goldens): the state (`reading::state`), the spend ledger's `interruption_id` and `at`, its count, its oldest unit
//! and how many units SQLite ever gave it, the logs, the watcher's own report (a seam, [`WatcherView`]) and Codex's
//! history, for counts alone.
//!
//! Never through the Store: each database is opened `mode=ro`, with `query_only` on, `trusted_schema` off and a
//! three-second timeout, so nothing is written beside it and nothing is migrated. A link, a reparse point or a path out
//! of the home is refused. A schema newer than this reads is refused, not read as today's. A refusal is one closed code
//! ([`Refused`]) and nothing else: never an id, a path, a login or text.

use std::path::Path;
use std::sync::Arc;

use car_codex::LocalSource;
use car_codex::paths::{child, newest_generation, parent_of, safe_path};
use car_config::Paths;
use car_config::winpath;
use car_machine::domain::ids;
use car_machine::json::{Map, Str, Value};
use car_machine::localclock::LocalClock;
use car_policy::settings::os::Os;

use super::evidence::{self, Paid, ProgressCounts, Reach, ReportBody};
use super::reading::{
    self, LEDGER_NEWER, LEDGER_UNREADABLE, LOG_UNREADABLE, NO_ENGINE_VERSION, Refused, STATE_BUSY,
    TOO_MANY_RECORDS, VERSION_INVALID, WatcherView,
};
use crate::state::journal::{EVENT_LIMIT, EVENT_MAX_AGE};
use crate::state::schema::{FILE_NAME, SCHEMA_VERSION, readable_from};

/// `SPEND`: the spend ledger's columns read, and nothing else.
const SPEND: &[&str] = &["interruption_id", "at"];
/// The one question asked of Codex's history: how many items of each kind one turn made.
const PROGRESS_SQL: &str = "SELECT item_type, count(*) FROM thread_items WHERE thread_id=? AND turn_id=? GROUP BY item_type";

/// `HistoryRead`: what became of Codex's history, which only the progress counts need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryRead {
    Read,
    Absent,
    Unreadable,
}

impl HistoryRead {
    pub fn word(self) -> &'static str {
        match self {
            HistoryRead::Read => "read",
            HistoryRead::Absent => "absent",
            HistoryRead::Unreadable => "unreadable",
        }
    }
}

/// What a read asks of the machine it runs on, each replaceable: Windows' answers about paths (`os`), the local clock
/// the log's times are read back with, and the watcher's own report as a reader takes it (`watcher`, the reader).
pub struct World<'a> {
    pub os: Arc<dyn Os + Send + Sync>,
    pub clock: &'a dyn LocalClock,
    pub watcher: &'a dyn WatcherView,
}

/// `ledger(paths, now)`: (the ledger's schema or None, what was paid, the reach): `paid` is `{interruption id: the
/// claim times a feature paid a unit at}`, and the reach the earliest claim the ledger can still tell. None, {} and
/// "every claim" where there is no ledger - every installation nothing was ever armed on.
pub fn ledger(paths: &Paths, now: f64) -> Result<(Option<i64>, Paid, Reach), Refused> {
    ledger_within(paths, now, Bounds::LEDGER)
}

/// The spend ledger's own bounds (`state/journal.py` `EVENT_MAX_AGE`, `EVENT_LIMIT`), which the reach is read by.
/// TEST SEAM: the product reads [`Bounds::LEDGER`] only; the advanced proxy hands the values a test has
/// patched on the reference's `journal` (the reference reads them at each call).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub max_age: f64,
    pub limit: i64,
}

impl Bounds {
    pub const LEDGER: Bounds = Bounds {
        max_age: EVENT_MAX_AGE,
        limit: EVENT_LIMIT,
    };
}

/// `ledger(paths, now)` with the ledger's bounds handed in (test seam, [`Bounds`]).
pub fn ledger_within(
    paths: &Paths,
    now: f64,
    bounds: Bounds,
) -> Result<(Option<i64>, Paid, Reach), Refused> {
    let path = Path::new(&paths.advanced_dir).join(FILE_NAME);
    if !reading::present(paths, &path, LEDGER_UNREADABLE)? {
        return Ok((None, Paid::new(), Reach::All));
    }
    let failed = |error: &rusqlite::Error| {
        Refused::Code(if reading::busy(error) {
            STATE_BUSY
        } else {
            LEDGER_UNREADABLE
        })
    };
    let inside = || -> Result<Result<(i64, Paid, Reach), Refused>, rusqlite::Error> {
        let db = reading::readonly(&path)?;
        let found: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        // A newer ledger is read where it is marked readable from this version (v0.6.17): its spend columns are checked
        // below either way.
        if found > SCHEMA_VERSION {
            let readable = readable_from(&db, found).map_err(|error| match error {
                crate::state::Error::Sqlite(error) => error,
                _ => rusqlite::Error::InvalidQuery,
            })?;
            if readable > SCHEMA_VERSION {
                return Ok(Err(Refused::Code(LEDGER_NEWER)));
            }
        }
        if found < 1 {
            return Ok(Err(Refused::Code(LEDGER_UNREADABLE)));
        }
        let mut statement = db.prepare("PRAGMA table_info(spend)")?;
        let present: Vec<String> = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<_>>()?;
        drop(statement);
        if !SPEND
            .iter()
            .all(|name| present.iter().any(|each| each == name))
        {
            return Ok(Err(Refused::Code(LEDGER_UNREADABLE)));
        }
        let mut paid = Paid::new();
        let mut statement = db.prepare(&format!(
            "SELECT {} FROM spend WHERE interruption_id IS NOT NULL",
            SPEND.join(", ")
        ))?;
        let rows: Vec<(Value, Value)> = statement
            .query_map([], |row| {
                Ok((
                    reading::column(row.get_ref(0)?, "interruption_id")?,
                    reading::column(row.get_ref(1)?, "at")?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        drop(statement);
        for (key, at) in rows {
            if let Value::Str(key) = &key
                && let Some(key) = key.as_str()
                && let Some(when) = evidence::moment(&at)
            {
                paid.entry(key.to_owned()).or_default().push(when);
            }
        }
        let (units, oldest): (i64, Value) =
            db.query_row("SELECT count(*), min(at) FROM spend", [], |row| {
                Ok((row.get(0)?, reading::column(row.get_ref(1)?, "at")?))
            })?;
        let table = |name: &str| {
            db.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?")?
                .exists([name])
        };
        // How many units SQLite ever gave the table; null when it keeps no count.
        let given = if table("sqlite_sequence")? {
            let top: Option<i64> = db.query_row(
                "SELECT max(seq) FROM sqlite_sequence WHERE name = 'spend'",
                [],
                |row| row.get(0),
            )?;
            // A unit given back was never pruned: the ledger tells its claim as fully as before it was paid.
            let returned: i64 = if table("options")? {
                db.query_row(
                    "SELECT coalesce(sum(value), 0) FROM options WHERE capability = ?",
                    [crate::state::spend::RETURNED],
                    |row| row.get(0),
                )?
            } else {
                0
            };
            Value::from(top.unwrap_or(0) - returned)
        } else {
            Value::Null
        };
        let reach =
            evidence::ledger_reach(units, &oldest, &given, now, bounds.max_age, bounds.limit);
        Ok(Ok((found, paid, reach)))
    };
    match inside() {
        Ok(Ok((found, paid, reach))) => Ok((Some(found), paid, reach)),
        Ok(Err(refused)) => Err(refused),
        Err(error) => Err(failed(&error)),
    }
}

/// `_counts(db, row)`: how many items of each of the four kinds one record's recovered turn made, or None.
/// The turn is looked for under every id Codex kept the conversation's turns under, the newest first.
fn counts(source: &LocalSource, db: &rusqlite::Connection, row: &Map) -> Option<ProgressCounts> {
    let thread = row.get("thread_id")?;
    let turn = row.get("recovery_turn_id")?;
    if !ids::is_uuid(thread) || !ids::is_uuid(turn) {
        return None;
    }
    let (Value::Str(thread), Value::Str(turn)) = (thread, turn) else {
        return None;
    };
    let (thread, turn) = (thread.as_str()?, turn.as_str()?);
    let parts = match source.resolve("state") {
        Ok(_) => source.turn_places(thread).ok()?,
        Err(car_codex::Error::Source(_)) => vec![(thread.to_owned(), 0)],
        Err(_) => return None,
    };
    let mut statement = db.prepare(PROGRESS_SQL).ok()?;
    let mut counts = [0_i64; 4];
    for (part, _) in parts.iter().rev() {
        let mut found = statement.query([part.as_str(), turn]).ok()?;
        let mut here = false;
        while let Some(row) = found.next().ok()? {
            use rusqlite::types::ValueRef;
            here = true;
            if let ValueRef::Text(name) = row.get_ref(0).ok()? {
                let name = std::str::from_utf8(name).ok()?;
                if let Some(index) = evidence::PROGRESS.iter().position(|kind| *kind == name) {
                    counts[index] = row.get(1).ok()?;
                }
            }
        }
        if here {
            break;
        }
    }
    Some(ProgressCounts::new(counts))
}

/// `progress(codex_home, rows)`: (what became of the history, each row's counts or None): how many items of each of the
/// four kinds the row's recovered turn made, read through core's read-only opener, which reads the newest generation
/// only and refuses one whose schema moved. The one question that passes over a conversation: SQLite reads that turn's
/// rows to count them, and only the counts come back.
pub fn progress(
    os: &Arc<dyn Os + Send + Sync>,
    codex_home: &Path,
    rows: &[Map],
) -> (HistoryRead, Vec<Option<Map>>) {
    let (history, counts) = progress_counts(os, codex_home, rows);
    (
        history,
        counts
            .into_iter()
            .map(|count| count.map(ProgressCounts::into_fields))
            .collect(),
    )
}

fn progress_counts(
    os: &Arc<dyn Os + Send + Sync>,
    codex_home: &Path,
    rows: &[Map],
) -> (HistoryRead, Vec<Option<ProgressCounts>>) {
    let nothing = || vec![None; rows.len()];
    let source = match LocalSource::new(Arc::clone(os), &codex_home.to_string_lossy(), None) {
        Ok(source) => source,
        Err(_) => return (HistoryRead::Unreadable, nothing()),
    };
    match newest_generation(os.as_ref(), &source.home, "history") {
        Ok(None) => return (HistoryRead::Absent, nothing()),
        Ok(Some(_)) => {}
        Err(car_codex::Error::Os) => {
            // `FileNotFoundError` (the home is not there) is the one OSError that says the history is absent.
            return match std::fs::read_dir(&source.home) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    (HistoryRead::Absent, nothing())
                }
                _ => (HistoryRead::Unreadable, nothing()),
            };
        }
        Err(_) => return (HistoryRead::Unreadable, nothing()),
    }
    // `source._db("history")`: the newest generation, only if its schema is supported, opened read-only.
    let opened = (|| -> Result<rusqlite::Connection, ()> {
        let name = source.resolve("history").map_err(|_| ())?;
        let path = safe_path(os.as_ref(), &child(&source.home, &name)).map_err(|_| ())?;
        if !winpath::same_path(&parent_of(&path), &source.home) {
            return Err(());
        }
        car_codex::sql::connect(Path::new(&path)).map_err(|_| ())
    })();
    match opened {
        Ok(db) => (
            HistoryRead::Read,
            rows.iter().map(|row| counts(&source, &db, row)).collect(),
        ),
        Err(()) => (HistoryRead::Unreadable, nothing()),
    }
}

/// What `read` found.
pub struct Found<Body = Value> {
    pub state_schema: i64,
    pub ledger_schema: Option<i64>,
    pub history: HistoryRead,
    pub paused: Option<bool>,
    pub current: String,
    pub source: &'static str,
    pub hidden: i64,
    pub another_route: i64,
    pub beyond_reach: i64,
    pub elsewhere: i64,
    pub unplaced: Vec<(&'static str, i64)>,
    pub body: Body,
}

pub(super) struct VersionEvidence {
    pub(super) version: String,
    pub(super) report: ReportBody<'static>,
}

fn object<'a>(pairs: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(name, value)| (Str::from(name), value))
            .collect(),
    )
}

impl<Body> Found<Body> {
    pub(super) fn left_out(&self) -> Value {
        let codes = object(evidence::UNPLACED.iter().map(|&code| {
            let many = self
                .unplaced
                .iter()
                .find(|(name, _)| *name == code)
                .map_or(0, |entry| entry.1);
            (code, many.into())
        }));
        object([
            ("hidden", self.hidden.into()),
            ("another_route", self.another_route.into()),
            ("beyond_reach", self.beyond_reach.into()),
            ("elsewhere", self.elsewhere.into()),
            ("unplaced", codes),
        ])
    }
}

impl Found<VersionEvidence> {
    fn into_answer(self) -> Found {
        Found {
            state_schema: self.state_schema,
            ledger_schema: self.ledger_schema,
            history: self.history,
            paused: self.paused,
            current: self.current,
            source: self.source,
            hidden: self.hidden,
            another_route: self.another_route,
            beyond_reach: self.beyond_reach,
            elsewhere: self.elsewhere,
            unplaced: self.unplaced,
            body: self.body.report.to_value(&self.body.version),
        }
    }
}

impl Found {
    /// The complete read result in report order.
    pub fn value(&self) -> Value {
        object(vec![
            (
                "read",
                object(vec![
                    ("state_schema", Value::from(self.state_schema)),
                    (
                        "ledger_schema",
                        self.ledger_schema.map_or(Value::Null, Value::from),
                    ),
                    ("history", Value::from(self.history.word())),
                    ("paused", self.paused.map_or(Value::Null, Value::Bool)),
                ]),
            ),
            (
                "engine",
                object(vec![
                    ("current", Value::from(self.current.as_str())),
                    ("from", Value::from(self.source)),
                ]),
            ),
            ("left_out", self.left_out()),
            ("body", self.body.clone()),
        ])
    }
}

/// `read(paths, codex_home, codex_version=None, now=..., view=...)`: what this PC's own records show for one Codex
/// version - `codex_version`, or the one in use now - or the refusal. `now` is the clock the ledger's reach is read at;
/// `view`, where given, stands in for the watcher's report (a seam for the tests). The ledger is read only when there are
/// records for it to tell apart, as 1.5.0 reads it; `ledger_schema` is None where it was not read.
pub fn read(
    paths: &Paths,
    world: &World<'_>,
    codex_home: &Path,
    codex_version: Option<&Value>,
    now: f64,
    view: Option<&dyn WatcherView>,
) -> Result<Found, Refused> {
    read_within(
        paths,
        world,
        codex_home,
        codex_version,
        now,
        view,
        Bounds::LEDGER,
    )
}

/// `read` with the ledger's bounds handed in (test seam, [`Bounds`]).
pub fn read_within(
    paths: &Paths,
    world: &World<'_>,
    codex_home: &Path,
    codex_version: Option<&Value>,
    now: f64,
    view: Option<&dyn WatcherView>,
    bounds: Bounds,
) -> Result<Found, Refused> {
    collect(paths, world, codex_home, codex_version, now, view, bounds).map(Found::into_answer)
}

pub(super) fn collect(
    paths: &Paths,
    world: &World<'_>,
    codex_home: &Path,
    codex_version: Option<&Value>,
    now: f64,
    view: Option<&dyn WatcherView>,
    bounds: Bounds,
) -> Result<Found<VersionEvidence>, Refused> {
    let mut asked = None;
    if let Some(version) = codex_version {
        asked = evidence::canonical_version(version);
        if asked.is_none() {
            return Err(Refused::Code(VERSION_INVALID));
        }
    }
    let (state_schema, rows, hidden, paused) = reading::state(paths)?;
    // As 1.5.0's by_route: with no record to tell apart, the ledger is not read, nor refused.
    let (ledger_schema, paid, reach) = if rows.is_empty() {
        (None, Paid::new(), Reach::All)
    } else {
        ledger_within(paths, now, bounds)?
    };
    let (rows, routed, unknown) = evidence::by_route(rows, &paid, reach.bound());
    let lines = reading::whole_log(paths, world.clock, &|path| std::fs::read(path))
        .ok_or(Refused::Code(LOG_UNREADABLE))?;
    let seen = view.unwrap_or(world.watcher).view();
    let (current, source, capabilities) = reading::engine_evidence(seen.as_ref(), &lines)?;
    let version = match asked {
        Some(asked) => asked,
        None => evidence::canonical_version(&Value::from(current.as_str()))
            .ok_or(Refused::Code(VERSION_INVALID))?,
    };
    let timeline = evidence::engine_timeline(&lines);
    let (placed, elsewhere, unplaced) = evidence::place(&rows, &timeline, &current, &version);
    if placed.len() > evidence::MAX_RECORDS {
        return Err(Refused::Code(TOO_MANY_RECORDS));
    }
    let (history, counted) = progress_counts(&world.os, codex_home, &placed);
    let watcher = if version == current {
        capabilities
    } else {
        None
    };
    let report = evidence::report_body(&version, &placed, &lines, watcher, counted)
        .map_err(Refused::Raised)?;
    let _ = NO_ENGINE_VERSION;
    Ok(Found {
        state_schema,
        ledger_schema,
        history,
        paused,
        current,
        source,
        hidden,
        another_route: routed,
        beyond_reach: unknown,
        elsewhere,
        unplaced,
        body: VersionEvidence { version, report },
    })
}

#[cfg(test)]
mod tests;
