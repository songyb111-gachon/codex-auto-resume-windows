//! `compat/evaluator.py`: the watcher's side - recompute when something changed, write the report, answer the gate's
//! one word - and the refresh a person asks for.

use car_config::winpath;
use car_machine::compat::model::{Document, RECOMPUTE_SECONDS};
use car_machine::json::{Value, to_string};

use super::cache::{Cache, cache_empty, coerce, judge_cache, read_cache, sources_of};
use super::facts::Verdict;
use super::files::{read_bundled, stamp, write_json_atomic};
use super::probes::{
    api_checks, candidate_paths, documented_checks, engine_from_backend_typed,
    engine_from_discovery_typed, server_check,
};
pub use super::refresh::{Ran, Refreshed, Runner, SystemRunner, run_refresh, run_refresh_typed};
use super::report::{AHEAD_SECONDS, Report};
use super::standing::{INCOMPATIBLE, UNKNOWN, accepted_word_on};
use super::views::{Registry, assemble_typed};
use crate::errors::{Error, Result};
use crate::transport::Backend;

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    match value {
        Value::Object(map) => map.get(key).unwrap_or(&NULL),
        _ => &NULL,
    }
}

/// What changes the engine the report is about: the backend (by identity, its file and the app's server) or the
/// record of discovery.
#[derive(Clone, Debug, PartialEq)]
enum EngineKey {
    Backend(u64, Option<(u64, u64)>, &'static str),
    Discovery(Vec<(String, String, [&'static str; 3])>),
}

/// What the log's line tells. It is written again only when one of these changes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    acting: Option<&'static str>,
    overall: &'static str,
    version: Option<String>,
    cache: &'static str,
    failing: Vec<String>,
    unmatched: bool,
}

/// The watcher's side of the registry.
pub struct Evaluator {
    pub registry: Registry,
    pub codex_home: String,
    pub explicit: Option<String>,
    pub product: String,
    log: Box<dyn FnMut(&str) + Send>,
    clock: Box<dyn FnMut() -> f64 + Send>,
    pub recompute: f64,
    pub bundled: Option<Document>,
    pub bundled_state: &'static str,
    pub cache: Cache,
    retry_cache: Option<std::time::Instant>,
    retry_bundled: Option<std::time::Instant>,
    cache_stamp: Option<Option<(u64, u64)>>,
    engine_key: Option<EngineKey>,
    last_at: Option<f64>,
    pub report: Option<Report>,
    pub acting: Option<&'static str>,
    said: Option<Said>,
    write_failed: bool,
    unpublished: Option<car_platform::sync::KeptMutex>,
    next_write: Option<std::time::Instant>,
}

impl Evaluator {
    pub fn new(
        registry: Registry,
        codex_home: &str,
        explicit: Option<&str>,
        product: Option<&str>,
        log: Box<dyn FnMut(&str) + Send>,
        mut clock: Box<dyn FnMut() -> f64 + Send>,
        recompute: Option<f64>,
    ) -> Evaluator {
        let product = product
            .filter(|each| !each.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| registry.product());
        let _now = clock();
        let (bundled, bundled_state, unread) = read_bundled(&registry.bundled, &product);
        Evaluator {
            codex_home: winpath::path_str(codex_home),
            explicit: explicit.map(str::to_owned),
            product,
            log,
            clock,
            recompute: recompute.unwrap_or(RECOMPUTE_SECONDS as f64),
            bundled,
            bundled_state,
            cache: cache_empty("absent"),
            cache_stamp: None,
            retry_cache: None,
            retry_bundled: unread.then(std::time::Instant::now),
            engine_key: None,
            last_at: None,
            report: None,
            acting: None,
            said: None,
            write_failed: false,
            unpublished: None,
            next_write: None,
            registry,
        }
    }

    /// `acting_for(backend)`: the gate's word for a backend that exists.
    pub fn acting_for(&self, backend: &Backend) -> &'static str {
        if self.cache.unreadable {
            return "unknown";
        }
        let version = backend
            .engine_version
            .as_deref()
            .map_or(Value::Null, Value::from);
        let second = backend.last_route() == Some(crate::transport::Route::AppServer);
        accepted_word_on(
            &version,
            &sources_of(self.bundled.as_ref(), &self.cache),
            second,
        )
    }

    fn engine_key_of(&self, backend: Option<&Backend>, discovery: &[(String, Value)]) -> EngineKey {
        if let Some(backend) = backend {
            return EngineKey::Backend(
                backend.object_id(),
                stamp(&backend.codex_exe).ok().flatten(),
                server_check(backend),
            );
        }
        let mut items: Vec<(String, String, [&'static str; 3])> = discovery
            .iter()
            .map(|(path, result)| {
                let signature =
                    to_string(get(result, "signature"), &Default::default()).unwrap_or_default();
                let kind = match get(result, "signature") {
                    Value::Array(_) => "list",
                    _ => "other",
                };
                (
                    path.clone(),
                    format!("{kind}:{signature}"),
                    [
                        coerce(get(result, "official_location")),
                        coerce(get(result, "version_runs")),
                        coerce(get(result, "queue_flags")),
                    ],
                )
            })
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        EngineKey::Discovery(items)
    }

    /// The bundled data once more where it could not be read, as the cache is. Whether it was read now.
    fn read_bundled_again(&mut self) -> bool {
        if self
            .retry_bundled
            .is_none_or(|since| since.elapsed().as_secs() < 30)
        {
            return false;
        }
        let (bundled, state, unread) = read_bundled(&self.registry.bundled, &self.product);
        (self.bundled, self.bundled_state) = (bundled, state);
        self.retry_bundled = unread.then(std::time::Instant::now);
        !unread
    }

    /// `tick(backend, discovery)`: called once per watcher tick, before the engine ticks. The gate's word.
    pub fn tick(
        &mut self,
        mut backend: Option<&mut Backend>,
        discovery: &[(String, Value)],
    ) -> Result<&'static str> {
        let now = (self.clock)();
        let found = stamp(&self.registry.cache_file).map_err(Error::Python)?;
        let bundled_changed = self.read_bundled_again();
        let mut cache_changed = bundled_changed
            || self.cache_stamp != Some(found)
            || self
                .retry_cache
                .is_some_and(|since| since.elapsed().as_secs() >= 30);
        if cache_changed {
            self.cache = read_cache(
                &self.registry.cache_file,
                self.bundled.as_ref(),
                &self.product,
                now,
            );
            self.retry_cache = self.cache.unreadable.then(std::time::Instant::now);
            self.cache_stamp = Some(found);
        } else {
            let judged = judge_cache(&self.cache, self.bundled.as_ref(), &self.product, now);
            if judged.state != self.cache.state {
                self.cache = judged;
                cache_changed = true;
            }
        }
        let engine_key = self.engine_key_of(backend.as_deref(), discovery);
        let due = self.report.is_none()
            || cache_changed
            || Some(&engine_key) != self.engine_key.as_ref()
            || self.last_at.is_none_or(|last| {
                // A clock put back since: no reader takes a report dated that far ahead.
                now - last >= self.recompute || last > now + AHEAD_SECONDS
            });
        let acting;
        if due {
            let (engine_checks, engine) = match backend.as_deref_mut() {
                Some(backend) => engine_from_backend_typed(backend),
                None => {
                    let count = candidate_paths(
                        self.registry.system.as_ref(),
                        &self.registry.config,
                        self.explicit.as_deref(),
                    )
                    .len() as i64;
                    engine_from_discovery_typed(
                        self.registry.system.as_ref(),
                        discovery,
                        Some(count),
                    )?
                }
            };
            let mut other = documented_checks(
                self.registry.system.as_ref(),
                &super::probes::source_home(&self.codex_home),
                backend.as_deref(),
            );
            other.join(&api_checks(self.registry.system.as_ref()));
            let mut report = assemble_typed(
                other,
                &engine_checks,
                &engine,
                self.bundled.as_ref(),
                self.bundled_state,
                &self.cache,
                &self.product,
                now,
            )
            .map_err(Error::Python)?;
            acting = match backend.as_deref() {
                Some(backend) => self.acting_for(backend),
                None => report.overall,
            };
            report.acting = Some(acting);
            self.report = Some(report);
            self.engine_key = Some(engine_key);
            self.last_at = Some(now);
            self.write();
        } else {
            let (overall, before) = self
                .report
                .as_ref()
                .map_or(("unknown", None), |report| (report.overall, report.acting));
            acting = match backend.as_deref() {
                Some(backend) => self.acting_for(backend),
                None => overall,
            };
            if self
                .next_write
                .is_some_and(|due| std::time::Instant::now() >= due)
                || before != Some(acting)
            {
                if let Some(report) = &mut self.report {
                    report.acting = Some(acting);
                }
                self.write();
            }
        }
        self.acting = Some(acting);
        self.say();
        Ok(acting)
    }

    /// `_write()`: the report, atomically; a failure is said once in the log.
    fn write(&mut self) {
        let report = self.report.as_ref().map_or(Value::Null, Report::to_value);
        match publish_report(&self.registry.report_file, &report, &mut self.unpublished) {
            Ok(()) => {
                self.write_failed = false;
                self.next_write = None;
            }
            Err(_) => {
                if !self.write_failed {
                    (self.log)(
                        "compatibility report could not be written; readers will show unknown",
                    );
                }
                self.write_failed = true;
                self.next_write =
                    Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
            }
        }
    }

    /// `_say()`: one log line whenever what is known changes.
    fn say(&mut self) {
        let Some(report) = &self.report else {
            return;
        };
        let mut failing: Vec<String> = report
            .capabilities
            .iter()
            .filter(|each| {
                (each.state == INCOMPATIBLE || each.state == UNKNOWN)
                    && each.reason != "not_implemented"
            })
            .map(|each| format!("{}={}/{}", each.name, each.state, each.reason))
            .collect();
        failing.sort();
        let said = Said {
            acting: report.acting,
            overall: report.overall,
            version: report.engine.version.clone(),
            cache: report.data.cache,
            failing,
            unmatched: report.checks.is("app_server_matched", Verdict::Fail),
        };
        if self.said.as_ref() == Some(&said) {
            return;
        }
        if said.unmatched {
            (self.log)(
                "compatibility: the ChatGPT app runs, and no Codex server of its could be matched",
            );
        }
        let line = format!(
            "compatibility: acting {}, found {} (engine {}; data {}, cache {}){}",
            said.acting.unwrap_or("None"),
            said.overall,
            said.version
                .as_deref()
                .filter(|version| !version.is_empty())
                .unwrap_or("not found"),
            report.data.source,
            said.cache,
            if said.failing.is_empty() {
                String::new()
            } else {
                format!("; not established: {}", said.failing.join(", "))
            }
        );
        self.said = Some(said);
        (self.log)(&line);
    }
}

fn publish_report(
    file: &str,
    report: &Value,
    unavailable: &mut Option<car_platform::sync::KeptMutex>,
) -> std::io::Result<()> {
    // A reader can have the old report open without sharing delete. Mark that report
    // unusable beside it until the next successful replace. Never truncate a held report.
    let marker = super::views::unpublished(file);
    if let Err(error) = write_json_atomic(file, report, "compatibility.") {
        // A full or read-only directory may reject even the marker. Keep one
        // named handle visible to other processes for this evaluator's lifetime.
        if unavailable.is_none() {
            let handle = car_platform::sync::KeptMutex::new(&super::views::publication_name(file));
            if handle.take().is_ok() {
                handle.give();
                *unavailable = Some(handle);
            }
        }
        let _ = std::fs::File::create_new(marker);
        return Err(error);
    }
    *unavailable = None;
    match std::fs::symlink_metadata(&marker) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(info) if info.is_file() && info.len() == 0 => std::fs::remove_file(marker),
        _ => Err(std::io::Error::other("unexpected report marker")),
    }
}

#[test]
fn a_locked_report_cannot_keep_a_previous_grade_in_force() {
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;
    let home = std::env::temp_dir().join(format!("car-report-replace-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    let file = home.join("compatibility.json");
    let path = file.to_str().unwrap();
    let report=car_machine::json::from_str(r#"{
        "format":"codex-auto-resume-compat-report/1","checked_at":1790000000,"product":"0.6.26",
        "engine":{"found":true,"version":null,"signature":null,"path_digest":null,"candidates":1},
        "data":{"bundled":"ok","bundled_sequence":14,"cache":"absent","cache_sequence":null,
                "cache_origin":null,"fetched_at":null,"source":"bundled","expired":false},
        "overall":"structurally_compatible","checks":{"official_location":"PASS","version_runs":"PASS","queue_flags":"PASS","single_candidate":"PASS","app_server_matched":"FAIL"},"capabilities":{
            "engine_present":{"state":"COMPATIBLE","reason":"local_checks_passed","source":"local","tier":"conservative"},
            "exact_thread_recovery":{"state":"COMPATIBLE","reason":"local_checks_passed","source":"local","tier":"conservative"}},
        "acting":"structurally_compatible"}"#).unwrap();
    // One directly probed path can be absent from a later candidate enumeration.
    let mut bound = report.clone();
    if let Value::Object(ref mut map) = bound
        && let Some(Value::Object(engine)) = map.get_mut("engine")
    {
        engine.insert("candidates".into(), 0.into());
        engine.insert("path_digest".into(), Value::from("a".repeat(64)));
        engine.insert("signature".into(), Value::Array(vec![1.into(), 2.into()]));
    }
    assert!(
        super::report::validate_report(&bound, None)
            .unwrap()
            .is_some()
    );
    let read = || super::views::read_report(path, 1790000001.).unwrap().1;
    let mut marker = None;
    publish_report(path, &report, &mut marker).unwrap();
    assert_eq!(read(), "ok");
    let lock = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(&file)
        .unwrap();
    let mut updated = report.clone().into_object().unwrap();
    updated.insert("acting".into(), Value::from("incompatible"));
    let updated = Value::Object(updated);
    assert!(publish_report(path, &updated, &mut marker).is_err());
    let while_locked = read();
    // Simulate the directory being unable to keep the marker.
    fs::remove_file(super::views::unpublished(path)).unwrap();
    let without_marker = read();
    drop(lock);
    publish_report(path, &updated, &mut marker).unwrap();
    assert_eq!(read(), "ok");
    fs::remove_dir_all(home).unwrap();
    assert_eq!(while_locked, "invalid");
    assert_eq!(without_marker, "invalid");
}

#[test]
fn impossible_report_is_refused() {
    let report=car_machine::json::from_str(r#"{
        "format":"codex-auto-resume-compat-report/1","checked_at":1790000000,"product":"0.6.26",
        "engine":{"found":false,"version":null,"signature":null,"path_digest":null,"candidates":0},
        "data":{"bundled":"ok","bundled_sequence":14,"cache":"absent","cache_sequence":null,
                "cache_origin":null,"fetched_at":null,"source":"bundled","expired":false},
        "overall":"structurally_compatible","checks":{"app_server_matched":"FAIL"},"capabilities":{
            "engine_present":{"state":"COMPATIBLE","reason":"local_checks_passed","source":"local","tier":"conservative"},
            "exact_thread_recovery":{"state":"COMPATIBLE","reason":"local_checks_passed","source":"local","tier":"conservative"}},
        "acting":"structurally_compatible"}"#).unwrap();

    assert!(
        super::report::validate_report(&report, None)
            .unwrap()
            .is_none()
    );
}

#[cfg(test)]
mod again;
