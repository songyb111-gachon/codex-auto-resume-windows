//! The stand-in for Codex and one watcher over the real stores, for the tests of the Cloud steps at the tick.
pub use std::path::{Path, PathBuf};
pub use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
pub use std::sync::mpsc::{Receiver, Sender, channel};
pub use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

pub use car_adv::capabilities::Code;
pub use car_adv::engine::cloud::{CloudContinue, Codex, Hands, Listed, Message};
pub use car_adv::plug::AdvancedPlug;
pub use car_adv::runtime::{Options, Shared};
pub use car_adv_codex::codex::cloud_exec::{Answer, Refusal, Seen};
pub use car_adv_machine::vocabulary::{AutoResult, Measurement, OptionKey, Verdict};
pub use car_adv_policy::cloud::{ID, Scope, definition};
pub use car_adv_policy::cloud_time::{Look, Owner, Shown};
pub use car_adv_policy::measured::Table;
pub use car_adv_policy::registry::{CapabilityDef, Registry};
pub use car_adv_policy::seam::{Edges, Unavailable};
pub use car_adv_policy::statement::Catalogs;
pub use car_adv_store::state::AdvancedState;
pub use car_adv_store::state::arming::Move;
pub use car_adv_store::state::cloud::{Recovery, Stage};
pub use car_codex::transport::LaunchScope;
pub use car_machine::domain::record::Record;
pub use car_machine::domain::states::RecordState;
pub use car_machine::json::Value;
pub use car_policy::plug::{Errand, HookFailed, Plug, Point, Read, View};
pub use car_store::Store;

pub const AT: i64 = 1_800_000_000;
pub const CLOSES: i64 = AT + 300;
pub const STOPS: i64 = AT + 420;
pub const OPENS: i64 = AT + 2400;
pub const END: i64 = OPENS + 900;
pub const THREAD: &str = "11111111-1111-4111-8111-111111111111";
pub const DONE: [&str; 8] = [
    "limit_seen",
    "reset_known",
    "checking",
    "claimed",
    "launching",
    "sent",
    "seen_answered",
    "done",
];

#[derive(Debug)]
pub struct Links;

