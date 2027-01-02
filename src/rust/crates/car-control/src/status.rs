//! Whether the watcher runs, what its heartbeat says, whether it starts at sign-in, which edition is installed, and
//! the status every surface opens with. Starting and stopping the watcher are not here: they start a process or signal
//! one, which a quiet command never does.

use std::path::PathBuf;

use car_machine::json::{Map, Str, Value};
use car_machine::lax::Lax;
use car_machine::pyval;

use car_machine::vocab_gen::domain_vocabulary::WatcherEnd;
use car_policy::plug::{Answer, Surface, SurfaceFacts, edition};
use car_policy::settings::{homes, managed, poweraction, selfcheck};
use car_store::Store;
use car_store::value::number;

mod observed;
pub use observed::{Observed, WatcherSeen};

use crate::error::Res;
use crate::layer::{Control, State, unread};
use crate::look::{self, Look, StateFacts};

/// A heartbeat older than this, from a watcher that holds the mutex, is not ticking.
pub const TICK_STALE_SECONDS: f64 = 180.0;
/// Two readings of when Windows started that differ by no more than this are one start.
pub const BOOT_SLACK_SECONDS: f64 = 300.0;

/// One heartbeat as this process has seen it, in seconds of the clock that never goes back.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Beat {
    at: f64,
    /// When it was first seen, or None where it already lay ahead of the clock then: its age is not known.
    since: Option<f64>,
    /// When it was last looked at.
    looked: f64,
}

impl Beat {
    /// The heartbeat `at`, looked at `now` and `elapsed`, after `before`.
    fn look(before: Option<Beat>, at: f64, now: f64, elapsed: f64) -> Beat {
        let since = match before {
            Some(before) if before.at == at => before.since,
            // It moved since a look that was not long ago, so the watcher ticked, whatever the PC's clock says.
            Some(before) if elapsed - before.looked < TICK_STALE_SECONDS => Some(elapsed),
            _ => (at - now < TICK_STALE_SECONDS).then_some(elapsed),
        };
        Beat {
            at,
            since,
            looked: elapsed,
        }
    }

    /// Young enough by the PC's clock and by the one that never goes back.
    fn ticking(self, now: f64) -> bool {
        now - self.at < TICK_STALE_SECONDS
            && self
                .since
                .is_some_and(|since| self.looked - since < TICK_STALE_SECONDS)
    }
}

/// How a watcher that is not running ended, and the heartbeat's cell that says when.
struct Ended {
    how: WatcherEnd,
    at: Value,
}

/// A mark this version does not know, or cannot tie to this start of Windows, says nothing of an end.
fn ended(status: &Map, sign_in: Option<&str>, booted_at: Option<f64>) -> Option<Ended> {
    let text = |name: &str| match status.get(name) {
        Some(Value::Str(text)) => text.as_str(),
        _ => None,
    };
    let at = |name: &str| status.get(name).cloned().unwrap_or(Value::Null);
    match WatcherEnd::parse(text("end_mark")?)? {
        how @ (WatcherEnd::Clean | WatcherEnd::MemoryGuard) => Some(Ended {
            how,
            at: at("ended_at"),
        }),
        // Its last words were that it runs. In the same sign-in and the same start of Windows it broke off.
        WatcherEnd::Running => {
            let Some(Value::Float(then)) = status.get("booted_at") else {
                return None;
            };
            let same = text("sign_in") == Some(sign_in?)
                && (then - booted_at?).abs() <= BOOT_SLACK_SECONDS;
            same.then(|| Ended {
                how: WatcherEnd::Unexpected,
                at: at("last_tick_at"),
            })
        }
        WatcherEnd::Unexpected => None,
    }
}

/// How a watcher that is not running ended, and when: both null where nothing says so.
pub fn how_it_ended(
    status: Option<&Map>,
    running: Option<bool>,
    sign_in: Option<&str>,
    booted_at: Option<f64>,
) -> (Value, Value) {
    match status.filter(|_| running == Some(false)) {
        Some(status) => ended(status, sign_in, booted_at),
        None => None,
    }
    .map_or((Value::Null, Value::Null), |found| {
        (Value::from(found.how.as_str()), found.at)
    })
}

