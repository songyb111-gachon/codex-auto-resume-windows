//! `codex/layout.py`: the Codex app's process layout, counted by role, and the watcher's look when it changes.
//!
//! `snapshot` counts one look's processes by role and names the catalogued shape it is; `Watch` says the layout in
//! the log when the engine's file or the app's package version changes and keeps it, with the last look that paired,
//! in `config/codex-layout.json`. It decides nothing: no send, no wait and no reason comes of it.

use std::sync::Arc;

use car_machine::compat::loads;
use car_machine::json::{Map, Options, Str, Value, to_string};
use car_machine::pyval;

use crate::errors::{Error, Result};
use crate::pairing;
use crate::refold::{self, points};
use crate::system::System;

pub const FORMAT: i64 = 1;
/// The process shapes this version is tested on, by (mains, engines under the main, engines under a helper).
pub const SHAPES: [((i64, i64, i64), &str); 6] = [
    ((1, 1, 0), "single_child"),
    ((1, 2, 0), "two_children"),
    ((1, 0, 1), "helper_parented"),
    ((1, 1, 1), "helper_parented"),
    ((1, 0, 0), "starting"),
    ((0, 0, 0), "closed"),
];
pub const STARTING_SECONDS: f64 = 600.0;
pub const LOOK_GAP_SECONDS: f64 = 300.0;
pub const TICKS_KEPT: usize = 8;
/// The most a kept layout file may hold.
pub const READ_MOST: usize = 16384;
fn shape_of(key: (i64, i64, i64)) -> Option<&'static str> {
    SHAPES
        .iter()
        .find(|(each, _)| *each == key)
        .map(|(_, name)| *name)
}

fn get<'a>(map: &'a Value, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    match map {
        Value::Object(map) => map.get(key).unwrap_or(&NULL),
        _ => &NULL,
    }
}

/// `_VERSION.search(path)`: `OpenAI\.Codex_([0-9][0-9.]{0,31})_`, any case, the digits with trailing dots dropped.
fn app_version(path: &str) -> Option<String> {
    let text = points(path);
    let digit = |c: u32| (0x30..=0x39).contains(&c);
    for start in 0..text.len() {
        let Some(at) = refold::literal(&text, start, "OpenAI.Codex_") else {
            continue;
        };
        if !text.get(at).is_some_and(|c| digit(*c)) {
            continue;
        }
        let run = text[at..]
            .iter()
            .take_while(|c| digit(**c) || **c == u32::from(b'.'))
            .count();
        if run > 32 || text.get(at + run) != Some(&u32::from(b'_')) {
            continue;
        }
        let found: String = text[at..at + run]
            .iter()
            .filter_map(|c| char::from_u32(*c))
            .collect();
        return Some(found.trim_end_matches('.').to_owned());
    }
    None
}

/// One look's processes counted by role, content-free.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub mains: i64,
    pub helpers: i64,
    /// The one main runs under another name than the package's.
    pub renamed_main: bool,
    pub app_version: Option<String>,
    pub engines_under_main: i64,
    pub engines_under_helper: i64,
    pub engines_elsewhere: i64,
    pub engine_in_package: bool,
    pub paired: bool,
    /// Whether the paired server holds the databases, where the look paired one.
    pub server_holds: Option<bool>,
    /// The catalogued shape it is.
    pub shape: Option<&'static str>,
    /// How many processes hold the databases, where they were counted.
    pub database_holders: Option<i64>,
}

impl Snapshot {
    /// Whether it is one of the shapes this version is tested on.
    pub fn catalogued(&self) -> bool {
        self.shape.is_some()
    }

    fn open(&self) -> bool {
        self.mains > 0 || self.helpers > 0
    }

