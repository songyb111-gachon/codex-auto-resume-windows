"""Dev-only tick attribution on private copies of baseline fixtures.

Temporarily instrument the Rust sources, build offline, measure, and restore
the exact original bytes. Run from the worktree root, with no other build or
editor changing these files. Supply the pre-existing baseline fixture folder.
"""

import argparse
import ctypes
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "src" / "rust"
CRATES = RUST / "crates"
TARGETS = RUST / "target"
if str(ROOT / "tests") not in sys.path:
    sys.path.insert(0, str(ROOT / "tests"))
from rustdiff.bench_reference import copy_fixture  # noqa: E402
NO_WINDOW = 0x08000000
PROBE = r'''
pub mod tick_probe {
    use std::{cell::RefCell, collections::BTreeMap, time::Instant};
    #[derive(Default)]
    struct State {
        active: bool,
        stack: Vec<(u64, u64)>,
        spans: BTreeMap<&'static str, (u64, u64, u64, u64, u64)>,
        paths: BTreeMap<String, u64>,
        bytes: u64,
    }
    thread_local! { static STATE: RefCell<State> = RefCell::new(State::default()); }
    pub struct Span(&'static str, Option<Instant>, u64);
    pub fn span(name: &'static str) -> Span {
        STATE.with_borrow_mut(|s| {
            if !s.active { return Span(name, None, 0); }
            s.stack.push((0, 0));
            Span(name, Some(Instant::now()), cycles())
        })
    }
    impl Drop for Span {
        fn drop(&mut self) {
            let Some(start) = self.1 else { return; };
            let elapsed = start.elapsed().as_nanos() as u64;
            let own_cycles = cycles().saturating_sub(self.2);
            STATE.with_borrow_mut(|s| {
                let children = s.stack.pop().unwrap();
                if let Some(parent) = s.stack.last_mut() { parent.0 += elapsed; parent.1 += own_cycles; }
                let row = s.spans.entry(self.0).or_default();
                row.0 += 1; row.1 += elapsed; row.2 += elapsed.saturating_sub(children.0);
                row.3 += own_cycles; row.4 += own_cycles.saturating_sub(children.1);
            });
        }
    }
    pub fn path(p: &std::path::Path) {
        STATE.with_borrow_mut(|s| {
            if s.active { *s.paths.entry(p.file_name().unwrap_or_default().to_string_lossy().into_owned()).or_default() += 1; }
        });
    }
    pub fn bytes(n: usize) { STATE.with_borrow_mut(|s| if s.active { s.bytes += n as u64 }); }
    pub fn start() { STATE.with_borrow_mut(|s| *s = State { active: true, ..State::default() }); }
    pub fn end(records: u64, elapsed: u64, cpu: u64) {
        STATE.with_borrow_mut(|s| {
            s.active = false;
            assert!(s.stack.is_empty());
            println!("TICK {records} {elapsed} {cpu} {}", s.bytes);
            for (name, (n, inclusive, exclusive, cycles, own_cycles)) in &s.spans { println!("SPAN {name} {n} {inclusive} {exclusive} {cycles} {own_cycles}"); }
            for (path, n) in &s.paths { println!("PATH {path} {n}"); }
            println!("END");
        });
    }
    // FILETIME is two DWORDs. The process total includes kernel and user time.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetCurrentThread() -> isize;
        fn QueryThreadCycleTime(t: isize, cycles: *mut u64) -> i32;
        fn GetProcessTimes(p: isize, c: *mut u32, e: *mut u32, k: *mut u32, u: *mut u32) -> i32;
    }
    fn cycles() -> u64 {
        let mut count = 0;
        assert_ne!(unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut count) }, 0);
        count
    }
    pub fn cpu_ns() -> u64 {
        let (mut c, mut e, mut k, mut u) = ([0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2]);
        assert_ne!(unsafe { GetProcessTimes(GetCurrentProcess(), c.as_mut_ptr(), e.as_mut_ptr(), k.as_mut_ptr(), u.as_mut_ptr()) }, 0);
        let ticks = |x: [u32; 2]| (u64::from(x[1]) << 32) | u64::from(x[0]);
        (ticks(k) + ticks(u)) * 100
    }
}
'''


