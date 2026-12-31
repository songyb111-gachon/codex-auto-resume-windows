//! The Cloud capability at the watcher's tick, over the real stores of both editions: one conversation stops while usage is
//! used up and gets its one message after the opening. Codex is a stand-in, and the switch goes off, the watcher ends and
//! recovery is paused at every point of the way.
//!
//! Run: `cargo test --locked -p car-adv --test cloud_plug` (in src/advanced/rust).
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use car_adv::capabilities::Code;
use car_adv::engine::cloud::{CloudContinue, Codex, Hands, Listed};
use car_adv::plug::AdvancedPlug;
use car_adv::runtime::{Options, Shared};
use car_adv_codex::codex::cloud_exec::{Answer, Refusal, Seen};
use car_adv_machine::vocabulary::{AutoResult, Measurement, OptionKey, Verdict};
use car_adv_policy::cloud::{ID, Scope, definition};
use car_adv_policy::cloud_time::{Look, Owner, Shown};
use car_adv_policy::measured::Table;
use car_adv_policy::registry::Registry;
use car_adv_policy::seam::{Edges, Unavailable};
use car_adv_policy::statement::Catalogs;
use car_adv_store::state::AdvancedState;
use car_adv_store::state::arming::Move;
use car_adv_store::state::cloud::{Recovery, Stage};
use car_codex::transport::LaunchScope;
use car_machine::json::Value;
use car_policy::plug::{Errand, HookFailed, Plug, Point, View};
use car_store::Store;