    pub fn to_value(&self) -> Value {
        let mut found = Map::new();
        found.insert(Str::lit("mains"), Value::from(self.mains));
        found.insert(Str::lit("helpers"), Value::from(self.helpers));
        found.insert(Str::lit("renamed_main"), Value::Bool(self.renamed_main));
        found.insert(Str::lit("app_version"), text(self.app_version.as_deref()));
        found.insert(
            Str::lit("engines_under_main"),
            Value::from(self.engines_under_main),
        );
        found.insert(
            Str::lit("engines_under_helper"),
            Value::from(self.engines_under_helper),
        );
        found.insert(
            Str::lit("engines_elsewhere"),
            Value::from(self.engines_elsewhere),
        );
        found.insert(
            Str::lit("engine_in_package"),
            Value::Bool(self.engine_in_package),
        );
        found.insert(Str::lit("paired"), Value::Bool(self.paired));
        found.insert(Str::lit("server_holds"), flag(self.server_holds));
        found.insert(Str::lit("shape"), text(self.shape));
        if let Some(holders) = self.database_holders {
            found.insert(Str::lit("database_holders"), Value::from(holders));
        }
        Value::Object(found)
    }
}

fn text(found: Option<&str>) -> Value {
    found.map_or(Value::Null, Value::from)
}

fn flag(found: Option<bool>) -> Value {
    found.map_or(Value::Null, Value::Bool)
}

/// `snapshot(rows, codex_exe, seen)`: one look's processes counted by role. A row that cannot be told ends the count
/// where it stands, and what was counted by then is the answer.
pub fn snapshot(
    system: &dyn System,
    rows: Option<&[Value]>,
    codex_exe: Option<&str>,
    seen: Option<&Map>,
) -> Snapshot {
    let holds = seen.and_then(|seen| seen.get("server_holds"));
    let mut found = Snapshot {
        paired: holds.is_some(),
        server_holds: match holds {
            Some(Value::Bool(holds)) => Some(*holds),
            _ => None,
        },
        database_holders: match seen.and_then(|seen| seen.get("database_holders")) {
            Some(Value::Int(holders)) => holders.as_i64(),
            _ => None,
        },
        ..Snapshot::default()
    };
    let _ = count_rows(system, rows.unwrap_or(&[]), codex_exe, &mut found);
    found.shape = shape_of((
        found.mains.min(2),
        found.engines_under_main,
        found.engines_under_helper,
    ));
    found
}

fn count_rows(
    system: &dyn System,
    rows: &[Value],
    codex_exe: Option<&str>,
    found: &mut Snapshot,
) -> Result<()> {
    let rows: Vec<Value> = rows
        .iter()
        .filter(|row| matches!(row, Value::Object(_)))
        .cloned()
        .collect();
    let listed = pairing::app_mains(system, &rows)?;
    found.mains = listed.len() as i64;
    let main = (listed.len() == 1).then(|| listed[0]);
    let mut helpers = 0;
    for row in &rows {
        if !pairing::app_process(system, row) || listed.iter().any(|each| std::ptr::eq(*each, row))
        {
            continue;
        }
        let path = pyval::text(get(row, "path")).unwrap_or_default();
        let place = main.is_some_and(|app| get(app, "path") == get(row, "path"))
            || pairing::main_place(system, path);
        let under = match main {
            Some(main) if !place => {
                pairing::under_app(system, &rows, row, pyval_index(main, "pid")?)?
            }
            _ => false,
        };
        helpers += i64::from(place || under);
    }
    found.helpers = helpers;
    if let Some(main) = main {
        let path = match pyval_index(main, "path")? {
            Value::Str(text) => text.as_str().unwrap_or_default(),
            _ => return Err(Error::Python("TypeError")),
        };
        found.renamed_main = !pairing::package_app(system, path);
        found.app_version = app_version(path);
    }
    for row in &rows {
        if !pairing::engine_row(system, row) {
            continue;
        }
        let pid = match main {
            Some(main) => Some(pyval_index(main, "pid")?),
            None => None,
        };
        let under = match pid {
            Some(pid) => pairing::under_app(system, &rows, row, pid)?,
            None => false,
        };
        if !under {
            found.engines_elsewhere += 1;
        } else if pid.is_some_and(|pid| pyval::eq(get(row, "parent"), pid)) {
            found.engines_under_main += 1;
        } else {
            found.engines_under_helper += 1;
        }
    }
    found.engine_in_package = codex_exe.is_some_and(|exe| pairing::package_file(system, exe));
    Ok(())
}

fn pyval_index<'a>(row: &'a Value, key: &str) -> Result<&'a Value> {
    match row {
        Value::Object(map) => map.get(key).ok_or(Error::Python("KeyError")),
        _ => Err(Error::Python("TypeError")),
    }
}