def probe_module(experimental_cache):
    if not experimental_cache:
        return PROBE
    return (PROBE.replace("        bytes: u64,", "        bytes: u64,\n        resolved: BTreeMap<String, String>,")
            .replace("    pub fn start()", '''    pub fn cached(kind: &str) -> Option<String> {
        STATE.with_borrow(|s| if s.active { s.resolved.get(kind).cloned() } else { None })
    }
    pub fn remember(kind: &str, path: &str) {
        STATE.with_borrow_mut(|s| if s.active { s.resolved.insert(kind.to_owned(), path.to_owned()); });
    }
    pub fn start()'''))


def instrument(parse_spans=False, experimental_cache=False):
    originals = {}

    def edit(name, transform):
        path = CRATES / name
        raw = path.read_bytes()
        originals.setdefault(path, raw)
        text = raw.decode("utf-8")
        new = transform(text)
        if new == text:
            raise RuntimeError(f"probe made no change to {name}")
        path.write_bytes(new.encode("utf-8"))

    def replace(name, old, new):
        def change(text):
            if text.count(old) != 1:
                raise RuntimeError(f"probe anchor in {name} must appear exactly once: {old!r}")
            return text.replace(old, new)
        edit(name, change)

    def spans(name, functions, namespace="car_machine::tick_probe"):
        def change(text):
            for fn, label in functions.items():
                pattern = r"\bfn " + fn + r"\b[^{}]*?\{"
                matches = list(re.finditer(pattern, text))
                if len(matches) != 1:
                    raise RuntimeError(f"probe function anchor {name}:{fn} matched {len(matches)} times")
                at = matches[0].end()
                text = text[:at] + f'\n        let _tick_span = {namespace}::span({label});' + text[at:]
            return text
        edit(name, change)

    def group(name, prefix, functions, namespace="car_machine::tick_probe"):
        spans(name, {fn: json.dumps(prefix + "." + fn) for fn in functions.split()}, namespace)

    try:
        if "pub mod tick_probe" in (CRATES / "car-machine/src/lib.rs").read_text(encoding="utf-8"):
            raise RuntimeError("tick probe is already installed")
        edit("car-machine/src/lib.rs", lambda text: text + probe_module(experimental_cache))
        group("car-engine/src/lib.rs", "engine", "tick tick_once tick_recover")
        group("car-engine/src/freshness.rs", "engine", "observe_projections projection_now schedule_gate")
        spans("car-engine/src/dispatch.rs", {"look": '"engine.attempt"', "attempt_once": '"engine.attempt_once"'})
        group("car-engine/src/detect.rs", "engine", "collect_for_tick collect_one")
        group("car-engine/src/detect/passed.rs", "engine", "say_passed_over")
        group("car-engine/src/outcome.rs", "engine", "observe_all")
        group("car-scheduler/src/watch.rs", "scheduler", "watch watch_record")
        group("car-store/src/session.rs", "store", "connect begin")
        spans("car-store/src/value.rs", {
            "execute": 'match sql { "BEGIN" => "store.begin_read", "BEGIN IMMEDIATE" => "store.begin_write", "COMMIT" => "store.commit", "ROLLBACK" => "store.rollback", _ => "store.execute" }',
            "rows": '"store.rows"', "tuples": '"store.tuples"',
        })
        group("car-codex/src/source/mod.rs", "codex", "resolve with_db schema_ok")
        if experimental_cache:
            replace("car-codex/src/source/mod.rs", "        let reset = |_: &Error| self.reset_break(index);", '''        if let Some(path) = car_machine::tick_probe::cached(kind) { return Ok(path); }
        let reset = |_: &Error| self.reset_break(index);''')
            replace("car-codex/src/source/mod.rs", "                return Ok(name_of(&path));", '''                let name = name_of(&path);
                car_machine::tick_probe::remember(kind, &name);
                return Ok(name);''')
        group("car-codex/src/source/chain.rs", "codex", "chain owner rollout_path ids")
        group("car-codex/src/source/turns.rs", "codex", "projection")
        group("car-codex/src/source/failed.rs", "codex", "latest_failures passed_over_with")
        group("car-codex/src/source/written.rs", "codex", "eligibility")
        group("car-codex/src/paths.rs", "path", "safe_path newest_generation")
        spans("car-codex/src/source/batch.rs", {"newest_pair": '"path.newest_generation"'})
        spans("car-codex/src/sql.rs", {"connect": '"sql.connect"', "query": 'if sql.starts_with("PRAGMA") { "sql.schema_query" } else { "sql.data_query" }'})
        group("car-codex/src/rollout/mod.rs", "rollout", "confined rglob splits meta_id")
        group("car-codex/src/rollout/scan.rs", "rollout", "readline session_meta read_scan turn_end superseded_in turn_trigger")
        replace("car-codex/src/rollout/scan.rs", "    Ok(line)\n}", "    car_machine::tick_probe::bytes(line.len());\n    Ok(line)\n}")
        replace("car-codex/src/rollout/scan.rs", "        Ok(Some(data))", "        car_machine::tick_probe::bytes(data.len());\n        Ok(Some(data))")
        replace("car-codex/src/sql.rs", "    let text = path.to_string_lossy();", "    car_machine::tick_probe::path(path);\n    let text = path.to_string_lossy();")
        group("car-machine/src/json/read.rs", "json", "from_str from_slice", "crate::tick_probe")
        group("car-machine/src/json/write.rs", "json", "to_string", "crate::tick_probe")
        if parse_spans:
            group("car-policy/src/classify/pyjson.rs", "json", "loads")
        replace("car-machine/src/files.rs", "    options().read(true).open(path)", '    let _tick_span = crate::tick_probe::span("file.open");\n    crate::tick_probe::path(path.as_ref());\n    options().read(true).open(path)')
        group("car-watcher/src/watchloop.rs", "watcher", "tick_body heartbeat keep_awake after_work memory status")
        spans("car-watcher/src/homes.rs", {"look": '"watcher.other_homes"'})  # v0.6.29: the homes look for themselves
        group("car-watcher/src/watchloop/selfcheck.rs", "watcher", "self_check")
        group("car-platform/src/kernel.rs", "platform", "processes_named process_identity")
        group("car-platform/src/inventory.rs", "platform", "resource_users")
        replace("car-watcher/src/watchloop.rs", "    loop {\n        let mut ok = false;", '''    loop {
        let idle = std::env::var_os("CAR_TICK_IDLE").is_some();
        let began = std::time::Instant::now();
        let cpu = if idle { car_machine::tick_probe::start(); car_machine::tick_probe::cpu_ns() } else { 0 };
        let mut ok = false;''')
        replace("car-watcher/src/watchloop.rs", "        let last_tick = world.monotonic();", '''        if idle {
            let elapsed = began.elapsed().as_nanos() as u64;
            car_machine::tick_probe::end(0, elapsed, car_machine::tick_probe::cpu_ns().saturating_sub(cpu));
        }
        let last_tick = world.monotonic();''')
        # Keep the ordinary harness's final copy, rebasing and verification.
        tick = "car-harness/src/bench/tick.rs"
        replace(tick, "        let cpu = cpu_ns()?;", "        car_machine::tick_probe::start();\n        let cpu = cpu_ns()?;")
        replace(tick, "        cpu_samples.push(cpu_ns()?.saturating_sub(cpu));", '''        let elapsed_cpu = cpu_ns()?.saturating_sub(cpu);
        cpu_samples.push(elapsed_cpu);
        car_machine::tick_probe::end(found.records, *taken.last().unwrap(), elapsed_cpu);''')
        return originals
    except BaseException:
        restore(originals)
        raise