const AT: i64 = 1_800_000_000;
const CLOSES: i64 = AT + 300;
const STOPS: i64 = AT + 420;
const OPENS: i64 = AT + 2400;
const END: i64 = OPENS + 900;
const THREAD: &str = "11111111-1111-4111-8111-111111111111";
const DONE: [&str; 8] = [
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
struct Links;

impl car_config::Links for Links {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

struct Fixed;

impl car_adv_store::state::seam::Tokens for Fixed {
    fn hex(&self, n: usize) -> String {
        "0".repeat(2 * n)
    }
}

struct NoEdges;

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

struct Nothing;

impl View for Nothing {}

struct Folder(PathBuf);

impl Folder {
    fn new(label: &str) -> Self {
        let name = format!("car-cloud-plug-{label}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Folder(path)
    }
    fn paths(&self) -> car_config::Paths {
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
enum Place {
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
use Place::*;

const PLACES: [Place; 8] = [
    Usage, List, LookAgain, Claim, Launch, Guard, Admitted, Answering,
];

#[derive(Default)]
struct Sim {
    calls: Vec<&'static str>,
    looks: usize,
    messages: usize,
    /// The switch goes off there, at this many calls of it from now.
    off: Option<(Place, usize)>,
    /// The sender waits there until the test lets it go.
    hold: Option<(Place, Sender<()>, Receiver<()>)>,
    /// The sender ends like this after its message.
    ends: Option<Answer>,
    /// Its watcher has ended, and it with it.
    dead: bool,
}

/// Codex as this capability sees it. Its clock is the runtime's.
struct Stand {
    clock: Arc<AtomicI64>,
    sim: Mutex<Sim>,
    woken: AtomicBool,
    shared: OnceLock<Weak<Shared>>,
}

impl Stand {
    fn sim(&self) -> MutexGuard<'_, Sim> {
        self.sim.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn at(&self, place: Place) {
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
    fn takes(&self, seconds: i64) -> i64 {
        self.clock.fetch_add(seconds, SeqCst)
    }

    fn row<'a>(&self, owner: &'a Owner, now: i64) -> Look<'a> {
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

struct Stood(Arc<Stand>);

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
        row: Recovery,
        _: i64,
        armed: &dyn Fn() -> bool,
        guard: &mut LaunchScope<'_>,
        stopped: &dyn Fn() -> bool,
        seen: &mut dyn FnMut(Seen),
    ) -> Answer {
        assert_eq!((row.thread.as_str(), row.state), (THREAD, Stage::Claimed));
        self.0.sim().calls.push("send");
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

fn switch(state: &AdvancedState, to: &str, at: i64) {
    let how = Move {
        actor: "dashboard".into(),
        revision: 1.into(),
        at: at.into(),
        engine_version: "2.0.0".into(),
        ..Default::default()
    };
    assert!(
        state
            .move_capability(&ID.into(), &to.into(), &how)
            .unwrap()
            .0
    );
}

/// One watcher: its runtime, core's store and Codex.
struct Watcher {
    // Closed before the folder goes.
    shared: Arc<Shared>,
    stand: Arc<Stand>,
    store: Store,
    resting: Arc<OnceLock<Box<dyn Fn() -> bool + Send + Sync>>>,
}

fn options(
    clock: &Arc<AtomicI64>,
    offered: bool,
    maker: impl Fn(&car_config::Paths) -> Box<dyn Code> + Send + Sync + 'static,
) -> Options {
    let clock = Arc::clone(clock);
    let of = if offered { vec![definition()] } else { vec![] };
    Options {
        registry: Arc::new(Registry::new(of).unwrap()),
        clock: Arc::new(move || clock.load(SeqCst) as f64),
        policy: Arc::new(|| Ok(car_adv_policy::policy::none())),
        view: Some(Arc::new(|| {
            let text = r#"{"engine":{"found":true,"version":"2.0.0"},
                "capabilities":{"cloud_continue":{"state":"COMPATIBLE"}}}"#;
            Ok(car_machine::compat::loads(text).unwrap())
        })),
        measured: Some(Arc::new(|| {
            let passed = (Verdict::Pass, "2.0.0".to_owned());
            Ok([(Measurement::Mcloud, passed)].into_iter().collect())
        })),
        live: None,
        catalogs: Catalogs::new(String::new(), Box::new(|| "en".to_owned())),
        edges: Box::new(NoEdges),
        maker: Arc::new(move |_, paths| Some(maker(paths))),
        tokens: Arc::new(Fixed),
        log: None,
        auto_check: None,
    }
}

fn tick(shared: &Shared, store: &Store, mut asked: impl FnMut()) {
    let errand = shared.enter(|runtime| runtime.tick(&Nothing)).unwrap();
    if let Some(errand) = errand {
        errand
            .run(&Nothing, &mut |body| {
                asked();
                store.errand_guard(None, body).map_err(|_| HookFailed)
            })
            .unwrap();
    }
}

impl Watcher {
    fn new(folder: &Folder, at: i64) -> Self {
        let clock = Arc::new(AtomicI64::new(at));
        let stand = Arc::new(Stand {
            clock: Arc::clone(&clock),
            sim: Mutex::default(),
            woken: AtomicBool::new(false),
            shared: OnceLock::new(),
        });
        let resting = Arc::new(OnceLock::new());
        let (codex, told) = (Arc::clone(&stand), Arc::clone(&resting));
        let made = options(&clock, true, move |paths| {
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
            resting,
        }
    }

    fn armed(folder: &Folder) -> Self {
        let watcher = Self::new(folder, AT);
        switch(&watcher.state(), "armed", AT - 60);
        watcher
    }

    fn state(&self) -> Arc<AdvancedState> {
        self.shared.enter(|runtime| Arc::clone(&runtime.state))
    }

    fn now(&self) -> i64 {
        self.stand.clock.load(SeqCst)
    }

    fn tick(&self) {
        let first = std::cell::Cell::new(true);
        tick(&self.shared, &self.store, || {
            // The first question of a tick after the search is the claim's.
            if first.replace(false) && self.stand.sim().looks >= 1 {
                self.stand.at(Claim);
            }
        });
    }

    /// Every thread of the capability has ended.
    fn rest(&self) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !self.resting.get().is_none_or(|resting| resting()) {
            assert!(std::time::Instant::now() < end, "it does not come to rest");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    fn run(&self, until: i64) {
        while self.now() < until {
            self.tick();
            self.rest();
            if !self.stand.woken.swap(false, SeqCst) {
                self.stand.takes(30);
            }
        }
    }

    fn rows(&self) -> Vec<Recovery> {
        let scope = Scope::new("viewer", "workspace").unwrap();
        self.state().cloud_rows(&scope).unwrap()
    }

    /// The capability's own journal lines, the oldest first.
    fn words(&self) -> Vec<String> {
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

fn ends(words: &[String]) -> usize {
    let ends = [
        "done",
        "given_up",
        "submission_unknown",
        "outcome_unverified",
        "failed_after_send",
    ];
    words
        .iter()
        .filter(|word| ends.contains(&word.as_str()))
        .count()
}

#[test]
fn a_stopped_conversation_gets_its_one_message_after_the_opening() {
    let folder = Folder::new("whole");
    let watcher = Watcher::armed(&folder);
    watcher.run(END);
    assert_eq!(watcher.words(), DONE);
    let sim = watcher.stand.sim();
    assert_eq!(sim.messages, 1);
    let of = |name: &str| sim.calls.iter().filter(|call| **call == name).count();
    assert_eq!((of("send"), of("look"), of("list")), (1, 1, 2));
    assert!((10..=40).contains(&of("usage")), "{:?}", sim.calls);
}

#[test]
fn while_usage_is_used_up_it_only_reads_and_seldom() {
    let folder = Folder::new("closed");
    let watcher = Watcher::armed(&folder);
    watcher.run(CLOSES + 120);
    let before = watcher.stand.sim().calls.len();
    watcher.run(OPENS - 60);
    let sim = watcher.stand.sim();
    let calls = &sim.calls[before..];
    let of = |name: &str| calls.iter().filter(|call| **call == name).count();
    // A reading in five minutes finds the opening. Nothing is searched for, and no message is tried.
    assert_eq!(
        (of("list"), of("look"), of("send"), sim.messages),
        (1, 0, 0, 0)
    );
    assert!((5..=8).contains(&of("usage")), "{calls:?}");
}

#[test]
fn nothing_is_asked_and_no_program_is_started_while_it_is_off_or_not_offered() {
    // The product's own hands, which find Codex before every start and can start nothing without it.
    let found = Arc::new(AtomicUsize::new(0));
    for (n, (offered, armed)) in [(false, false), (true, false), (true, true)]
        .into_iter()
        .enumerate()
    {
        let folder = Folder::new(&format!("off-{n}"));
        let clock = Arc::new(AtomicI64::new(AT));
        let (counted, rests) = (Arc::clone(&found), Arc::new(Mutex::new(None)));
        let told = Arc::clone(&rests);
        let made = options(&clock, offered, move |paths| {
            let counted = Arc::clone(&counted);
            let codex = Codex::over(
                paths,
                Arc::new(move |_| {
                    counted.fetch_add(1, SeqCst);
                    None
                }),
            );
            let code = CloudContinue::new(paths, Box::new(codex));
            *told.lock().unwrap() = Some(code.resting());
            Box::new(code)
        });
        let shared = Shared::new(folder.paths(), made);
        let home = PathBuf::from(folder.paths().state_dir);
        let store = Store::open(&home, Arc::new(car_watcher::app::Probe)).unwrap();
        store.set_enabled(true, AT as f64).unwrap();
        let state = shared.enter(|runtime| Arc::clone(&runtime.state));
        if armed {
            switch(&state, "armed", AT - 60);
        }
        let mut asked = 0;
        for _ in 0..50 {
            tick(&shared, &store, || asked += 1);
            while rests.lock().unwrap().as_ref().is_some_and(|rests| !rests()) {
                std::thread::yield_now();
            }
            clock.fetch_add(60, SeqCst);
        }
        assert_eq!(asked, 0);
        // The last one is armed: what stays at none before is counted here.
        assert_eq!(found.load(SeqCst) > 10, armed, "{offered} {armed}");
        drop(shared);
    }
}

#[test]
fn the_switch_going_off_anywhere_ends_it_with_one_line() {
    for place in PLACES {
        let folder = Folder::new(&format!("switch-{place:?}"));
        let watcher = Watcher::armed(&folder);
        // The second reading and the list after the opening are the ones with something to lose.
        let later = match place {
            Usage => 8,
            List => 1,
            _ => 0,
        };
        watcher.stand.sim().off = Some((place, later));
        watcher.run(END);
        assert!(
            watcher.stand.sim().off.is_none(),
            "{place:?} was not reached"
        );
        let left = matches!(place, Admitted | Answering);
        assert_eq!(watcher.stand.sim().messages, usize::from(left), "{place:?}");
        let words = watcher.words();
        let end = match place {
            Launch | Guard => Some("given_up"),
            Admitted | Answering => Some("done"),
            _ => None,
        };
        assert_eq!(
            ends(&words),
            usize::from(end.is_some()),
            "{place:?} {words:?}"
        );
        if let Some(end) = end {
            assert_eq!(words.last().unwrap(), end, "{place:?}");
        }
        let claimed = |row: &Recovery| row.claimed_at.is_some();
        assert!(
            watcher
                .rows()
                .iter()
                .all(|row| !claimed(row) || row.ended_at.is_some())
        );
        // Off, nothing more is asked. On again, what was seen before it counts for nothing.
        let calls = watcher.stand.sim().calls.len();
        watcher.run(END + 600);
        assert_eq!(watcher.stand.sim().calls.len(), calls, "{place:?}");
        switch(&watcher.state(), "armed", watcher.now());
        watcher.run(END + 3000);
        assert!(watcher.stand.sim().calls.len() > calls, "{place:?}");
        assert_eq!(watcher.stand.sim().messages, usize::from(left), "{place:?}");
    }
}

#[test]
fn a_watcher_that_ends_in_the_middle_leaves_a_claim_the_next_one_never_sends() {
    for (place, word, left) in [
        (Launch, "submission_unknown", 0),
        (Guard, "submission_unknown", 0),
        (Admitted, "submission_unknown", 1),
        (Answering, "outcome_unverified", 1),
    ] {
        let folder = Folder::new(&format!("ends-{place:?}"));
        let (reached, held) = channel();
        let (go, on) = channel();
        let (tell, told) = channel();
        std::thread::scope(|scope| {
            // The whole old watcher is on this thread: its store's connection stays on one.
            let folder = &folder;
            scope.spawn(move || {
                let old = Watcher::armed(folder);
                old.stand.sim().hold = Some((place, reached, on));
                tell.send(Arc::clone(&old.stand)).unwrap();
                while !old.stand.sim().calls.contains(&"send") && old.now() < END {
                    old.run(old.now() + 1);
                }
                old.rest();
            });
            let old = told.recv().unwrap();
            let minute = std::time::Duration::from_secs(60);
            held.recv_timeout(minute).unwrap();
            // What the watcher asks of the plug at its start, then its ticks.
            let later = old.clock.load(SeqCst) + 5;
            let clock = Arc::new(AtomicI64::new(later));
            let start = AdvancedPlug::new(
                folder.paths(),
                Box::new(move || options(&clock, true, |_| panic!("no code is needed for it"))),
                Box::new(|| car_config::Os::here(false, Arc::new(Links))),
            );
            start.before_handover().unwrap();
            let new = Watcher::new(folder, later);
            assert_eq!(new.words().last().unwrap(), word, "{place:?}");
            new.run(END);
            assert_eq!(new.stand.sim().messages, 0, "{place:?}");
            assert!(!new.stand.sim().calls.contains(&"send"), "{place:?}");
            assert_eq!(ends(&new.words()), 1, "{place:?} {:?}", new.words());
            // What the old one could still say finds the claim ended.
            old.sim().dead = true;
            go.send(()).unwrap();
            while Arc::strong_count(&old) > 1 {
                std::thread::yield_now();
            }
            assert_eq!(ends(&new.words()), 1, "{place:?}");
            assert_eq!(old.sim().messages, left, "{place:?}");
        });
    }
}

#[test]
fn a_paused_recovery_claims_nothing_and_goes_on_later() {
    let folder = Folder::new("paused");
    let watcher = Watcher::armed(&folder);
    watcher.run(OPENS - 60);
    watcher
        .store
        .set_enabled(false, watcher.now() as f64)
        .unwrap();
    watcher.run(OPENS + 600);
    assert!(watcher.stand.sim().looks >= 2);
    assert!(!watcher.words().contains(&"claimed".to_owned()));
    watcher
        .store
        .set_enabled(true, watcher.now() as f64)
        .unwrap();
    watcher.run(OPENS + 3000);
    assert_eq!(watcher.stand.sim().messages, 1);
    assert_eq!(ends(&watcher.words()), 1);
}

#[test]
fn every_answer_of_the_sender_ends_the_claim_with_its_word() {
    for (n, (answer, word)) in [
        (Answer::Admitted { finished: false }, "outcome_unverified"),
        (Answer::WrongConversation, ""),
        (Answer::LimitAgain, ""),
        (Answer::FailedAfterAdmission, "failed_after_send"),
        (Answer::Unknown, "submission_unknown"),
    ]
    .into_iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("answer-{n}"));
        let watcher = Watcher::armed(&folder);
        watcher.stand.sim().ends = Some(answer);
        watcher.run(END);
        let words = watcher.words();
        assert_eq!(ends(&words), 1, "{answer:?} {words:?}");
        assert!(words.last().unwrap().contains(word), "{answer:?} {words:?}");
        assert_eq!(watcher.stand.sim().messages, 1);
    }
}
