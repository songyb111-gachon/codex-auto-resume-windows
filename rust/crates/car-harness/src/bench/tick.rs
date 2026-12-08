//! `bench tick`: `Engine::tick` over the fixtures `tests/rustdiff/bench_reference.py fixtures` made (see `bench`).
//!
//! The engine is the product's: car-store's `Store` and car-codex's `LocalSource` on a COPY of the fixture, the NULL plug,
//! quiet hours read in UTC, at the clock the fixture names. Its backend is a stand-in with the answers of
//! `codexsim.SimBackend` for a loaded app and every conversation loaded; it counts what it is asked, and a send fails
//! the run (the fixture's records are waiting for a reset an hour away, so none is ever due).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use car_engine::{Backend, Engine, Given, LaunchGuard};
use car_machine::json::{Map, Str, Value};
use car_machine::pyval::Py;
use car_policy::plug::Guarded;
use car_store::Store;
use car_watcher::join::codex::CodexSource;

use super::{Plan, Row, alloc, flag};
use crate::classify::Zone;
use crate::object;
use crate::policy::PlatformOs;

/// How many ticks the allocation pass counts (the allocations of one tick are a steady number; a few are averaged).
const ALLOCATION_TICKS: usize = 5;

/// `codexsim.APP`: the app the stand-in backend finds.
fn app() -> Value {
    let server = object([
        ("pid", Value::from(20)),
        ("created", Value::from(200)),
        ("path", Value::from("codex")),
    ]);
    object([
        ("pid", Value::from(10)),
        ("created", Value::from(100)),
        ("path", Value::from("app")),
        ("server", server),
    ])
}

/// `SimBackend` for a loaded app and the fixture's conversations loaded; every question counted.
struct Quiet {
    calls: Arc<AtomicU64>,
    sends: Arc<AtomicU64>,
    threads: HashSet<String>,
}

impl Backend for Quiet {
    fn app_identity(&self) -> Py<Value> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(app())
    }

    fn loaded(&self, thread_id: &str, app_identity: &Value) -> Py<Value> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if *app_identity == Value::Null || *app_identity != app() {
            return Ok(Value::from("unknown"));
        }
        Ok(Value::from(if self.threads.contains(thread_id) {
            "loaded"
        } else {
            "notLoaded"
        }))
    }

    fn usage(&self) -> Py<Value> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(object([
            ("available", Value::Bool(true)),
            ("reset_at", Value::Null),
            ("limit_type", Value::from("exposed_windows")),
            ("reason", Value::from("ok")),
        ]))
    }

    fn send(&self, _thread_id: &str, _prompt: &Str, _guard: &dyn LaunchGuard) -> Py<Value> {
        self.sends.fetch_add(1, Ordering::Relaxed);
        Ok(object([
            ("outcome", Value::from("unknown")),
            ("error_code", Value::from("queue_timeout")),
        ]))
    }

    fn delete_queue(&self, _thread_id: &str, _queue_id: &str) -> Py<Value> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(Value::Bool(false))
    }
}

/// A fixture folder's `fixture.json`: its clock and its conversations.
struct Fixture {
    records: u64,
    clock: f64,
    threads: HashSet<String>,
}

fn read_fixture(folder: &Path) -> Result<Fixture, String> {
    let path = folder.join("fixture.json");
    let text =
        std::fs::read_to_string(&path).map_err(|why| format!("{}: {why}", path.display()))?;
    let found: serde_json::Value =
        serde_json::from_str(&text).map_err(|why| format!("{}: {why}", path.display()))?;
    Ok(Fixture {
        records: found["records"].as_u64().ok_or("fixture.json: records")?,
        clock: found["clock"].as_f64().ok_or("fixture.json: clock")?,
        threads: found["threads"]
            .as_array()
            .ok_or("fixture.json: threads")?
            .iter()
            .filter_map(|each| each.as_str().map(str::to_owned))
            .collect(),
    })
}