def restore(originals):
    for path, raw in originals.items():
        path.write_bytes(raw)


def fixture(source, destination, count, rebase):
    copy_fixture(source, destination)
    meta = destination / "fixture.json"
    found = json.loads(meta.read_text(encoding="utf-8"))
    threads = found["threads"][:count]
    found.update(records=count, waiting=count, threads=threads)
    meta.write_text(json.dumps(found), encoding="utf-8")
    for path in destination.rglob("*.sqlite"):
        with sqlite3.connect(path) as db:
            if path.name == "state.sqlite":
                db.execute("DELETE FROM events WHERE interruption_id IN (SELECT interruption_id FROM interruptions WHERE thread_id NOT IN (%s))" % ",".join("?" for _ in threads), threads)
                db.execute("DELETE FROM interruptions WHERE thread_id NOT IN (%s)" % ",".join("?" for _ in threads), threads)
            elif path.name == "state_5.sqlite":
                db.execute("DELETE FROM threads WHERE id NOT IN (%s)" % ",".join("?" for _ in threads), threads)
                if rebase:
                    for thread, old in db.execute("SELECT id,rollout_path FROM threads").fetchall():
                        db.execute("UPDATE threads SET rollout_path=? WHERE id=?", (str(destination / "codex-home/sessions" / Path(old).name), thread))
            elif path.name == "thread_history_1.sqlite":
                for table in ("thread_turns", "thread_items", "thread_history_projection_state"):
                    db.execute(f"DELETE FROM {table} WHERE thread_id NOT IN (%s)" % ",".join("?" for _ in threads), threads)
        db.close()
    for path in (destination / "codex-home/sessions").glob("*.jsonl"):
        if not any(thread in path.name for thread in threads):
            path.unlink()