impl car_config::Links for Links {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

pub struct Fixed;

impl car_adv_store::state::seam::Tokens for Fixed {
    fn hex(&self, n: usize) -> String {
        "0".repeat(2 * n)
    }
}

pub struct NoEdges;

impl Edges for NoEdges {
    fn default_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn default_live_view(&self) -> Result<Value, Unavailable> {
        Err(Unavailable)
    }
    fn table_for(&self, _: Option<&str>) -> Result<Table, Unavailable> {
        Ok(Table::new())
    }
    fn checked_for(
        &self,
        _: Option<&str>,
    ) -> Result<std::collections::BTreeMap<Measurement, AutoResult>, Unavailable> {
        Ok(Default::default())
    }
    fn sending_points(&self) -> Vec<Point> {
        Vec::new()
    }
    fn hook_follow(&self, _: bool) {}
    fn power_tasks_follow(&self, _: bool) {}
    fn account_forget(&self) {}
    fn usage_touched(&self, _: OptionKey) -> Vec<i64> {
        Vec::new()
    }
    fn usage_order_problem(
        &self,
        _: &std::collections::BTreeMap<String, std::collections::BTreeMap<OptionKey, i64>>,
        _: &[i64],
    ) -> (Option<String>, Option<String>) {
        (None, None)
    }
    fn usage_previews(&self, _: f64) -> Vec<(i64, Option<String>)> {
        Vec::new()
    }
    fn wording_problem(&self, _: &Value) -> Option<String> {
        None
    }
    fn wording_limit(&self) -> i64 {
        0
    }
    fn wording_placeholders(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct Nothing;

impl View for Nothing {
    fn read_records(&self, _: &[RecordState]) -> Read<Vec<Record>> {
        Ok(Vec::new())
    }
}

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(label: &str) -> Self {
        let name = format!("car-cloud-plug-{label}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Folder(path)
    }
    pub fn paths(&self) -> car_config::Paths {
        let home = self.0.to_str().unwrap();
        let os = car_config::Os::here(false, Arc::new(Links));
        car_config::Paths::new(Some(home), home, &|_| None, os).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

/// Where the test steps in. A place comes at the start of what it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Usage,
    List,
    /// The search for the one conversation. The first look at it is the list.
    LookAgain,
    /// The tick's own question before the claim.
    Claim,
    Launch,
    /// The program is up and core's guard is asked for.
    Guard,
    Admitted,
    Answering,
}
pub use Place::*;

pub const PLACES: [Place; 8] = [
    Usage, List, LookAgain, Claim, Launch, Guard, Admitted, Answering,
];

#[derive(Default)]
pub struct Sim {
    pub calls: Vec<&'static str>,
    pub looks: usize,
    pub messages: usize,
    /// Whether the last message ended with the marker.
    pub marked: Option<bool>,
    /// The switch goes off there, at this many calls of it from now.
    pub off: Option<(Place, usize)>,
    /// The sender waits there until the test lets it go.
    pub hold: Option<(Place, Sender<()>, Receiver<()>)>,
    /// The sender ends like this after its message.
    pub ends: Option<Answer>,
    /// Its watcher has ended, and it with it.
    pub dead: bool,
}

/// Codex as this capability sees it. Its clock is the runtime's.
pub struct Stand {
    pub clock: Arc<AtomicI64>,
    pub sim: Mutex<Sim>,
    pub woken: AtomicBool,
    pub shared: OnceLock<Weak<Shared>>,
}

impl Stand {
    pub fn sim(&self) -> MutexGuard<'_, Sim> {
        self.sim.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn at(&self, place: Place) {
        let mut sim = self.sim();
        if let Some((there, left)) = &mut sim.off
            && *there == place
        {
            if *left > 0 {
                *left -= 1;
            } else {
                sim.off = None;
                let shared = self.shared.get().and_then(Weak::upgrade).unwrap();
                drop(sim);
                let state = shared.enter(|runtime| Arc::clone(&runtime.state));
                switch(&state, "off", self.clock.load(SeqCst));
                sim = self.sim();
            }
        }
        if sim.hold.as_ref().is_some_and(|hold| hold.0 == place) {
            let (_, reached, on) = sim.hold.take().unwrap();
            drop(sim);
            reached.send(()).unwrap();
            let _ = on.recv();
        }
    }

    /// `seconds` of work, and what it began at.
    pub fn takes(&self, seconds: i64) -> i64 {
        self.clock.fetch_add(seconds, SeqCst)
    }

    pub fn row<'a>(&self, owner: &'a Owner, now: i64) -> Look<'a> {
        let updated = if now < STOPS { AT - 40 } else { STOPS };
        let age = now - updated;
        Look {
            owner,
            thread: THREAD,
            updated: Shown {
                printed: Some(updated),
                age: Some((age / 60 * 60, (age / 60 + 1) * 60)),
            },
            witness: None,
            running: None,
            at: now,
        }
    }
}

pub struct Stood(Arc<Stand>);

impl Hands for Stood {
    fn stands(&self) -> bool {
        true
    }

    fn home(&self) -> Option<String> {
        Some("home".into())
    }