/// A bounded version, optionally prefixed as the engine reports it.
pub fn version_label(label: &str) -> bool {
    if !(1..=64).contains(&label.len()) {
        return false;
    }
    let label = label.strip_prefix("codex-cli ").unwrap_or(label);
    let (numbers, suffix) = label
        .split_once(['-', '+'])
        .map_or((label, None), |(n, s)| (n, Some(s)));
    numbers
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        && suffix.is_none_or(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
        })
}

/// The version a value names, else none.
pub fn word(value: &Value) -> Option<String> {
    pyval::text(value)
        .filter(|label| version_label(label))
        .map(str::to_owned)
}

#[test]
fn the_layout_keeps_versions_without_other_text() {
    for text in ["codex-cli 0.177.0-alpha.3", "26.1122", "0.6.29-beta.4"] {
        assert_eq!(word(&Value::from(text)).as_deref(), Some(text));
    }
    for text in [
        "codex-cli 1.0\nuntrusted",
        "not a version",
        "codex-cli 1.0 private",
        "26.11/x",
    ] {
        assert_eq!(word(&Value::from(text)), None);
    }
}

/// A look's counts and flags as they are kept. One that the file does not say is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLayout {
    counts: [i64; 5],
    database_holders: Option<i64>,
    flags: [Option<bool>; 3],
    app_version: Option<String>,
    shape: Option<&'static str>,
}

const COUNTS: [&str; 5] = [
    "mains",
    "helpers",
    "engines_under_main",
    "engines_under_helper",
    "engines_elsewhere",
];
const FLAGS: [&str; 3] = ["renamed_main", "engine_in_package", "paired"];

impl KeptLayout {
    /// Everything of a look but whether its server holds the databases, which is that moment's alone.
    fn of(found: &Snapshot) -> KeptLayout {
        KeptLayout {
            counts: [
                found.mains,
                found.helpers,
                found.engines_under_main,
                found.engines_under_helper,
                found.engines_elsewhere,
            ],
            database_holders: found.database_holders,
            flags: [
                Some(found.renamed_main),
                Some(found.engine_in_package),
                Some(found.paired),
            ],
            app_version: found.app_version.clone(),
            shape: found.shape,
        }
    }

    /// What the file says of one: a count that is none is zero, any other field that is none stays none.
    fn read(value: &Value) -> KeptLayout {
        let bounded = |name: &str| match get(value, name) {
            Value::Int(count) => count
                .as_i64()
                .filter(|count| (0..1_000_000).contains(count))
                .unwrap_or(0),
            _ => 0,
        };
        KeptLayout {
            counts: COUNTS.map(bounded),
            database_holders: matches!(get(value, "database_holders"), Value::Int(_))
                .then(|| bounded("database_holders")),
            flags: FLAGS.map(|name| flag_of(get(value, name))),
            app_version: word(get(value, "app_version")),
            shape: SHAPES
                .iter()
                .find(|(_, name)| pyval::is(get(value, "shape"), name))
                .map(|(_, name)| *name),
        }
    }

    fn to_value(&self) -> Value {
        let mut kept = Map::new();
        for (name, count) in COUNTS.into_iter().zip(self.counts) {
            kept.insert(Str::lit(name), Value::from(count));
        }
        if let Some(holders) = self.database_holders {
            kept.insert(Str::lit("database_holders"), Value::from(holders));
        }
        for (name, held) in FLAGS.into_iter().zip(self.flags) {
            kept.insert(Str::lit(name), flag(held));
        }
        kept.insert(Str::lit("app_version"), text(self.app_version.as_deref()));
        kept.insert(Str::lit("shape"), text(self.shape));
        Value::Object(kept)
    }
}

fn flag_of(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(on) => Some(*on),
        _ => None,
    }
}

/// The last look that paired.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Good {
    pub code_version: Option<String>,
    pub engine_version: Option<String>,
    pub app_version: Option<String>,
    pub layout: KeptLayout,
}

impl Good {
    fn put(&self, out: &mut Map) {
        out.insert(Str::lit("code_version"), text(self.code_version.as_deref()));
        out.insert(
            Str::lit("engine_version"),
            text(self.engine_version.as_deref()),
        );
        out.insert(Str::lit("app_version"), text(self.app_version.as_deref()));
        out.insert(Str::lit("layout"), self.layout.to_value());
    }