def idle_dll(dll_path, fixtures, base):
    """Run the in-process watcher through the host ABI, without a UI or supervisor.

    The host accepts the launcher's run --supervised-child form, not run --poll.
    Seed the scratch store's poll_seconds directly. Call this in a child process
    because the DLL reads process-global home and guard variables.
    """
    base = base.resolve()
    if not base.is_relative_to(ROOT.resolve()):
        raise ValueError("idle scratch must be inside the worktree")
    base.mkdir()
    scratch = str(base)
    world = base / "world"
    fixture(fixtures / "records-10", world, 0, True)
    home = base / "home"
    image = home / "app/bin/CodexAutoResume.exe"
    image.parent.mkdir(parents=True)
    image.touch()
    (home / "runtime.json").write_text(json.dumps({"home": str(home)}), encoding="utf-8")
    config = home / "config"
    config.mkdir()
    shutil.copyfile(world / "state/state.sqlite", config / "state.sqlite")
    with sqlite3.connect(config / "state.sqlite") as db:
        db.execute("UPDATE settings SET poll_seconds=5")
    db.close()
    for name in ("USERPROFILE", "HOME", "LOCALAPPDATA", "APPDATA", "CAR_NO_REAL_REGISTRY", "CAR_NO_REAL_TOAST", "CODEX_AUTO_RESUME_DESKTOP"):
        os.environ[name] = str(base / name)
    for name in ("CODEX_AUTO_RESUME_HOME", "CODEX_AUTO_RESUME_RELAUNCHED", "CODEX_AUTO_RESUME_AFTER_STOP", "CAR_TICK_CACHE_RESOLVE"):
        os.environ.pop(name, None)
    for name in ("ENGINE", "POWER", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK", "IPC"):
        os.environ["CAR_NO_REAL_" + name] = "1"
    os.environ.update(CODEX_HOME=str(world / "codex-home"), TEMP=scratch, TMP=scratch,
                      CODEX_AUTO_RESUME_CODEX_EXE="D:/car-no-codex/codex.exe",
                      CAR_NO_POWER_ACTION="1", CAR_TICK_IDLE="1", LANG="en_US.UTF-8")
    dll = ctypes.CDLL(str(dll_path.resolve()))
    for fn in (dll.car_start, dll.car_post_action):
        fn.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
        fn.restype = ctypes.c_void_p
    dll.car_next_event.argtypes = [ctypes.c_uint32, ctypes.POINTER(ctypes.c_size_t)]
    dll.car_next_event.restype = ctypes.c_void_p
    dll.car_free.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    dll.car_free.restype = None
    dll.car_stop.argtypes = []
    dll.car_stop.restype = ctypes.c_int32

    def take(fn, *args):
        length = ctypes.c_size_t()
        reply = fn(*args, ctypes.byref(length))
        if reply:
            try:
                return json.loads(ctypes.string_at(reply, length.value))
            finally:
                dll.car_free(reply, length.value)
        return None

    def post(action):
        data = json.dumps({"action": action}).encode()
        return take(dll.car_post_action, data, len(data))

    def event(timeout=250):
        found = take(dll.car_next_event, timeout)
        kind = found.get("kind") if found else None
        if kind == "surfaces":
            post("tray_started")
        elif kind == "close":
            post("closed")
        return kind

    data = json.dumps({"argv": ["--home", str(home), "run", "--supervised-child"], "image": str(image)}).encode()
    answer = take(dll.car_start, data, len(data))
    print("HOST_START", answer, flush=True)
    if not answer or not answer.get("ok"):
        raise RuntimeError("host start refused")
    try:
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            kind = event()
            if kind == "snapshot":
                break
            if kind == "ended":
                raise RuntimeError("watcher ended before snapshot")
        else:
            raise RuntimeError("no snapshot within a minute")
        for _ in range(7):
            began, cpu = time.perf_counter_ns(), time.process_time_ns()
            while time.perf_counter_ns() - began < 5_000_000_000:
                if event() == "ended":
                    raise RuntimeError("watcher ended during idle interval")
            print("IDLE_INTERVAL", time.perf_counter_ns() - began, time.process_time_ns() - cpu, flush=True)
    finally:
        stopped = dll.car_stop()
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            if event() == "ended":
                print("HOST_STOP", stopped, flush=True)
                break
        else:
            raise RuntimeError("watcher did not return an ended event after stop")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("--sizes", default="10,100,1000")
    parser.add_argument("--samples", type=int, default=7)
    parser.add_argument("--warmup", type=int, default=2)
    parser.add_argument("--budget", type=float, default=3600)
    parser.add_argument("--wal", action="store_true", help="measure ticks with live Codex WAL writers")
    parser.add_argument("--stale-paths", action="store_true")
    parser.add_argument("--compare", action="store_true", help="also measure stale baseline paths")
    parser.add_argument("--experimental-cache", action="store_true", help="separate experimental resolve-cache build")
    parser.add_argument("--idle", action="store_true", help="also run the headless host ABI for 35 seconds at 5-second poll")
    parser.add_argument("--parse-spans", action="store_true", help="also time the classifier's distinct JSON reader")
    parser.add_argument("--log", type=Path, help="raw measurements, outside the instrumented sources")
    parser.add_argument("--idle-dll", type=Path, help="measure an already-built instrumented host DLL in this child")
    parser.add_argument("--idle-root", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.idle_dll:
        dll = args.idle_dll.resolve()
        if not dll.is_relative_to(TARGETS.resolve()) or dll.name != "car_core.dll":
            parser.error("--idle-dll must name the worktree's built car_core.dll")
        if args.idle_root:
            idle_dll(dll, args.fixtures, args.idle_root)
        else:
            # The DLL keeps a log handle until the child process exits. The
            # parent owns and removes its scratch directory after that exit.
            with tempfile.TemporaryDirectory(prefix="car-v0629-tick-idle-", dir=ROOT) as scratch:
                subprocess.run([os.sys.executable, "-X", "utf8", str(Path(__file__).resolve()), str(args.fixtures), "--idle-dll", str(dll), "--idle-root", str(Path(scratch) / "host")], cwd=ROOT, stdout=os.sys.stdout, stderr=os.sys.stderr, check=True, creationflags=NO_WINDOW)
        return
    if args.log is None:
        parser.error("--log is required when building and measuring ticks")
    if args.compare and args.stale_paths:
        parser.error("--compare already includes stale paths")
    if args.experimental_cache and (args.compare or args.stale_paths or args.idle):
        parser.error("experimental-cache must be measured separately on corrected ticks")
    target = TARGETS / ("tick-probe-cache" if args.experimental_cache else "tick-probe-count")
    from rustdiff.baseline_all import git_head, now_utc, read_load
    env = dict(os.environ, CARGO_TARGET_DIR=str(target),
               CODEX_AUTO_RESUME_CODEX_EXE="D:/car-no-codex/codex.exe")
    for name in ("CAR_TICK_IDLE", "CAR_TICK_CACHE_RESOLVE"):
        env.pop(name, None)
    for name in ("ENGINE", "POWER", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK", "IPC"):
        env["CAR_NO_REAL_" + name] = "1"
    originals = instrument(args.parse_spans, args.experimental_cache)
    try:
        subprocess.run(["cargo", "build", "--release", "--locked", "--offline", "-j", "3", "--manifest-path", str(CRATES.parent / "Cargo.toml"), "-p", "car-harness", "--bin", "car-harness"], cwd=ROOT, env=env, check=True, creationflags=NO_WINDOW)
        restore(originals)
        originals = {}
        with tempfile.TemporaryDirectory(prefix="car-v0629-tick-") as scratch:
            root = Path(scratch)
            for name in ("USERPROFILE", "HOME", "CODEX_HOME", "LOCALAPPDATA", "APPDATA", "CAR_NO_REAL_REGISTRY", "CAR_NO_REAL_TOAST", "CODEX_AUTO_RESUME_DESKTOP"):
                env[name] = str(root / name)
            env.update(TEMP=str(root), TMP=str(root))
            sizes = list(map(int, args.sizes.split(",")))
            modes = ["cache" if args.experimental_cache else "stale" if args.stale_paths else "corrected"]
            if args.compare:
                modes += ["stale"]
            exe = str(target / "release/car-harness.exe")
            with args.log.open("wb") as log:
                log.write(("META " + json.dumps({"base": git_head(), "taken_utc": now_utc(), "experimental_cache": args.experimental_cache, "wal": args.wal}) + "\n").encode())
                for mode in modes:
                    world = root / mode
                    for count in sizes:
                        folder = world / f"records-{count}"
                        fixture(args.fixtures / f"records-{max(10, count)}", folder, count, mode != "stale")
                    run_env = dict(env)
                    if mode == "cache":
                        run_env["CAR_TICK_CACHE_RESOLVE"] = "1"
                    print("CASE", mode, flush=True)
                    log.write(f"CASE {mode}\n".encode())
                    log.write(("LOAD " + json.dumps(read_load(f"{mode} before")) + "\n").encode())
                    log.flush()
                    result_path = world / "report.json"
                    command = [exe, "bench", "tick", "--fixtures", str(world), "--records", args.sizes, "--samples", str(args.samples), "--warmup", str(args.warmup), "--budget", str(args.budget), "--json", str(result_path)]
                    if args.wal:
                        command.append("--wal")
                    if mode == "stale":
                        command.append("--stale-path-control")
                    subprocess.run(command, cwd=ROOT, env=run_env, stdout=log, check=True, creationflags=NO_WINDOW)
                    result = json.loads(result_path.read_text(encoding="utf-8"))
                    for row in result["rows"]:
                        if row["waiting"] != row["records"] or row["backend_calls"]:
                            raise RuntimeError(f"probe waiting fixture verification failed: {row}")
                    log.write(("REPORT " + json.dumps(result) + "\n").encode())
                    log.write(("LOAD " + json.dumps(read_load(f"{mode} after")) + "\n").encode())
                if args.idle:
                    print("CASE host-idle", flush=True)
                    log.write(b"CASE host-idle\n")
                    log.flush()
                    dll = max((target / "release").rglob("car_core.dll"), key=lambda path: path.stat().st_mtime_ns)
                    subprocess.run([os.sys.executable, "-X", "utf8", str(Path(__file__).resolve()), str(args.fixtures), "--idle-dll", str(dll)], cwd=ROOT, env=env, stdout=log, check=True, creationflags=NO_WINDOW)
    finally:
        restore(originals)


if __name__ == "__main__":
    main()