/// When the watcher last ticked. A cell that says something but no time is a tick at no time at all: long ago.
fn ticked_at(status: &Map) -> Option<f64> {
    let last = status
        .get("last_tick_at")
        .filter(|last| pyval::truthy(last))?;
    Some(number(last).unwrap_or(0.0))
}

/// A self-check with an `unknown_label` says it in the interface language too - its `text`, the self-check's line for
/// that label, composed here from the product's own words (`car_words::beta`), so the window needs no catalog key of
/// its own. Anything else is as the reader made it.
fn worded(control: &Control, found: Value) -> Value {
    let environ = |name: &str| control.host.environ(name);
    let windows = || control.host.windows_languages();
    worded_in(found, car_words::l10n::current(&environ, &windows))
}

/// `worded` in `locale`: a self-check with an `unknown_label` gets that label's `text`.
pub fn worded_in(mut found: Value, locale: &str) -> Value {
    let Value::Object(check) = &mut found else {
        return found;
    };
    if let Some(Value::Object(label)) = check.get_mut("unknown_label") {
        let word = |name: &str| match label.get(name) {
            Some(Value::Str(text)) => text.as_str().unwrap_or_default().to_owned(),
            _ => String::new(),
        };
        let count = match label.get("count") {
            Some(Value::Int(count)) => count.as_i64().unwrap_or(0),
            _ => 0,
        };
        let pointer = matches!(label.get("pointer"), Some(Value::Bool(true)));
        let said =
            car_words::beta::label_text(locale, &word("kind"), &word("word"), count, pointer);
        label.insert(Str::from("text"), Value::from(said));
    }
    found
}

/// The self-check file's document, or None where there is none to read.
pub(crate) fn stored_self_check(control: &Control) -> Option<Value> {
    let path = control.paths.path(car_config::Which::SelfCheckFile);
    let info = std::fs::metadata(path).ok()?;
    if !info.is_file() || control.host.is_symlink(path) || info.len() > 4096 {
        return None;
    }
    let text = String::from_utf8(control.host.read_file(path).ok()?).ok()?;
    car_machine::compat::loads(&text).ok()
}

/// The running watcher's self-check, or null where there is none to read.
fn read_self_check(control: &Control, status: Option<&Map>) -> Value {
    let found = stored_self_check(control).and_then(|document| {
        let started = status
            .and_then(|row| row.get("started_at"))
            .cloned()
            .unwrap_or(Value::Null);
        // A start that is no usable time cannot say which watcher wrote it.
        selfcheck::self_check(&document, &started).ok()
    });
    found.map_or(Value::Null, |found| worded(control, found))
}

/// What the file of an armed power action says.
enum PowerFile {
    Missing,
    /// Never an action of this product's: damaged, too large, or a link.
    Invalid,
    /// There is a file, and what it says cannot be told now.
    Unreadable,
    Read(Value),
}

impl Control {
    /// Whether the watcher runs; None where the probe itself was unavailable.
    pub fn watcher_running(&self) -> Option<bool> {
        self.host.watcher_running(&self.state_dir())
    }

    /// What is known about the watcher: the mutex probe plus its own heartbeat.
    pub fn watcher(&self, store: &State) -> Res<Value> {
        let running = self.watcher_running();
        let status = match store {
            State::Current(store) => look::heartbeat(store).ok().flatten(),
            State::Legacy(_) => None,
        };
        self.watcher_value(running, status.as_ref())
    }

    pub(crate) fn watcher_value(&self, running: Option<bool>, status: Option<&Map>) -> Res<Value> {
        Ok(self.watcher_seen(running, status)?.into_value())
    }

