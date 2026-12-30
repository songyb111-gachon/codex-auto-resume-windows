//! `compat/views.py`: a live report on request, and the view a reader - the window, the panel - may see.

use std::path::Path;
use std::sync::Arc;

use car_machine::compat::model::{Document, MAX_REPORT_BYTES, REPORT_MAX_AGE, decode};
use car_machine::json::{Map, NULL, Str, Value};
use car_machine::lax::Lax;
use car_machine::pyval::{self, Py};
use car_machine::vocab_gen::compat_model as words;

use super::cache::{Cache, read_cache, sources_of};
use super::facts::{Capabilities, Checks, Data, Engine, Verdict};
use super::files::{load_bundled, path_digest, product_version, read_capped, signature};
use super::probes::{
    self, api_checks_typed, candidate_paths, discover, documented_checks,
    engine_from_backend_typed, engine_from_discovery_typed, served_engines,
};
use super::report::{Report, View, build_report, validate_report_typed};
use super::reported;
use super::standing::evaluate_typed;
use crate::errors::{Error, Result};
use crate::system::System;
use crate::transport::Backend;

pub const SERVER_CHECK: &str = "app_server_matched";

/// Where the registry's files are, and what this installation is.
pub struct Registry {
    pub system: Arc<dyn System>,
    /// car-config's `Os` (Path.resolve, the link probe) for the candidate search.
    pub config: car_config::Os,
    /// `data/codex_compat.json` beside the package.
    pub bundled: String,
    /// `data/reported.json` beside the package.
    pub reported: String,
    /// `<home>/config/compat-cache.json`.
    pub cache_file: String,
    /// `<home>/config/compatibility.json`.
    pub report_file: String,
    /// `config.version()`.
    pub version: String,
}

impl Registry {
    /// `product_version()`.
    pub fn product(&self) -> String {
        product_version(&self.version)
    }
}

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    match value {
        Value::Object(map) => map.get(key).unwrap_or(&NULL),
        _ => &NULL,
    }
}

/// `assemble(...)`: the report of these checks and this data, built and validated.
#[allow(clippy::too_many_arguments)]
pub fn assemble(
    engine_checks: &Map,
    engine: &Value,
    other_checks: &Map,
    bundled: Option<&Document>,
    bundled_state: &'static str,
    cache: &Cache,
    product: &str,
    now: f64,
    acting: Option<&str>,
) -> Py<Value> {
    let mut checks = other_checks.clone();
    checks.extend(engine_checks.clone());
    let kept = ["found", "version", "signature", "path_digest", "candidates"]
        .map(|key| (Str::lit(key), get(engine, key).clone()));
    build_report(
        now,
        product,
        Value::Object(Map::from(kept)),
        data_of(bundled, bundled_state, cache).to_value(),
        &checks,
        Value::Object(
            capabilities(
                &Checks::of_map(&checks),
                get(engine, "version"),
                bundled,
                cache,
            )
            .to_map(),
        ),
        acting,
    )
}

/// [`assemble`] of what this process checked itself. Written and read back as any reader will read it, so a report no
/// reader could use is an error here.
#[allow(clippy::too_many_arguments)]
pub(super) fn assemble_typed(
    mut checks: Checks,
    engine_checks: &Checks,
    engine: &Engine,
    bundled: Option<&Document>,
    bundled_state: &'static str,
    cache: &Cache,
    product: &str,
    now: f64,
) -> Py<Report> {
    checks.join(engine_checks);
    let capabilities = capabilities(&checks, &engine.version_value(), bundled, cache);
    let written = build_report(
        now,
        product,
        engine.to_value(),
        data_of(bundled, bundled_state, cache).to_value(),
        &checks.to_map(),
        Value::Object(capabilities.to_map()),
        None,
    )?;
    validate_report_typed(&written, None)?.ok_or("ValueError")
}

fn capabilities(
    checks: &Checks,
    version: &Value,
    bundled: Option<&Document>,
    cache: &Cache,
) -> Capabilities {
    if cache.unreadable {
        Capabilities::unknown("local_check_unavailable")
    } else {
        evaluate_typed(checks, version, &sources_of(bundled, cache))
    }
}

fn data_of(bundled: Option<&Document>, bundled_state: &'static str, cache: &Cache) -> Data {
    Data {
        bundled: bundled_state,
        bundled_sequence: bundled.map(|document| document.sequence),
        cache: cache.state,
        cache_sequence: cache.sequence,
        cache_origin: cache.origin,
        fetched_at: cache.fetched_at,
        source: if words::RESTRICTING_STATES.contains(&cache.state) {
            "cache"
        } else if bundled.is_some() {
            "bundled"
        } else {
            "none"
        },
        expired: cache.state == "expired",
    }
}

/// `read_report(paths, now=)`: (report or None, status), validated on read.
pub fn read_report(report_file: &str, now: f64) -> Py<(Option<Value>, &'static str)> {
    let (report, status) = read_report_typed(report_file, now)?;
    Ok((report.map(|report| report.to_value()), status))
}