    fn usage(&self) -> Option<(Value, Value)> {
        self.0.sim().calls.push("usage");
        self.0.at(Usage);
        self.0.takes(2);
        let now = self.0.clock.load(SeqCst);
        let closed = (CLOSES..OPENS).contains(&now);
        let (used, kind) = if closed {
            (100, r#""rate_limit_reached""#)
        } else {
            (96, "null")
        };
        let usage = format!(
            r#"{{"accountId":"workspace","ordinaryUsageAllowed":{},"rateLimits":{{"limitId":"codex",
                "primary":{{"usedPercent":{used},"windowDurationMins":10080,"resetsAt":{OPENS}}},"secondary":null,
                "credits":{{"hasCredits":false,"unlimited":false,"balance":"0"}},"spendControlReached":false,
                "rateLimitReachedType":{kind}}}}}"#,
            !closed
        );
        let account = r#"{"account":{"type":"chatgpt"},"userId":"viewer",
            "workspaceRouting":{"chatgptAccountId":"workspace"}}"#;
        let read = |text: &str| car_machine::compat::loads(text).unwrap();
        Some((read(account), read(&usage)))
    }

    fn list(
        &self,
        owner: &Owner,
        stopped: &dyn Fn() -> bool,
        take: &mut dyn FnMut(bool, Listed<'_>),
    ) {
        assert!(!stopped());
        self.0.sim().calls.push("list");
        self.0.at(List);
        let now = self.0.takes(12);
        take(true, &[(THREAD, Some(self.0.row(owner, now)))]);
    }

    fn look(
        &self,
        owner: &Owner,
        thread: &str,
        _: &dyn Fn() -> bool,
        take: &mut dyn FnMut(Option<&Look<'_>>),
    ) {
        assert_eq!(thread, THREAD);
        {
            let mut sim = self.0.sim();
            sim.calls.push("look");
            sim.looks += 1;
        }
        self.0.at(LookAgain);
        let now = self.0.takes(10);
        take(Some(&self.0.row(owner, now)));
    }

    fn send(
        &self,
        Message { row, marked, .. }: Message,
        armed: &dyn Fn() -> bool,
        guard: &mut LaunchScope<'_>,
        stopped: &dyn Fn() -> bool,
        seen: &mut dyn FnMut(Seen),
    ) -> Answer {
        assert_eq!((row.thread.as_str(), row.state), (THREAD, Stage::Claimed));
        self.0.sim().calls.push("send");
        self.0.sim().marked = Some(marked);
        self.0.at(Launch);
        self.0.takes(1);
        self.0.at(Guard);
        if self.0.sim().dead {
            return Answer::Unknown;
        }
        let mut held = Some(Refusal::NotPermitted);
        let _ = guard(&mut |permitted| {
            if permitted && !stopped() {
                held = (!armed()).then_some(Refusal::TurnedOff);
            }
            if held.is_none() {
                self.0.sim().messages += 1;
            }
        });
        if let Some(refusal) = held {
            return Answer::Refused(refusal);
        }
        self.0.takes(3);
        self.0.at(Admitted);
        seen(Seen::Admitted);
        self.0.at(Answering);
        seen(Seen::Answering);
        self.0.takes(20);
        let sim = self.0.sim();
        if sim.dead {
            return Answer::Unknown;
        }
        sim.ends.unwrap_or(Answer::Admitted { finished: true })
    }

    fn wake(&self) {
        self.0.woken.store(true, SeqCst);
    }
}

pub fn switch(state: &AdvancedState, to: &str, at: i64) {
    switch_of(state, &definition(), to, at);
}

pub fn switch_of(state: &AdvancedState, of: &CapabilityDef, to: &str, at: i64) {
    let how = Move {
        actor: "dashboard".into(),
        revision: of.revision.into(),
        at: at.into(),
        engine_version: "2.0.0".into(),
        ..Default::default()
    };
    assert!(
        state
            .move_capability(&of.id.as_str().into(), &to.into(), &how)
            .unwrap()
            .0
    );
}

/// Another capability that is on beside this one.
#[derive(Clone)]
pub struct Beside(pub CapabilityDef, pub Made);
pub type Made = Arc<dyn Fn(&car_config::Paths) -> Box<dyn Code> + Send + Sync>;

/// One watcher: its runtime, core's store and Codex.
pub struct Watcher {
    // Closed before the folder goes.
    pub shared: Arc<Shared>,
    pub stand: Arc<Stand>,
    pub store: Store,
    /// Core keeps every message back: quiet hours, or the policy of an administrator.
    pub kept_back: AtomicBool,
    pub resting: Arc<OnceLock<Box<dyn Fn() -> bool + Send + Sync>>>,
}

pub fn options(
    clock: &Arc<AtomicI64>,
    of: Vec<CapabilityDef>,
    maker: impl Fn(&str, &car_config::Paths) -> Box<dyn Code> + Send + Sync + 'static,
) -> Options {
    let clock = Arc::clone(clock);
    let able = of
        .iter()
        .filter_map(|definition| definition.compat.as_ref());
    let able: Vec<_> = able
        .map(|name| format!(r#""{name}":{{"state":"COMPATIBLE"}}"#))
        .collect();
    let view = format!(
        r#"{{"engine":{{"found":true,"version":"2.0.0"}},"capabilities":{{{}}}}}"#,
        able.join(",")
    );
    Options {
        registry: Arc::new(Registry::new(of).unwrap()),
        clock: Arc::new(move || clock.load(SeqCst) as f64),
        policy: Arc::new(|| Ok(car_adv_policy::policy::none())),
        view: Some(Arc::new(move || {
            Ok(car_machine::compat::loads(&view).unwrap())
        })),
        measured: Some(Arc::new(|| {
            let passed = |each: &Measurement| (*each, (Verdict::Pass, "2.0.0".to_owned()));
            Ok(Measurement::ALL.iter().map(passed).collect())
        })),
        live: None,
        catalogs: Catalogs::new(String::new(), Box::new(|| "en".to_owned())),
        edges: Box::new(NoEdges),
        maker: Arc::new(move |of, paths| Some(maker(&of.id, paths))),
        tokens: Arc::new(Fixed),
        log: None,
        auto_check: None,
    }
}

pub fn tick(shared: &Shared, store: &Store, mut asked: impl FnMut()) {
    tick_held(shared, store, false, &mut asked);
}

fn tick_held(shared: &Shared, store: &Store, held: bool, asked: &mut dyn FnMut()) {
    let errand = shared.enter(|runtime| runtime.tick(&Nothing)).unwrap();
    if let Some(errand) = errand {
        let mut guards = 0;
        errand
            .run(&Nothing, &mut |body| {
                asked();
                // As core gives them out.
                guards += 1;
                if guards > car_policy::plug::hands::ERRAND_GUARDS {
                    return Ok(body(false));
                }
                let told = &mut || Ok(held);
                store.errand_guard(Some(told), body).map_err(|_| HookFailed)
            })
            .unwrap();
    }
}

impl Watcher {
    pub fn new(folder: &Folder, at: i64) -> Self {
        Self::beside(folder, at, &[])
    }

    /// With `others` in the registry, off as well.
    pub fn beside(folder: &Folder, at: i64, others: &[Beside]) -> Self {
        let clock = Arc::new(AtomicI64::new(at));
        let stand = Arc::new(Stand {
            clock: Arc::clone(&clock),
            sim: Mutex::default(),
            woken: AtomicBool::new(false),
            shared: OnceLock::new(),
        });
        let resting = Arc::new(OnceLock::new());
        let (codex, told) = (Arc::clone(&stand), Arc::clone(&resting));
        let mut of: Vec<_> = others.iter().map(|other| other.0.clone()).collect();
        of.push(definition());
        let others = others.to_vec();
        let made = options(&clock, of, move |id, paths| {
            if let Some(other) = others.iter().find(|other| other.0.id == id) {
                return (other.1)(paths);
            }
            let code = CloudContinue::new(paths, Box::new(Stood(Arc::clone(&codex))));
            assert!(told.set(Box::new(code.resting()) as _).is_ok());
            Box::new(code)
        });
        let shared = Shared::new(folder.paths(), made);
        stand.shared.set(Arc::downgrade(&shared)).unwrap();
        let folder = PathBuf::from(folder.paths().state_dir);
        let store = Store::open(&folder, Arc::new(car_watcher::app::Probe)).unwrap();
        store.set_enabled(true, AT as f64).unwrap();
        Watcher {
            shared,
            stand,
            store,
            kept_back: AtomicBool::new(false),
            resting,
        }
    }

    pub fn armed(folder: &Folder) -> Self {
        let watcher = Self::new(folder, AT);
        switch(&watcher.state(), "armed", AT - 60);
        watcher
    }

    pub fn state(&self) -> Arc<AdvancedState> {
        self.shared.enter(|runtime| Arc::clone(&runtime.state))
    }

    pub fn now(&self) -> i64 {
        self.stand.clock.load(SeqCst)
    }

    pub fn tick(&self) {
        let first = std::cell::Cell::new(true);
        let held = self.kept_back.load(SeqCst);
        tick_held(&self.shared, &self.store, held, &mut || {
            // The first question of a tick after the search is the claim's.
            if first.replace(false) && self.stand.sim().looks >= 1 {
                self.stand.at(Claim);
            }
        });
    }

    /// Every thread of the capability has ended.
    pub fn rest(&self) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !self.resting.get().is_none_or(|resting| resting()) {
            assert!(std::time::Instant::now() < end, "it does not come to rest");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    pub fn run(&self, until: i64) {
        self.run_by(30, until);
    }

    pub fn run_by(&self, step: i64, until: i64) {
        while self.now() < until {
            self.tick();
            self.rest();
            if !self.stand.woken.swap(false, SeqCst) {
                self.stand.takes(step);
            }
        }
    }

    pub fn rows(&self) -> Vec<Recovery> {
        let scope = Scope::new("viewer", "workspace").unwrap();
        self.state().cloud_rows(&scope).unwrap()
    }

    /// The capability's own journal lines, the oldest first.
    pub fn words(&self) -> Vec<String> {
        let rows = self.state().journal(&ID.into(), &500.into()).unwrap();
        let mut words = Vec::new();
        for row in rows {
            let line = format!("{row:?}");
            assert!(!line.contains(THREAD) && !line.contains("viewer"));
            if let Some(word) = line.split("\"cloud.").nth(1) {
                words.push(word.split('"').next().unwrap().to_owned());
            }
        }
        words
    }
}