    pub(crate) fn watcher_seen(
        &self,
        running: Option<bool>,
        status: Option<&Map>,
    ) -> Res<WatcherSeen> {
        let held = |name: &str| -> Value {
            status
                .and_then(|row| row.get(name))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let ticking = status
            .filter(|_| running == Some(true))
            .and_then(ticked_at)
            .map(|last| {
                let now = self.host.now();
                let beat = Beat::look(self.beat.take(), last, now, self.host.monotonic());
                self.beat.set(Some(beat));
                beat.ticking(now)
            });
        let boot = self.host.boot();
        let (ended, ended_at) =
            if running == Some(false) && status.is_some_and(|row| !row.is_empty()) {
                how_it_ended(status, running, boot.sign_in.as_deref(), boot.booted_at)
            } else {
                (Value::Null, Value::Null)
            };
        let engine_state = match status.and_then(|row| row.get("engine_state")) {
            Some(found) => found.clone(),
            None => Value::from("unknown"),
        };
        Ok(WatcherSeen {
            running,
            ticking,
            engine_state: Lax::decode(engine_state),
            last_tick_at: Lax::decode(held("last_tick_at")),
            last_tick_ok: Lax::decode(held("last_tick_ok")),
            code_version: Lax::decode(held("code_version")),
            pid: Lax::decode(held("pid")),
            started_at: Lax::decode(held("started_at")),
            usage: held("usage"),
            awake_since: Lax::decode(if running == Some(true) {
                held("awake_since")
            } else {
                Value::Null
            }),
            memory_peak: Lax::decode(held("memory_peak")),
            ended: Lax::decode(ended),
            ended_at: Lax::decode(ended_at),
            self_check: if running == Some(true) {
                read_self_check(self, status)
            } else {
                Value::Null
            },
        })
    }

    /// What the running watcher holds in memory now, as `memory_now` beside its `memory_peak` in the
    /// `watcher` of a status `dashboard` carries: only while the mutex says it runs, only by the id and the start its
    /// heartbeat recorded (a reused id is another process), and only where Windows answers. Otherwise the key is not
    /// there - never a zero.
    pub fn add_memory_now(&self, status: &mut Value) {
        let Value::Object(status) = status else {
            return;
        };
        let Some(Value::Object(watcher)) = status.get_mut("watcher") else {
            return;
        };
        if watcher.get("running") != Some(&Value::Bool(true)) {
            return;
        }
        let pid = watcher.get("pid").and_then(number);
        let started = watcher.get("started_at").and_then(number);
        let (Some(pid), Some(started)) = (pid, started) else {
            return;
        };
        if pid < 1.0 || pid > f64::from(u32::MAX) || pid.fract() != 0.0 {
            return;
        }
        if let Some(bytes) = self.host.watcher_memory(pid as u32, started) {
            watcher.insert(Str::from("memory_now"), Value::from(bytes as i64));
        }
    }

    /// Which edition is installed here, and which edition the copy of this plugin Codex keeps is.
    pub fn plugin_copy(&self) -> Value {
        let installed = self.host.edition_name();
        let home = PathBuf::from(self.host.codex_home());
        let is_symlink = |path: &std::path::Path| self.host.is_symlink(path);
        let copy = edition::cached_copy(&home, &is_symlink).map(|found| found.as_str().to_owned());
        let matches = copy.as_ref().is_none_or(|found| *found == installed);
        let mut out = Map::new();
        out.insert(Str::from("installed"), Value::from(installed));
        out.insert(Str::from("copy"), copy.map_or(Value::Null, Value::from));
        out.insert(Str::from("matches"), Value::Bool(matches));
        Value::Object(out)
    }

    /// Whether this installation's watcher starts at sign-in.
    pub fn startup_enabled(&self) -> bool {
        match self.host.startup_read() {
            Ok(Some(value)) if !value.is_empty() => {
                car_platform::startup::run_belongs_to(&value, &self.paths.home)
            }
            _ => false,
        }
    }

    /// The Codex homes as Settings show them, with the Codex version in force read
    /// where the Dashboard reads it (the compatibility report).
    pub fn homes_view(&self, configured: &Value, found: &Value) -> Res<Value> {
        let os = self.host.os();
        if !pyval::truthy(configured) {
            return Ok(homes::view(&*os, configured, found, &Value::Null, false)?);
        }
        let version = car_policy::settings::load(&*os, &self.settings_path())
            .ok()
            .and_then(|loaded| {
                let view = self.host.compat_view(&self.state_dir(), &loaded);
                let engine = pyval::get(&view, "engine").ok()?;
                match engine {
                    Value::Object(engine) => engine.get("version").cloned(),
                    _ => None,
                }
            })
            .unwrap_or(Value::Null);
        Ok(homes::view(&*os, configured, found, &version, true)?)
    }

    /// How the armed power action reads now, and the action where it reads.
    pub fn read_power_action(&self) -> Res<(&'static str, Value)> {
        self.read_power_action_at(self.host.now())
    }

    /// [`Control::read_power_action`] as of `now`.
    pub fn read_power_action_at(&self, now: f64) -> Res<(&'static str, Value)> {
        Ok(match self.power_file(now)? {
            PowerFile::Missing => (poweraction::READ_MISSING, Value::Null),
            PowerFile::Invalid => (poweraction::READ_INVALID, Value::Null),
            PowerFile::Unreadable => (poweraction::READ_UNREADABLE, Value::Null),
            PowerFile::Read(document) => (poweraction::READ_OK, document),
        })
    }

    fn power_file(&self, now: f64) -> Res<PowerFile> {
        let path = self.paths.path(car_config::Which::PowerActionFile);
        if car_config::paths::is_link(&path.to_string_lossy()) {
            return Ok(PowerFile::Invalid);
        }
        let unread = |error: std::io::Error| match error.kind() {
            std::io::ErrorKind::NotFound => PowerFile::Missing,
            _ => PowerFile::Unreadable,
        };
        let info = match std::fs::metadata(path) {
            Ok(info) => info,
            Err(error) => return Ok(unread(error)),
        };
        if info.len() > POWER_FILE_LIMIT {
            return Ok(PowerFile::Invalid);
        }
        let bytes = match self.host.read_file(path) {
            Ok(bytes) => bytes,
            Err(error) => return Ok(unread(error)),
        };
        let parsed = String::from_utf8(bytes)
            .ok()
            .and_then(|text| car_machine::compat::loads(&text).ok());
        let Some(parsed) = parsed else {
            return Ok(PowerFile::Invalid);
        };
        let read_at = |now: f64| -> Res<Option<Value>> {
            let document = poweraction::read_document(&parsed, &Value::Float(now))?;
            Ok((!matches!(document, Value::Null)).then_some(document))
        };
        Ok(match read_at(now)? {
            Some(document) => PowerFile::Read(document),
            // A clock correction can make a valid arming temporarily unreadable. It is not off.
            None if read_at(f64::MAX)?.is_some() => PowerFile::Unreadable,
            None => PowerFile::Invalid,
        })
    }

    /// What a surface is told of the armed power action, or None while there is no file.
    pub fn power_view(&self) -> Res<Option<Value>> {
        let document = match self.power_file(self.host.now())? {
            PowerFile::Missing => return Ok(None),
            PowerFile::Unreadable => {
                return Ok(Some(Value::Object(Map::from([(
                    "unreadable".into(),
                    Value::Bool(true),
                )]))));
            }
            PowerFile::Invalid => Value::Null,
            PowerFile::Read(document) => document,
        };
        Ok(Some(poweraction::view(&document)?))
    }

    /// The facts before the edition adds its answer.
    pub fn observe(&self) -> Res<Observed> {
        self.observe_configured(|_| {})
    }

    /// The panel sets its language as soon as settings are known, even if opening state fails.
    pub(crate) fn observe_configured(&self, configured: impl FnOnce(&Map)) -> Res<Observed> {
        self.observe_from(None, configured, || self.open_status())
    }

    /// The same host questions and base status without reopening state.
    pub fn observe_with(&self, _store: &Store, look: &Look) -> Res<Observed> {
        self.observe_from(None, |_| {}, || self.tick_status(look))
    }

    /// The popup needs the edition's answer too, exactly once per successful status.
    pub fn get_status_with(&self, store: &Store, look: &Look) -> Res<Value> {
        self.render_status(self.observe_with(store, look)?)
    }

    pub(crate) fn window_status(&self) -> Res<Value> {
        let mut extra = Map::new();
        let facts = self.observe_from(Some(&mut extra), |_| {}, || self.open_status())?;
        let mut status = self.render_status(facts)?;
        if let Value::Object(map) = &mut status {
            map.extend(extra);
        }
        Ok(status)
    }

    fn observe_from(
        &self,
        mut extra: Option<&mut Map>,
        configured: impl FnOnce(&Map),
        read: impl FnOnce() -> Res<StateFacts>,
    ) -> Res<Observed> {
        let held = self.managed();
        let os = self.host.os();
        let loaded = match car_policy::settings::read(&*os, &self.settings_path()) {
            Err(car_policy::settings::SettingsError::Unreadable { .. }) => {
                if let Some(fields) = extra.as_deref_mut() {
                    fields.insert("settings_unreadable".into(), Value::Bool(true));
                }
                car_policy::settings::defaults()
            }
            result => result.map_err(unread)?,
        };
        let values = managed::clamp(&loaded, &held);
        configured(&values);
        let StateFacts {
            enabled,
            observe_only,
            counts,
            legacy,
            watcher,
            watcher_homes,
            codes,
            pending,
            marks,
        } = read()?;
        let enabled = enabled && !held.disable_auto_resume;
        let observe = observe_only || values.get("observe_only").is_some_and(pyval::truthy);
        let configured = values.get(homes::FIELD).cloned().unwrap_or(Value::Null);
        let configured = if pyval::truthy(&configured) {
            configured
        } else {
            Value::Array(Vec::new())
        };
        let seen = self.failure_seen_at()?;
        let failure = crate::seen::unseen_failure(marks.as_ref(), seen);
        let unconfirmed = crate::seen::unseen_unconfirmed(marks.as_ref(), seen);
        if let Some(fields) = extra
            && let Some(at) = failure.into_iter().chain(unconfirmed).reduce(f64::max)
        {
            fields.insert("failure_through".into(), Value::Float(at));
        }
        Ok(Observed {
            version: self.host.version(),
            edition: edition::shown(self.plug()),
            enabled,
            observe_only: observe,
            watcher,
            upgrade_pending: legacy,
            startup_enabled: self.startup_enabled(),
            pending,
            states: observed::counts(counts),
            codes,
            failure_unseen: failure.is_some(),
            unconfirmed_unseen: unconfirmed.is_some(),
            settings: values,
            managed: held
                .active()
                .then(|| Value::Array(held.codes().into_iter().map(Value::from).collect())),
            codex_homes: self.homes_view(&configured, &watcher_homes)?,
            power_action: self.power_view()?,
        })
    }

    /// One rendering and one edition question for every consumer, including the dashboard and MCP.
    pub fn get_status(&self) -> Res<Value> {
        self.render_status(self.observe()?)
    }

    pub(crate) fn render_status(&self, observed: Observed) -> Res<Value> {
        let mut facts = observed.into_value();
        let asked = SurfaceFacts::new(Surface::Status, &facts);
        if let Answer::Is(added) = self.plug().surface_question(asked)
            && let Value::Object(status) = &mut facts
        {
            // The last usage reading is the newest of the watcher's and the meter's, the one every surface says. Only a
            // plug's meter can make it another, so the standard edition's status is exactly what the watcher wrote.
            let reading = match status.get("watcher") {
                Some(Value::Object(fields)) => fields.get("usage").cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let added = Value::from(added);
            let made = car_machine::domain::usage::newest_made(&reading, &added)?;
            status.insert(Str::from(car_policy::plug::EXTRA), added);
            if let Some(newest) = made
                && let Some(Value::Object(fields)) = status.get_mut("watcher")
            {
                // The key keeps its place, or comes last where it was not there.
                fields.insert(Str::from("usage"), newest);
            }
        }
        Ok(facts)
    }
}

/// The most a power action's file holds.
const POWER_FILE_LIMIT: u64 = 32 * 1024;

#[test]
fn a_start_outside_float_range_only_hides_the_self_check() {
    let m = crate::twin_common::made("start-range");
    let path = m.control.paths.path(car_config::Which::SelfCheckFile);
    std::fs::write(
        path,
        br#"{"format":"codex-auto-resume/selfcheck/1","started_at":10,"updated_from":"0.6.29"}"#,
    )
    .unwrap();
    let seen = |at| {
        let mut status = Map::new();
        status.insert(Str::lit("started_at"), at);
        m.control
            .watcher_seen(Some(true), Some(&status))
            .unwrap()
            .self_check
    };
    assert_ne!(seen(Value::from(10)), Value::Null);
    let huge = car_machine::compat::loads(&"9".repeat(400)).unwrap();
    assert_eq!(seen(huge), Value::Null);
}