    fn read(value: &Value) -> Good {
        Good {
            code_version: word(get(value, "code_version")),
            engine_version: word(get(value, "engine_version")),
            app_version: word(get(value, "app_version")),
            layout: KeptLayout::read(get(value, "layout")),
        }
    }
}

/// What the watcher keeps of the layout between two runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The last look, with the versions it was made by and of.
    pub last: Good,
    pub catalogued: Option<bool>,
    pub last_good: Option<Good>,
    pub updated_from: Option<String>,
    pub unpaired_after_update: Option<bool>,
}

impl Kept {
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert(Str::lit("format"), Value::from(FORMAT));
        self.last.put(&mut out);
        out.insert(Str::lit("catalogued"), flag(self.catalogued));
        let good = self.last_good.as_ref().map_or(Value::Null, |good| {
            let mut out = Map::new();
            good.put(&mut out);
            Value::Object(out)
        });
        out.insert(Str::lit("last_good"), good);
        out.insert(Str::lit("updated_from"), text(self.updated_from.as_deref()));
        out.insert(
            Str::lit("unpaired_after_update"),
            flag(self.unpaired_after_update),
        );
        Value::Object(out)
    }
}

/// `read(path)`: what the watcher last kept of the layout, or None.
pub fn read(path: &str) -> Option<Value> {
    read_typed(path).map(|kept| kept.to_value())
}

pub fn read_typed(path: &str) -> Option<Kept> {
    use std::io::Read;
    let mut data = Vec::new();
    car_machine::pyfile::open(path)
        .ok()?
        .take(READ_MOST as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() > READ_MOST {
        return None;
    }
    let found = loads(std::str::from_utf8(&data).ok()?).ok()?;
    if !matches!(get(&found, "format"), Value::Int(n) if n.as_i64() == Some(FORMAT)) {
        return None;
    }
    let last_good = get(&found, "last_good");
    Some(Kept {
        last: Good::read(&found),
        catalogued: flag_of(get(&found, "catalogued")),
        last_good: matches!(last_good, Value::Object(_)).then(|| Good::read(last_good)),
        updated_from: word(get(&found, "updated_from")),
        unpaired_after_update: flag_of(get(&found, "unpaired_after_update")),
    })
}

/// `_write(path, value)`: the file beside a temporary one of this process, replaced whole; a failure is not raised.
fn write(path: &str, value: &Value, pid: u32) {
    let target = std::path::Path::new(path);
    let _ = (|| -> Option<()> {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).ok()?;
        }
        let stem = target.file_stem()?.to_string_lossy().into_owned();
        let temporary = target.with_file_name(format!("{stem}.{pid}.tmp"));
        let text = to_string(value, &Options::new().sort_keys(true)).ok()?;
        car_machine::pyfile::write(&temporary, text.as_bytes()).ok()?;
        car_platform::files::replace(&temporary, target).ok()
    })();
}

/// The watcher's look at the layout.
pub struct Watch {
    path: String,
    code_version: Option<String>,
    log: Box<dyn FnMut(&str) + Send>,
    clock: Box<dyn FnMut() -> f64 + Send>,
    pid: u32,
    starting_since: Option<f64>,
    untested: Option<bool>,
    found: Option<Arc<Snapshot>>,
    found_at: Option<f64>,
    called: Option<f64>,
    ticks: Vec<f64>,
    kept: Option<Kept>,
    key: Option<(Value, Option<String>)>,
    pub updated_from: Option<String>,
}

impl Watch {
    pub fn new(
        path: &str,
        code_version: &Value,
        log: Box<dyn FnMut(&str) + Send>,
        clock: Box<dyn FnMut() -> f64 + Send>,
        pid: u32,
    ) -> Watch {
        let code_version = word(code_version);
        let kept = read_typed(path);
        let previous = kept
            .as_ref()
            .and_then(|kept| kept.last.code_version.clone());
        let updated_from = if previous.is_some() && previous != code_version {
            previous
        } else {
            kept.as_ref().and_then(|kept| kept.updated_from.clone())
        };
        Watch {
            path: path.to_owned(),
            code_version,
            log,
            clock,
            pid,
            starting_since: None,
            untested: None,
            found: None,
            found_at: None,
            called: None,
            ticks: Vec::new(),
            kept,
            key: None,
            updated_from,
        }
    }