pub fn read_report_typed(report_file: &str, now: f64) -> Py<(Option<Report>, &'static str)> {
    if car_platform::job::mutex_exists(&publication_name(report_file))
        || unpublished(report_file).try_exists().unwrap_or(true)
    {
        return Ok((None, "invalid"));
    }
    if !Path::new(report_file).exists() {
        return Ok((None, "absent"));
    }
    let Ok(value) =
        read_capped(report_file, MAX_REPORT_BYTES).and_then(|raw| decode(&raw, MAX_REPORT_BYTES))
    else {
        return Ok((None, "invalid"));
    };
    Ok(match validate_report_typed(&value, Some(now))? {
        Some(report) => (Some(report), "ok"),
        None => (None, "invalid"),
    })
}

pub(super) fn publication_name(file: &str) -> String {
    car_platform::names::mutex_name_for(
        &file.to_lowercase().replace('/', "\\"),
        "compatibility.unavailable",
    )
}

pub(super) fn unpublished(file: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("{file}.unavailable"))
}

fn stale(report: &Report, now: f64) -> bool {
    now - report.checked_at > REPORT_MAX_AGE as f64
}

/// `_watchers_server_check(paths, now)`: what the watcher's own report last found of the app's server.
pub fn watchers_server_check(report_file: &str, now: f64, current: Option<&Engine>) -> Py<Value> {
    Ok(Value::lit(
        watchers_check(report_file, now, current)?.word(),
    ))
}

fn watchers_check(report_file: &str, now: f64, current: Option<&Engine>) -> Py<Verdict> {
    let (report, _) = read_report_typed(report_file, now)?;
    Ok(server_check(report.as_ref(), now, current))
}

fn server_check(report: Option<&Report>, now: f64, current: Option<&Engine>) -> Verdict {
    let Some(report) = report.filter(|report| !stale(report, now)) else {
        return Verdict::Unavailable;
    };
    // Only a live view combines two observations. Require positive identity on both sides.
    if let Some(engine) = current
        && !(engine.bound()
            && report.engine.found
            && engine.path_digest == report.engine.path_digest
            && engine.signature == report.engine.signature)
    {
        return Verdict::Unavailable;
    }
    report
        .checks
        .get(SERVER_CHECK)
        .unwrap_or(Verdict::Unavailable)
}

/// `_binding_holds(report, explicit)`: whether the report still describes the engine on disk. An engine part no report
/// may hold describes none.
pub fn binding_holds(registry: &Registry, report: &Value, explicit: Option<&str>) -> bool {
    Engine::read(get(report, "engine")).is_ok_and(|engine| binds(registry, &engine, explicit))
}

fn binds(registry: &Registry, engine: &Engine, explicit: Option<&str>) -> bool {
    let system = registry.system.as_ref();
    if !engine.found {
        let count = candidate_paths(system, &registry.config, explicit).len() as i64;
        return count == engine.candidates.unwrap_or(0);
    }
    if !engine.bound() {
        return false;
    }
    let held = |found: Option<String>| {
        found.map(|path| {
            let stamp = Lax::decode(signature(&path).unwrap_or(Value::Null));
            engine.signature.as_ref() == Some(&stamp)
        })
    };
    let matches = |path: &String| path_digest(system, path) == engine.path_digest;
    held(
        candidate_paths(system, &registry.config, explicit)
            .into_iter()
            .find(matches),
    )
    // v0.6.26 final (live acceptance R2b): before the app, the engines of its package on disk, so the report on the
    // app's engine stays bound while that very file is there, whether or not the app runs now.
    .or_else(|| held(probes::official(system, probes::package_engines(system)).find(matches)))
    .or_else(|| held(served_engines(system).into_iter().find(matches)))
    .unwrap_or(false)
}

/// `reported_for(view)`: what other people's filed reports add up to for the version a view names.
pub fn reported_for(registry: &Registry, view: &Value) -> Py<Value> {
    let engine = get(view, "engine");
    let named = pyval::is(get(view, "status"), "ok") && pyval::truthy(get(engine, "found"));
    let version = if named { get(engine, "version") } else { &NULL };
    reported::lookup(version, &registry.reported)
}

/// The view with what its reader is told beside it.
fn shown(registry: &Registry, view: &View, live: bool) -> Py<Value> {
    let version = view
        .version
        .as_deref()
        .filter(|_| view.status == "ok" && view.found)
        .map_or(Value::Null, Value::from);
    let reported = reported::lookup(&version, &registry.reported)?;
    let mut map = view.to_map();
    map.insert(Str::lit("live"), Value::Bool(live));
    map.insert(Str::lit("reported"), reported);
    Ok(Value::Object(map))
}

/// `read_view(paths, now=, explicit=)`: the report as every front end shows it, or UNKNOWN with the reason.
pub fn read_view(registry: &Registry, now: f64, explicit: Option<&str>) -> Py<Value> {
    let (report, status) = read_report_typed(&registry.report_file, now)?;
    let view = match &report {
        None => View::unusable(status, None),
        Some(report) if stale(report, now) => View::unusable("stale", Some(report)),
        Some(report) if !binds(registry, &report.engine, explicit) => {
            View::unusable("engine_changed", Some(report))
        }
        Some(report) => View::of(report),
    };
    shown(registry, &view, false)
}

