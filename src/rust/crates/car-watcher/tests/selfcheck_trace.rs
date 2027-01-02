//! Beyond the successful writes in diffs_watcher_loop.py, exercise refused writes
//! and the calls between attempts.
use car_machine::json::{self, Map, Value};
use car_policy::settings::{managed::Managed, os::Os};
use car_store::Store;
use car_watcher::{
    afterwork::{Activity, AfterWork},
    fail::{Fault, Res},
    health::{Health, OwnProcess},
    homes::{HeldLock, HomeBackend, HomeRun, Homes, HomesApp},
    plugnotices::PlugNotices,
    waking::{Sleeper, Waking},
    watchloop::{Adapter, Fired, Loop, RecoveryFacts, Reload, TickEngine, World, run},
};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
fn json(v: &Value) -> String {
    json::to_string(v, &json::Options::new().separators(",", ":")).unwrap()
}
fn refused() -> Fault {
    Fault::named("OSError", "busy")
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Blocked,
    OddWait,
    Legacy,
    Recent,
    Future,
    Triple,
    Both,
    Ordinary,
    FailedDefault,
    NoHome,
    Withdrawn,
    LockAppears,
    Retry,
    Backwards,
    Shutdown,
    Layout,
    Facts,
    Usage,
    Full,
    Error,
    Other,
    Given(Cells),
}
use Case::*;
/// What the world and the engine answer in one row of the table of odd cells (`odd`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cells {
    layout: &'static str,
    failures: &'static str,
    labels: &'static str,
    previous: &'static str,
    ended: Option<(&'static str, &'static str)>,
}
fn cell(text: &str) -> Res<Value> {
    if text == "refused" {
        return Err(refused());
    }
    Ok(car_machine::compat::loads(text).unwrap())
}
fn rows(text: &str) -> Res<Vec<Value>> {
    Ok(cell(text)?.into_array().unwrap())
}
#[derive(Clone)]
struct Trace {
    case: Case,
    calls: Rc<RefCell<Vec<String>>>,
}
impl Trace {
    fn add(&self, call: impl Into<String>) {
        self.calls.borrow_mut().push(call.into());
    }
}
struct Engine {
    trace: Trace,
    other: bool,
    tick: usize,
}
#[path = "selfcheck_trace/startup.rs"]
mod startup;
impl Activity for Engine {
    fn activity(&mut self, _: &[String]) -> Res<Value> {
        unreachable!()
    }
    fn follow_option(&self) -> Option<Value> {
        None
    }
}
impl TickEngine for Engine {
    fn agent_permission_withdrawn(&mut self) {
        self.trace.add("withdrawn");
    }
    fn tick(&mut self) -> Res<()> {
        self.tick += 1;
        self.trace
            .add(if self.other { "other.tick" } else { "tick" });
        Ok(())
    }
    fn watch_needed(&mut self) -> Res<bool> {
        self.trace
            .add(if self.other { "other.watch?" } else { "watch?" });
        Ok(false)
    }
    fn watch(&mut self) -> Res<()> {
        unreachable!()
    }
    fn last_usage(&mut self) -> Res<Option<(Value, Value)>> {
        self.trace.add("usage");
        if self.trace.case != Usage {
            return Ok(None);
        }
        if self.tick == 1 {
            return Err(refused());
        }
        Ok(Some((Value::Float(99990.),json::from_str(if self.tick==2 {
 r#"[{"bucket":"codex","window":"primary","window_minutes":300,"used_percent":12.5,"reset_at":103600}]"#
 }else{r#"[{"bucket":"codex","window":"primary","window_minutes":300,"used_percent":99,"reset_at":103600}]"#}).unwrap())))
    }
    fn detection_failed(&self) -> Option<bool> {
        self.trace.add("detection");
        Some(self.trace.case == Blocked)
    }
    fn handed_waits(&self) -> Map {
        self.trace
            .add(if self.other { "other.waits" } else { "waits" });
        Map::new()
    }
    fn apply_policy(&mut self, _: &Value, _: &Managed) {
        unreachable!()
    }
    fn set_retiring(&mut self, b: bool) {
        self.trace.add(format!("retiring={b}"))
    }
    fn latest_failures(&mut self, since: f64) -> Res<Vec<Value>> {
        self.trace.add(format!("failures({since:?})"));
        if let Given(cells) = self.trace.case {
            return rows(cells.failures);
        }
        Ok(vec![])
    }
    fn passed_over(&mut self, since: f64) -> Res<Vec<Value>> {
        if self.other {
            self.trace.add(format!("other.labels({since:?})"));
            if self.trace.case == Both {
                return Ok(vec![json::from_str(r#"{"reason":"other_kind","kind":"thread_source sunset","completed_at":100000}"#).unwrap()]);
            }
            return Err(refused());
        }
        self.trace.add(format!("labels({since:?})"));
        if let Given(cells) = self.trace.case {
            return rows(cells.labels);
        }
        if matches!(self.trace.case, Full | Error | Other | Both) {
            return Ok(vec![json::from_str(r#"{"reason":"other_kind","kind":"thread_source sunrise","completed_at":99999}"#).unwrap()]);
        }
        Ok(vec![])
    }
}
struct Local;
impl OwnProcess for Local {
    fn memory(&self) -> Option<(u64, u64)> {
        None
    }
    fn sign_in(&self) -> Option<String> {
        None
    }
    fn booted_at(&self) -> Option<f64> {
        None
    }
}
impl HeldLock for Local {
    fn identity(&self) -> Option<String> {
        None
    }
    fn held(&self) -> bool {
        true
    }
    fn exit(&mut self) {}
}
impl HomeBackend for Local {
    fn app_identity(&mut self) -> Res<Value> {
        Ok(Value::Null)
    }
}
impl Os for Local {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
    fn is_junction(&self, _: &Path) -> bool {
        false
    }
    fn normcase(&self, p: &[u16]) -> Vec<u16> {
        p.to_vec()
    }
    fn abspath(&self, p: &[u16]) -> Vec<u16> {
        p.to_vec()
    }
    fn resolve(&self, p: &[u16]) -> Result<Vec<u16>, &'static str> {
        Ok(p.to_vec())
    }
}
struct Script {
    trace: Trace,
    dir: PathBuf,
    steps: &'static [f64],
    index: usize,
    memory: PlugNotices,
}
impl Drop for Script {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).unwrap()
    }
}
impl HomesApp for Script {
    fn values(&self) -> Value {
        let mut m = car_policy::settings::defaults();
        if self.trace.case == Withdrawn {
            m.insert(
                "allow_agent_created_threads".into(),
                Value::Bool(self.index != 1),
            );
        }
        m.insert("notify_needs_you".into(), Value::Bool(true));
        if matches!(self.trace.case, Other | Both | FailedDefault | NoHome) {
            m.insert(
                "codex_homes".into(),
                json::from_str(r#"[{"path":"D:\\other","alias":"Other"}]"#).unwrap(),
            );
        }
        if self.trace.case == NoHome {
            startup::settings(&mut m, &self.dir);
        }
        Value::Object(m)
    }
    fn info(&self, line: &str) {
        self.trace.add(format!("log({line})"))
    }
    fn record_failure(&self, label: &str, f: &Fault) {
        self.trace.add(format!("error({label}, {f})"))
    }
    fn now(&mut self) -> f64 {
        self.steps[self.index]
    }
    fn monotonic(&mut self) -> f64 {
        self.index as f64 * 60.
    }
    fn path_os(&self) -> Arc<dyn Os + Send + Sync> {
        Arc::new(Local)
    }
    fn default_codex_exe(&mut self) -> Option<String> {
        if self.trace.case == NoHome {
            return Some("no-codex.exe".into());
        }
        if self.trace.case == FailedDefault {
            self.trace.add("discover");
        }
        None
    }
    fn default_app_identity(&mut self) -> Res<Value> {
        Ok(Value::Null)
    }
    fn default_lock_identity(&self) -> Option<String> {
        None
    }
    fn codex_home(&self) -> String {
        if self.trace.case == LockAppears {
            return self.dir.to_string_lossy().into_owned();
        }
        r"D:\main".into()
    }
    fn extra_home_lock(&mut self, _: &str) -> Result<Box<dyn HeldLock>, Adapter> {
        assert_eq!(self.trace.case, NoHome);
        self.trace.add("lock_busy");
        Err(Adapter("home_lock_busy".into()))
    }
    fn home_backend(&mut self, _: &str, _: &str) -> Res<Box<dyn HomeBackend>> {
        unreachable!()
    }
    fn home_engine(
        &mut self,
        _: &Rc<Store>,
        _: &str,
        _: &str,
        _: &str,
        _: Rc<RefCell<Box<dyn HeldLock>>>,
    ) -> Res<Box<dyn TickEngine>> {
        unreachable!()
    }
}
impl World for Script {
    fn enter_mutex(&mut self) -> Result<bool, Adapter> {
        self.trace.add("+mutex");
        Ok(false)
    }
    fn exit_mutex(&mut self) {
        self.trace.add("-mutex")
    }
    fn enter_stop(&mut self) -> Result<(), Adapter> {
        self.trace.add("+stop");
        Ok(())
    }
    fn exit_stop(&mut self) {
        self.trace.add("-stop")
    }
    fn enter_wake(&mut self) -> Result<(), Adapter> {
        self.trace.add("+wake");
        Ok(())
    }
    fn exit_wake(&mut self) {
        self.trace.add("-wake")
    }
    fn enter_home_lock(&mut self) -> Result<(), Adapter> {
        self.trace.add("+lock");
        Ok(())
    }
    fn settle_interrupted(&mut self) {
        self.trace.add("settle")
    }
    fn exit_home_lock(&mut self) {
        self.trace.add("-lock")
    }
    fn wait_for(&mut self, wake: bool, s: f64) -> Fired {
        self.trace.add(format!("wait({wake},{s:?})"));
        if self.index + 1 == self.steps.len() {
            return Fired::Stop;
        }
        self.index += 1;
        Fired::Timeout
    }
    fn sleep(&mut self, _: f64) {
        unreachable!()
    }
    fn pid(&self) -> u32 {
        42
    }
    fn session_id(&mut self) -> String {
        "0123456789ab".into()
    }
    fn clock_text(&self, seconds: f64) -> String {
        format!("{seconds:?}")
    }
    fn how_it_ended(
        &self,
        status: Option<&Map>,
        sign_in: Option<&str>,
        booted_at: Option<f64>,
    ) -> (Value, Value) {
        match self.trace.case {
            Given(Cells {
                ended: Some((how, when)),
                ..
            }) => (cell(how).unwrap(), cell(when).unwrap()),
            _ => car_control::status::how_it_ended(status, Some(false), sign_in, booted_at),
        }
    }
    fn version(&self) -> String {
        "1.2.3".into()
    }
    fn state_dir(&self) -> String {
        "scratch".into()
    }
    fn edition_badge(&self) -> Option<String> {
        None
    }
    fn open_store(&mut self) -> Res<(Rc<Store>, Option<i64>)> {
        self.trace.add("open");
        Ok((
            Rc::new(Store::open(&self.dir, Arc::new(car_watcher::app::Probe))?),
            None,
        ))
    }
    fn engine_moved(&mut self) -> bool {
        self.trace.add("moved?");
        false
    }
    fn engine(&mut self, _: &Rc<Store>) -> Res<Box<dyn TickEngine>> {
        self.trace.add("build");
        if matches!(self.trace.case, FailedDefault | LockAppears)
            || (self.trace.case == Withdrawn && self.index < 3)
            || (self.trace.case == NoHome && self.index == 0)
        {
            return Err(refused());
        }
        Ok(Box::new(Engine {
            trace: self.trace.clone(),
            other: false,
            tick: 0,
        }))
    }
    fn compatibility_tick(&mut self) {
        if self.trace.case == FailedDefault
            && !self.trace.calls.borrow().iter().any(|s| s == "discover")
        {
            self.trace.add("compat-unknown");
        } else {
            self.trace.add("compat");
        }
    }
    fn refresh_settings(&mut self, _: Option<Reload<'_>>) {
        self.trace.add("refresh")
    }
    fn refresh_built(&mut self, r: Reload<'_>) {
        self.trace.add("built");
        if matches!(self.trace.case, Other | Both) {
            let (key, (path, alias)) = Homes::configured(self).pop().unwrap();
            r.homes.unwrap().runs.push(HomeRun {
                key,
                path,
                alias,
                lock: Rc::new(RefCell::new(Box::new(Local))),
                backend: Box::new(Local),
                engine: Box::new(Engine {
                    trace: self.trace.clone(),
                    other: true,
                    tick: 0,
                }),
                retiring: false,
                other_home: false,
                asked_at: 0.,
            });
        }
    }
    fn engine_state(&self) -> String {
        "verified".into()
    }
    fn managed(&self) -> Managed {
        Managed::default()
    }
    fn settings_good(&self) -> bool {
        true
    }
    fn failure_baseline(&mut self) {
        self.trace.add("baseline")
    }
    fn sweep_set_aside(&mut self) -> Res<()> {
        self.trace.add("sweep");
        Ok(())
    }
    fn new_health(&mut self) -> Res<Health> {
        Ok(Health::new(
            &self.dir.join("status.json").to_string_lossy(),
            "1.2.3",
            Box::new(Local),
            Box::new(|| 100000.),
        ))
    }
    fn new_waking(&mut self) -> Option<Waking> {
        (self.trace.case == NoHome).then(startup::waking)
    }
    // Keep the power service disconnected, as in the loop comparison.
    fn new_afterwork(&mut self) -> Res<AfterWork> {
        Err(refused())
    }
    fn watcher_notice(&self, event: &str, m: Map, last: bool) -> Res<()> {
        self.trace.add(format!(
            "notice({event},{},{last})",
            json(&Value::Object(m))
        ));
        Ok(())
    }
    fn queue_warning(&self, event: &str, m: Map) -> Res<bool> {
        self.trace
            .add(format!("queue({event},{})", json(&Value::Object(m))));
        match (self.trace.case, self.index) {
            (Full, 0) => Ok(false),
            (Error, 0) => Err(refused()),
            _ => Ok(true),
        }
    }
    fn start_tray(&mut self) -> bool {
        false
    }
    fn update_tray(&mut self, _: &Store, _: bool) {
        unreachable!()
    }
    fn edition_surface(&mut self, store: &Store) {
        let row = store.watcher_status().unwrap().unwrap();
        self.trace
            .add(format!("surface({})", json(row.get("usage").unwrap())))
    }
    fn stop_tray(&mut self) {
        unreachable!()
    }
    fn os(&self) -> Arc<dyn Os + Send + Sync> {
        Arc::new(Local)
    }
    fn log_clock(&self) -> &dyn car_config::logbook::Clock {
        unreachable!()
    }
    fn unmatched(&self) -> Option<&'static str> {
        if self.trace.case == OddWait {
            panic!("wait unavailable");
        }
        None
    }
    fn app_runs(&mut self) -> Option<bool> {
        if self.trace.case == LockAppears {
            if self.index == 2 {
                std::fs::create_dir_all(self.dir.join("thread-writer-locks")).unwrap();
            }
            return Some(false);
        }
        if matches!(self.trace.case, FailedDefault | Withdrawn | NoHome) {
            return Some(false);
        }
        assert_eq!(self.trace.case, Blocked);
        Some(true)
    }
    fn recovery_facts(&mut self, _: &Store, _: &mut dyn TickEngine) -> Res<RecoveryFacts> {
        self.trace.add("facts");
        if self.trace.case == Facts && self.index == 0 {
            return Err(refused());
        }
        Ok((Some(true), Default::default()))
    }
    fn layout(&mut self) -> Res<Value> {
        self.trace.add("layout");
        match (self.trace.case,self.index){
 (Given(cells),_)=>cell(cells.layout),
 (Layout,0)=>Err(refused()),
 (Layout,1)=>Ok(json::from_str(r#"{"layout":{"mains":1.0,"helpers":true},"catalogued":false,"app_version":"2.3.4"}"#).unwrap()),
 (Layout,_)=>Ok(json::from_str(r#"{"layout":{"mains":1},"catalogued":false,"app_version":"2.3.4"}"#).unwrap()),
 _=>Ok(Value::Null)}
    }
    fn warning_memory(&mut self) -> Option<&mut PlugNotices> {
        Some(&mut self.memory)
    }
    fn previous_check(&self) -> Option<Value> {
        self.trace.add("previous");
        let raw = match self.trace.case {
            Given(cells) if !cells.previous.is_empty() => cells.previous,
            OddWait => {
                r#"{"format":"codex-auto-resume/selfcheck/1","all_wait":[false,{"z":null,"a":-0.0}]}"#
            }
            Legacy => &NOTE[6..NOTE.len() - 1],
            Recent => {
                r#"{"format":"codex-auto-resume/selfcheck/1","started_at":123,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null,"unknown_label":{"kind":"originator","word":"old","count":1},"all_wait":{"told":["0123456789abcdef0123456789abcdef"],"success":123.0}}"#
            }
            Future => {
                r#"{"format":"codex-auto-resume/selfcheck/1","started_at":123,"extra":true,"warning_receipts":[0,"0123456789abcdef"],"all_wait":{"told":false,"success":[]}}"#
            }
            _ => return None,
        };
        Some(json::from_str(raw).unwrap())
    }
    fn write_self_check(&mut self, note: &Value) -> Res<()> {
        self.trace.add(format!("write({})", json(note)));
        if (self.index == 0 && matches!(self.trace.case, Retry | Backwards | Shutdown))
            || (self.trace.case == Triple && self.index < 3)
        {
            return Err(refused());
        }
        Ok(())
    }
}
fn observe(case: Case, steps: &'static [f64]) -> String {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("note-{}-{made}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let trace = Trace {
        case,
        calls: Default::default(),
    };
    let mut world = Script {
        trace: trace.clone(),
        dir,
        steps,
        index: 0,
        memory: PlugNotices::new(),
    };
    let mut state = Loop::new();
    assert_eq!(run(&mut world, &mut state, false, Some(60)), 0);
    assert_eq!(state.blocked(), case == Blocked);
    trace.calls.borrow().join(" ")
}
#[path = "selfcheck_trace/open.rs"]
mod open;
#[path = "selfcheck_trace/withdrawal.rs"]
mod withdrawal;
const START: &str = "+mutex +stop +wake +lock settle log(watcher started (pid 42, state scratch)) open baseline sweep \
 error(the power action, OSError: busy) build compat built log(auto-resume is disabled (kill switch active; no submissions)) tick";
const END: &str = "log(watcher stopped) -lock -wake -stop -mutex";
const STOP: &str = "log(stop requested; watcher exiting)";
const FIRST: &str = "usage detection facts failures(13600.0) labels(13600.0) layout";
const NEXT: &str = "moved? refresh compat tick usage detection";
const MINUTE: &str = "facts failures(13660.0) labels(13660.0) layout waits";
const LATER: &str = "facts failures(13720.0) labels(13720.0) layout waits";
const WAIT: &str = "baseline surface(null) watch? wait(true,60.0)";
const NOTE: &str = r#"write({"format":"codex-auto-resume/selfcheck/1","started_at":100000.0,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null})"#;
const FAILED: &str = "error(writing the self-check, OSError: busy)";
const LABEL: &str = r#"queue(unknown_label,{"kind":"thread_source","word":"sunrise","count":1,"engine":null,"pointer":false})"#;
const UNDELIVERED: &str = r#"write({"format":"codex-auto-resume/selfcheck/1","started_at":100000.0,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null,"unknown_label":{"kind":"thread_source","word":"sunrise","count":1,"engine":null,"pointer":false}})"#;
const ACCEPTED: &str = r#"write({"format":"codex-auto-resume/selfcheck/1","started_at":100000.0,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null,"unknown_label":{"kind":"thread_source","word":"sunrise","count":1,"engine":null,"pointer":false},"warning_receipts":["5be85a88fc409070"]})"#;
const READING: &str = r#"baseline surface({"read_at":99990.0,"windows":[{"bucket":"codex","window":"primary","used_percent":12.5,"window_minutes":300,"reset_at":103600}]}) watch? wait(true,60.0)"#;
const TIMES: &[f64] = &[100000., 100060., 100120.];
#[test]
fn writes_and_retries() {
    for (case, times, expected) in [
        (
            Ordinary,
            TIMES,
            format!(
                "{FIRST} previous waits {NOTE} {WAIT} {NEXT} {MINUTE} {WAIT} {NEXT} {LATER} {WAIT} {STOP}"
            ),
        ),
        (
            Retry,
            &[100000., 100059., 100060., 100120.],
            format!(
                "{FIRST} previous waits {NOTE} {FAILED} {WAIT} {NEXT} layout waits {WAIT} {NEXT} {MINUTE} {NOTE} {WAIT} {NEXT} {LATER} {WAIT} {STOP}"
            ),
        ),
        (
            Backwards,
            &[100000., 99999.],
            format!(
                "{FIRST} previous waits {NOTE} {FAILED} {WAIT} {NEXT} facts failures(13599.0) labels(13599.0) layout waits {NOTE} {WAIT} {STOP}"
            ),
        ),
        (
            Shutdown,
            &[100000., 100001.],
            format!(
                "{FIRST} previous waits {NOTE} {FAILED} {WAIT} {NEXT} layout waits {WAIT} {STOP} {NOTE}"
            ),
        ),
    ] {
        assert_eq!(
            observe(case, times),
            format!("{START} {expected} {END}"),
            "{case:?}"
        );
    }
}
#[test]
fn guarded_reads() {
    let untested = r#"write({"format":"codex-auto-resume/selfcheck/1","started_at":100000.0,"blocked":null,"unknown_error":null,"layout_untested":"2.3.4","updated_from":null})"#;
    for (case, expected) in [
        (
            Facts,
            format!(
                "usage detection facts error(the self-check, OSError: busy) layout previous waits {NOTE} {WAIT} {NEXT} {MINUTE} {WAIT} {NEXT} {LATER} {WAIT}"
            ),
        ),
        (
            Layout,
            format!(
                "{FIRST} error(the self-check, OSError: busy) previous waits {NOTE} {WAIT} {NEXT} {MINUTE} {WAIT} {NEXT} {LATER} {untested} {WAIT}"
            ),
        ),
        (
            Usage,
            format!(
                "{FIRST} previous waits {NOTE} {WAIT} {NEXT} {MINUTE} {READING} {NEXT} {LATER} {READING}"
            ),
        ),
    ] {
        assert_eq!(
            observe(case, TIMES),
            format!("{START} {expected} {STOP} {END}"),
            "{case:?}"
        );
    }
}
#[test]
fn only_queue_admission_gets_a_receipt() {
    for (case, refusal) in [
        (Full, ""),
        (Error, " error(the unknown-label notice, OSError: busy)"),
    ] {
        let expected = format!(
            "{START} {FIRST} previous {LABEL}{refusal} waits {UNDELIVERED} {WAIT} \
 {NEXT} facts failures(13660.0) labels(13660.0) layout {LABEL} waits {ACCEPTED} {WAIT} \
 {NEXT} {LATER} {WAIT} {STOP} {END}"
        );
        assert_eq!(observe(case, TIMES), expected, "{case:?}");
    }
}
#[test]
fn a_failed_second_home_read_preserves_the_main_sample() {
    let expected = format!(
        "{START} retiring=false other.tick usage detection facts failures(13600.0) labels(13600.0) \
 other.labels(13600.0) layout previous {LABEL} waits other.waits {ACCEPTED} baseline surface(null) watch? other.watch? wait(true,60.0) {STOP} {END}"
    );
    assert_eq!(observe(Other, &[100000.]), expected);
}
#[path = "selfcheck_trace/compatibility.rs"]
mod compatibility;
#[path = "selfcheck_trace/odd.rs"]
mod odd;
#[path = "support/written.rs"]
mod written;