    /// `look(found, stamp=, engine_version=)`: take one look's snapshot; what is kept now, or None.
    pub fn look(
        &mut self,
        found: Option<&Arc<Snapshot>>,
        stamp: &Value,
        engine_version: &Value,
    ) -> Option<Kept> {
        let found = found?;
        let app_open = found.open();
        let now = (self.clock)();
        let fresh = !self
            .found
            .as_ref()
            .is_some_and(|each| Arc::ptr_eq(each, found));
        let allowed = if self.ticks.is_empty() {
            2.0 * STARTING_SECONDS
        } else {
            LOOK_GAP_SECONDS.max(3.0 * self.ticks.iter().cloned().fold(f64::MIN, f64::max))
        };
        let run_on = fresh
            && self
                .found_at
                .is_some_and(|at| (0.0..=allowed).contains(&(now - at)));
        if let Some(called) = self.called {
            self.ticks.push((now - called).max(0.0));
            let extra = self.ticks.len().saturating_sub(TICKS_KEPT);
            self.ticks.drain(..extra);
        }
        self.called = Some(now);
        if fresh {
            self.found = Some(Arc::clone(found));
            self.found_at = Some(now);
        }
        let at = self.found_at.unwrap_or(now);
        if found.shape == Some("starting") {
            if self.starting_since.is_none_or(|since| at < since) || (fresh && !run_on) {
                self.starting_since = Some(at);
            }
        } else {
            self.starting_since = None;
        }
        let tested = found.catalogued()
            && !self
                .starting_since
                .is_some_and(|since| at - since >= STARTING_SECONDS);
        let untested = app_open && !tested;
        let key = (stamp.clone(), found.app_version.clone());
        let changed = !self
            .key
            .as_ref()
            .is_some_and(|(a, b)| pyval::eq(a, &key.0) && *b == key.1);
        let said = self.untested;
        self.untested = Some(untested);
        if changed {
            self.key = Some(key);
            (self.log)(&format!(
                "Codex layout: {} main, {} helper, engines {} under the main, {} under a helper, {} elsewhere{}; {}",
                found.mains,
                found.helpers,
                found.engines_under_main,
                found.engines_under_helper,
                found.engines_elsewhere,
                found
                    .database_holders
                    .map_or(String::new(), |n| format!(", {n} holding databases")),
                if found.paired { "paired" } else { "not paired" }
            ));
        }
        if untested && (changed || said == Some(false)) {
            let named = found
                .app_version
                .as_deref()
                .filter(|version| !version.is_empty())
                .unwrap_or("(version unknown)");
            (self.log)(&format!(
                "Codex {named} runs in a layout this version has not been tested on"
            ));
        }
        let last = Good {
            code_version: self.code_version.clone(),
            engine_version: word(engine_version),
            app_version: found.app_version.clone(),
            layout: KeptLayout::of(found),
        };
        let last_good = if found.paired {
            self.updated_from = None;
            Some(last.clone())
        } else {
            self.kept.as_ref().and_then(|kept| kept.last_good.clone())
        };
        let mut unpaired = false;
        if let Some(from) = &self.updated_from
            && app_open
            && last_good.is_some()
        {
            unpaired = true;
            if self
                .kept
                .as_ref()
                .and_then(|kept| kept.unpaired_after_update)
                != Some(true)
            {
                (self.log)(&format!(
                    "the first looks since this product was updated from {from} pair no Codex server, where that version paired one"
                ));
            }
        }
        let kept = Kept {
            last,
            catalogued: Some(tested),
            last_good,
            updated_from: self.updated_from.clone(),
            unpaired_after_update: Some(unpaired),
        };
        if self.kept.as_ref() != Some(&kept) {
            write(&self.path, &kept.to_value(), self.pid);
            self.kept = Some(kept.clone());
        }
        Some(kept)
    }
}

/// The `refold` points of a text (for the harness).
pub fn text_points(text: &str) -> Vec<u32> {
    points(text)
}
