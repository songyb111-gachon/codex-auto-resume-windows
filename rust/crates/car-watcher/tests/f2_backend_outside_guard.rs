//! REVRACE F2: a launch worker inside the submission guard never waits for the backend the tick thread holds.
//!
//! A P12 worker sends with a launch guard on a store of its own: `store.submission_guard(key)` is SQLite's write lock
//! (`BEGIN IMMEDIATE`) around the one start of `codex queue`. The tick thread shares the worker's backend
//! (car-engine's `Transport`, one `Mutex` around car-codex's `Backend`) and holds it across each whole App Server call
//! (`usage()`, `loaded()`, `app_identity()`: up to 25 s). Where the worker took the backend again inside its guard, it
//! waited there for the tick's call with the write lock held, and every other writer of state.sqlite - a Pause, a
//! Cancel, a Postpone from the tray, the Dashboard or the console - waited SQLite's 10 s busy time and failed ("State
//! transaction failed"). v0.6.26's pool shared its backend with no lock, so a Pause that comes after the guard
//! commits as soon as the launch has started; one that commits first refuses the launch (I6, the guard's own check).
//!
//! Here the tick thread's call is a stand-in that holds the backend 15 s, taken while the worker is inside its guard;
//! a Pause from a third connection must commit within its busy time, and the worker's send is still accepted.
//!
//! This file is its own harness (`harness = false`): run with no arguments it is the test; started as `codex.exe` (a
//! copy in a scratch bin folder) it answers `--version`, `queue --help` and a send.
//! Run: `cargo test --locked -p car-watcher --test f2_backend_outside_guard` (in rust/; about 2 s, 15 s on failure).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use car_codex::errors::{Error, Result};
use car_codex::system::System;
use car_codex::transport::Backend as Codex;
use car_engine::seam::{Backend, LaunchGuard};
use car_engine::transport::Transport;
use car_machine::json::{Str, Value};
use car_machine::pyval::Py;
use car_store::session::Links;
use car_store::{Options, Store};

const THREAD: &str = "11111111-2222-4333-8444-555555555555";
const KEY: &str = "22222222-3333-4444-8555-666666666666";
const QUEUED: &str = "66666666-7777-4888-8999-aaaaaaaaaaaa";
/// How long the tick thread's stand-in call holds the backend: past SQLite's 10 s busy time.
const TICK_CALL: Duration = Duration::from_secs(15);

struct Stand;

impl System for Stand {
    fn env(&self, _name: &str) -> Option<String> {
        None
    }
    fn processes_named(&self, _names: &[&str], _families: &[&str]) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }
    fn resource_users(&self, _paths: &[String]) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }
    fn process_identity(&self, _pid: &Value) -> Result<Value> {
        Err(Error::Os)
    }
    fn signer(&self, _path: &str) -> std::result::Result<String, Option<&'static str>> {
        Ok("OpenAI OpCo, LLC".to_owned())
    }
    fn own_pid(&self) -> i64 {
        i64::from(std::process::id())
    }
    fn monotonic(&self) -> f64 {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64()
    }
    fn resolve(&self, text: &str) -> Option<String> {
        Some(text.to_owned())
    }
    fn restart_manager_available(&self) -> bool {
        false
    }
    fn package_roots(&self, _family: &str) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
}

struct NoLinks;

impl Links for NoLinks {
    fn is_symlink(&self, _path: &Path) -> bool {
        false
    }
}

/// The engine's part: what `codex.exe` answers.
fn engine(args: &[String]) {
    if args.iter().any(|each| each == "--version") {
        println!("codex-cli 0.0.0-f2");
        return;
    }
    if args.iter().any(|each| each == "--help") {
        println!("Usage: codex queue --thread <THREAD> --message <MESSAGE>");
        return;
    }
    if let Some(at) = args.iter().position(|each| each == "--thread") {
        let thread = args.get(at + 1).cloned().unwrap_or_default();
        println!("Queued message {QUEUED} for thread {thread}.");
    }
}