/// `reader_view(paths, now=, settings=)`: `read_view` with the engine the settings, the environment or discovery
/// name.
pub fn reader_view(registry: &Registry, now: f64, settings: &Value) -> Py<Value> {
    let named = match settings {
        Value::Object(map) => map.get("codex_exe").cloned().unwrap_or(Value::Null),
        Value::Null => Value::Null,
        _ if !pyval::truthy(settings) => Value::Null,
        _ => return read_view(registry, now, None),
    };
    let explicit = if pyval::truthy(&named) {
        pyval::text(&named).map(str::to_owned)
    } else {
        registry
            .system
            .env(car_config::paths::ENV_CODEX_EXE)
            .filter(|each| !each.is_empty())
    };
    read_view(registry, now, explicit.as_deref())
}

/// `live_report(paths, codex_home, backend=, discovery=, explicit=, source=, now=)`: a fresh evaluation for a reader
/// with no watcher to ask. Never written anywhere.
pub fn live_report(
    registry: &Registry,
    codex_home: &str,
    backend: Option<&mut Backend>,
    discovery: Option<Vec<(String, Value)>>,
    explicit: Option<&str>,
    now: f64,
) -> Result<Value> {
    let report = live_report_typed(registry, codex_home, backend, discovery, explicit, now)?;
    Ok(report.to_value())
}

pub fn live_report_typed(
    registry: &Registry,
    codex_home: &str,
    backend: Option<&mut Backend>,
    discovery: Option<Vec<(String, Value)>>,
    explicit: Option<&str>,
    now: f64,
) -> Result<Report> {
    let product = registry.product();
    let mut discovery = discovery;
    let mut found = if backend.is_none() && discovery.is_none() {
        let (chosen, record) = discover(
            &registry.system,
            &registry.config,
            codex_home,
            explicit,
            &registry.version,
        )?;
        discovery = Some(record);
        chosen
    } else {
        None
    };
    let mut backend = match backend {
        Some(backend) => Some(backend),
        None => found.as_mut(),
    };
    let (mut engine_checks, engine) = match backend.as_deref_mut() {
        Some(backend) => engine_from_backend_typed(backend),
        None => {
            let count =
                candidate_paths(registry.system.as_ref(), &registry.config, explicit).len() as i64;
            engine_from_discovery_typed(
                registry.system.as_ref(),
                discovery.as_deref().unwrap_or(&[]),
                Some(count),
            )?
        }
    };
    if matches!(
        engine_checks.get(SERVER_CHECK),
        None | Some(Verdict::Unavailable)
    ) {
        let watcher =
            watchers_check(&registry.report_file, now, Some(&engine)).map_err(Error::Python)?;
        engine_checks.put(SERVER_CHECK, watcher);
    }
    let (bundled, bundled_state) = load_bundled(&registry.bundled, &product);
    let cache = read_cache(&registry.cache_file, bundled.as_ref(), &product, now);
    let mut other = documented_checks(
        registry.system.as_ref(),
        &super::probes::source_home(codex_home),
        backend.as_deref(),
    );
    other.join(&api_checks_typed(registry.system.as_ref()));
    assemble_typed(
        other,
        &engine_checks,
        &engine,
        bundled.as_ref(),
        bundled_state,
        &cache,
        &product,
        now,
    )
    .map_err(Error::Python)
}

/// `live_view(...)`.
pub fn live_view(
    registry: &Registry,
    codex_home: &str,
    backend: Option<&mut Backend>,
    discovery: Option<Vec<(String, Value)>>,
    explicit: Option<&str>,
    now: f64,
) -> Result<Value> {
    let report = live_report_typed(registry, codex_home, backend, discovery, explicit, now)?;
    shown(registry, &View::of(&report), true).map_err(Error::Python)
}

#[test]
fn a_live_check_does_not_borrow_a_different_engines_result() {
    let engine = |digest: &str, signature: &str| Engine {
        found: true,
        signature: Some(Lax::decode(car_machine::json::from_str(signature).unwrap())),
        path_digest: Some(digest.to_owned()),
        ..Engine::default()
    };
    let mut checks = Checks::default();
    checks.put(SERVER_CHECK, Verdict::Pass);
    let own = engine("a", "[1,2]");
    let report = Report {
        checked_at: 100.,
        product: "unknown".to_owned(),
        engine: own.clone(),
        data: data_of(None, "missing", &super::cache::cache_empty("absent")),
        overall: "unknown",
        checks,
        capabilities: Capabilities::unknown("report_absent"),
        acting: None,
    };
    let check = |engine: &Engine| server_check(Some(&report), 101., Some(engine));
    assert_eq!(check(&own), Verdict::Pass);
    for other in [
        engine("b", "[1,2]"),
        engine("a", "[1,3]"),
        engine("a", "[9,2]"),
        Engine::default(),
    ] {
        assert_eq!(check(&other), Verdict::Unavailable);
    }
}