/// A folder and everything under it, copied.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Where a run's copy goes: its own folder under the temp folder, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(records: u64) -> Scratch {
        Scratch(
            std::env::temp_dir().join(format!("car-bench-tick-{}-{records}", std::process::id())),
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// How many of the store's records wait.
fn waiting(store: &Store) -> u64 {
    let words = car_machine::vocab_gen::domain_states::WAITING;
    store.all_records().map_or(0, |rows| {
        rows.iter()
            .filter(|row| {
                matches!(row.get("state"), Some(Value::Str(state))
                    if state.as_str().is_some_and(|word| words.contains(&word)))
            })
            .count() as u64
    })
}

/// An engine over a fixture copy, the store it reads, and the backend's two counters (questions, sends).
struct Ticking {
    engine: Engine,
    store: Rc<Store>,
    calls: Arc<AtomicU64>,
    sends: Arc<AtomicU64>,
}

/// The engine of a fixture copy at `root` (its `state/` and `codex-home/`), and the backend's counters.
fn engine_of(root: &Path, clock: f64, threads: HashSet<String>) -> Result<Ticking, String> {
    let options = car_store::Options {
        migrate: false,
        check: true,
        clock: Box::new(move || clock),
        links: crate::links::for_store(),
    };
    let store = Rc::new(
        Store::open_with(&root.join("state"), options)
            .map_err(|error| format!("{}: {}", error.class(), error.message()))?,
    );
    let codex = root.join("codex-home");
    let source =
        car_codex::source::LocalSource::new(Arc::new(PlatformOs), &codex.to_string_lossy(), None)
            .map_err(|error| error.class().to_owned())?;
    let (calls, sends) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let given = Given {
        dispatch_lock: None,
        clock: Box::new(move || clock),
        log: Some(Box::new(|_thread, _event, _detail| {})),
        options: Map::new(),
        notify: Some(Box::new(|_event, _payload| Ok(()))),
        language: None,
        home_lock: Some(Box::new(|| Ok(true))),
        engine_state: Some(Box::new(|| Ok(Value::from("verified")))),
        plug: Arc::new(Guarded::null()),
        connectivity: Some(Box::new(|| Ok(Value::Null))),
        home_key: String::new(),
        open_store: false,
        once_words: None,
        draw: Box::new(|| 0.0),
        local: Box::new(Zone::of(&Value::Array(vec![
            Value::from(0),
            Value::from(0),
            Value::from(0),
            Value::from(0),
        ]))),
        environ: Box::new(|_name| None),
        windows_languages: Box::new(Vec::new),
        os: Arc::new(PlatformOs),
    };
    let engine = Engine::new(
        Box::new(car_watcher::join::store::EngineStore(store.clone(), None)),
        Box::new(CodexSource(source)),
        Box::new(Quiet {
            calls: calls.clone(),
            sends: sends.clone(),
            threads,
        }),
        given,
    );
    Ok(Ticking {
        engine,
        store,
        calls,
        sends,
    })
}

/// One fixture's row: its ticks timed, then a few counted.
pub fn tick_row(fixture: &Path, plan: &Plan) -> Result<Row, String> {
    let found = read_fixture(fixture)?;
    let scratch = Scratch::new(found.records);
    let _ = std::fs::remove_dir_all(&scratch.0);
    copy_tree(fixture, &scratch.0)
        .map_err(|why| format!("copying {}: {why}", fixture.display()))?;
    let Ticking {
        mut engine,
        store,
        calls,
        sends,
    } = engine_of(&scratch.0, found.clock, found.threads)?;
    let budget = Duration::from_secs_f64(plan.budget_seconds);
    let tick = |engine: &mut Engine| {
        engine
            .tick()
            .map_err(|class| format!("a tick raised {class}"))
    };

    let began = Instant::now();
    for _ in 0..plan.warmup {
        tick(&mut engine)?;
        if began.elapsed() > budget {
            break;
        }
    }
    calls.store(0, Ordering::Relaxed);
    let mut taken: Vec<u64> = Vec::new();
    let began = Instant::now();
    for _ in 0..plan.samples {
        let started = Instant::now();
        tick(&mut engine)?;
        taken.push(started.elapsed().as_nanos() as u64);
        // A tick of a big fixture takes long: the budget ends the run once three samples are in.
        if taken.len() >= 3 && began.elapsed() > budget {
            break;
        }
    }
    let per_tick = calls.load(Ordering::Relaxed) as f64 / taken.len().max(1) as f64;
    // The allocation pass: counting on, a few ticks, never inside the timed ones.
    let counted = ALLOCATION_TICKS.min(plan.samples.max(1));
    alloc::start();
    let mut ticked = Ok(());
    for _ in 0..counted {
        ticked = tick(&mut engine);
        if ticked.is_err() {
            break;
        }
    }
    let counts = alloc::stop();
    ticked?;
    if sends.load(Ordering::Relaxed) != 0 {
        return Err(format!(
            "a tick of the fixture sent ({}): it is not waiting",
            sends.load(Ordering::Relaxed)
        ));
    }
    let mut row = Row::of("tick", Some(found.records), &taken);
    row.allocs = Some(counts.allocations as f64 / counted as f64);
    row.alloc_bytes = Some(counts.bytes as f64 / counted as f64);
    row.backend_calls = Some(per_tick);
    row.waiting = Some(waiting(&store));
    drop(engine);
    Ok(row)
}

/// `bench tick --fixtures DIR [--records ...]`: a row per size.
pub fn run(arguments: &[String]) -> Result<Vec<Row>, String> {
    let fixtures =
        PathBuf::from(flag(arguments, "--fixtures").ok_or("--fixtures DIR is required")?);
    let plan = Plan::read(arguments)?;
    let sizes = flag(arguments, "--records").unwrap_or("10,100,1000");
    let mut rows = Vec::new();
    for size in sizes.split(',').filter(|each| !each.trim().is_empty()) {
        let size: u64 = size
            .trim()
            .parse()
            .map_err(|_| format!("--records wants numbers, not {size:?}"))?;
        rows.push(tick_row(&fixtures.join(format!("records-{size}")), &plan)?);
    }
    Ok(rows)
}