fn open(state: &Path) -> Store {
    let mut options = Options::new(Arc::new(NoLinks));
    options.migrate = true;
    Store::open_with(state, options).expect("a scratch store")
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1.0, |since| since.as_secs_f64())
}

/// The worker's launch guard: the store's own `submission_guard`, which permits this launch whatever the record says
/// (what is tested is the lock, not the consent), and which lets the tick thread take the backend once the write lock
/// is held - before the process is started inside it.
struct Gate<'a> {
    store: &'a Store,
    inside: mpsc::Sender<()>,
    tick_holds: Mutex<mpsc::Receiver<()>>,
}

impl LaunchGuard for Gate<'_> {
    fn enter(&self, body: &mut dyn FnMut(bool) -> Value) -> Py<Value> {
        self.store
            .submission_guard(KEY, |_| {
                let _ = self.inside.send(());
                let _ = self
                    .tick_holds
                    .lock()
                    .map(|waiting| waiting.recv_timeout(Duration::from_secs(30)));
                body(true)
            })
            .map_err(|_| "StoreError")
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|each| ["--version", "--help", "--thread"].contains(&each.as_str()))
    {
        engine(&args);
        return;
    }
    let scratch: PathBuf =
        std::env::temp_dir().join(format!("car-v0627-f2-guard-{}", std::process::id()));
    let bin = scratch.join("bin");
    let home = scratch.join("home");
    let state = scratch.join("state");
    std::fs::create_dir_all(&bin).expect("a scratch bin");
    std::fs::create_dir_all(&home).expect("a scratch home");
    let exe = bin.join("codex.exe");
    std::fs::copy(std::env::current_exe().expect("this test"), &exe).expect("the engine copy");
    drop(open(&state));

    let transport = Transport::new(Codex::new(
        Arc::new(Stand),
        &home.to_string_lossy(),
        &exe.to_string_lossy(),
        false,
        "0.6.27-beta.2",
    ));
    let send = transport.worker_send().expect("a send a worker can make");
    let (inside_tx, inside_rx) = mpsc::channel();
    let (holds_tx, holds_rx) = mpsc::channel();
    let worker_state = state.clone();
    let worker = std::thread::spawn(move || {
        let store = open(&worker_state);
        let gate = Gate {
            store: &store,
            inside: inside_tx,
            tick_holds: Mutex::new(holds_rx),
        };
        send(THREAD, &Str::from("keep going"), &gate)
    });

    // The tick thread: its next App Server call takes the backend once the worker is inside its guard.
    inside_rx
        .recv_timeout(Duration::from_secs(60))
        .expect("the worker enters its launch guard");
    let backend = Arc::clone(&transport.0);
    let (taken_tx, taken_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let held = backend.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = taken_tx.send(());
        std::thread::sleep(TICK_CALL);
        drop(held);
    });
    taken_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the tick thread takes the backend");
    let _ = holds_tx.send(());
    std::thread::sleep(Duration::from_millis(300));

    // A Pause from the tray: another connection, SQLite's 10 s busy time.
    let tray = open(&state);
    let started = Instant::now();
    let paused = tray.set_enabled(false, now());
    let took = started.elapsed();
    println!("pause answered {paused:?} after {took:?}");

    let answer = worker.join().expect("the worker ends");
    println!("send answered {answer:?}");
    let accepted = match &answer {
        Ok(Value::Object(map)) => {
            map.get("outcome") == Some(&Value::from("accepted"))
                && map.get("queue_id") == Some(&Value::from(QUEUED))
        }
        _ => false,
    };
    let settings = tray.settings().expect("the settings");
    let off = settings.get("enabled") == Some(&Value::Bool(false));
    drop(tray);
    let _ = std::fs::remove_dir_all(&scratch);
    if paused.is_err() || !off {
        eprintln!(
            "FAILED: a Pause from another connection did not commit within SQLite's busy time ({paused:?} after \
             {took:?}): the launch worker held the write lock while it waited for the backend the tick thread held"
        );
        std::process::exit(1);
    }
    if !accepted {
        eprintln!("FAILED: the worker's send was not accepted: {answer:?}");
        std::process::exit(1);
    }
    println!("ok");
    std::process::exit(0);
}
