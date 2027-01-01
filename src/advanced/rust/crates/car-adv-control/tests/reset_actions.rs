//! Reset actions must use the store directly. Other cards still share the adapter above view.
const SOURCE: &str = include_str!("../src/control/resets.rs");
const COUNTS: &str = include_str!("../src/control/resets/counts.rs");

#[test]
fn reads_and_scheduled_adds_use_store_methods() {
    let (_, actions) = SOURCE.split_once("pub fn view(").unwrap();
    let (first, _) = actions.split_once("pub fn cancel(").unwrap();
    let (_, counts) = COUNTS.split_once("pub fn counts(").unwrap();
    for section in [first, counts] {
        assert!(
            !section.contains("call("),
            "named dispatch in a read or add"
        );
    }
}

#[test]
fn cancellations_and_changes_use_store_methods() {
    let (_, actions) = SOURCE.split_once("pub fn cancel(").unwrap();
    let (changes, _) = actions.split_once("mod counts;").unwrap();
    assert!(
        !changes.contains("call("),
        "named dispatch in a reset action"
    );
}

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use car_adv_control::control::{
    context::{Context, Owner},
    fleet,
    kit::int,
    powertasks, resets, sendnow,
};
use car_adv_machine::vocabulary::{ArmingState, AutoResult, Measurement, OptionKey};
use car_adv_policy::{
    arming::{Arming, Lent, Memo, States},
    measured::Table,
    registry::{self, Registry},
    seam::{Edges, Unavailable},
    statement::Catalogs,
};
use car_adv_store::state::{AdvancedState, Error, faults::Faults, seam::Tokens};
use car_config::Paths;
use car_machine::json::{Map, Value, from_str, to_string};
use car_policy::plug::Point;
use rusqlite::Connection;

#[derive(Debug)]
struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, n: usize) -> String {
        step("token");
        "a".repeat(n * 2)
    }
}
impl car_config::Links for Fixed {
    fn is_symlink(&self, _: &std::path::Path) -> bool {
        false
    }
}

impl Edges for Fixed {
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
    ) -> Result<BTreeMap<Measurement, AutoResult>, Unavailable> {
        unreachable!()
    }
    fn sending_points(&self) -> Vec<Point> {
        unreachable!()
    }
    fn hook_follow(&self, _: bool) {
        unreachable!()
    }
    fn power_tasks_follow(&self, _: bool) {
        unreachable!()
    }
    fn account_forget(&self) {
        unreachable!()
    }
    fn usage_touched(&self, _: OptionKey) -> Vec<i64> {
        unreachable!()
    }
    fn usage_order_problem(
        &self,
        _: &BTreeMap<String, BTreeMap<OptionKey, i64>>,
        _: &[i64],
    ) -> (Option<String>, Option<String>) {
        unreachable!()
    }
    fn usage_previews(&self, _: f64) -> Vec<(i64, Option<String>)> {
        unreachable!()
    }
    fn wording_problem(&self, _: &Value) -> Option<String> {
        unreachable!()
    }
    fn wording_limit(&self) -> i64 {
        unreachable!()
    }
    fn wording_placeholders(&self) -> Vec<String> {
        unreachable!()
    }
}

// The wake and both clocks run on the calling test's thread.
thread_local! { static TRACE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; }

fn step(name: &str) {
    TRACE.with_borrow_mut(|log| {
        assert!(log.len() < 32);
        log.push(name.to_owned());
    });
}
fn trace(expected: &[&str]) {
    TRACE.with_borrow_mut(|log| assert_eq!(std::mem::take(log), expected));
}

struct Card {
    db: AdvancedState,
    home: PathBuf,
    catalogs: Catalogs,
    memo: Memo,
    before: Cell<&'static [(&'static str, &'static str)]>,
}
impl Drop for Card {
    fn drop(&mut self) {
        self.db.close();
        std::fs::remove_dir_all(&self.home).unwrap();
    }
}
impl Card {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let home = std::env::temp_dir().join(format!(
            "car-rule-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&home).unwrap();
        let path = home.to_str().unwrap();
        let paths = Paths::new(
            Some(path),
            path,
            &|_| None,
            car_config::Os::here(false, Arc::new(Fixed)),
        )
        .unwrap();
        let db = AdvancedState::new(
            paths,
            Arc::new(registry::product(false).unwrap()),
            Box::new(|| {
                step("created");
                100.25
            }),
            Arc::new(Fixed),
        );
        db.writing(|_| Ok(())).unwrap();
        sendnow::install_wake(Box::new(|_| {
            step("wake");
            Ok(false)
        }));
        Self {
            db,
            catalogs: Catalogs::new(&home, Box::new(|| "en".into())),
            home,
            memo: Memo::default(),
            before: Cell::new(&[]),
        }
    }
    fn write(&self, sql: &str) {
        Connection::open(&self.db.path)
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    }
    fn check(&self, result: Value, reply: &str, order: &[&str]) {
        same(&result, reply);
        trace(order);
        assert!(self.before.get().is_empty());
    }
}
impl Context for Card {
    fn state(&self) -> &AdvancedState {
        &self.db
    }
    fn registry(&self) -> &Registry {
        &self.db.registry
    }
    fn paths(&self) -> &Paths {
        &self.db.paths
    }
    fn faults(&self) -> &Faults {
        unreachable!()
    }
    fn now(&self) -> f64 {
        step("now");
        200.5
    }
    fn states(&self, fresh: bool, live: &[&str]) -> car_adv_store::state::Result<States> {
        assert!(fresh && live.is_empty());
        step("states");
        Ok(States(vec![
            (resets::CREDIT.into(), ArmingState::Armed),
            (resets::MESSAGE.into(), ArmingState::Armed),
        ]))
    }
    fn arming(&self) -> Arming<'_> {
        Arming::over(
            &self.db,
            &Fixed,
            self.registry(),
            &self.catalogs,
            Lent {
                view: None,
                policy: &|| Ok(car_adv_policy::policy::none()),
                measured: None,
                clock: &|| 200.5,
                live: None,
            },
            &self.memo,
        )
    }
    fn wants(&self, _: Point) -> car_adv_store::state::Result<bool> {
        unreachable!()
    }
    fn owner(&self) -> Weak<dyn Owner> {
        unreachable!()
    }
    fn fleet(&self) -> &'static dyn fleet::Files {
        unreachable!()
    }
    fn power_tasks(&self) -> Box<dyn powertasks::Stand> {
        unreachable!()
    }
    fn faulted(&self, method: &str) -> Result<(), Error> {
        step(method);
        if let Some(((target, sql), rest)) = self.before.get().split_first()
            && method == *target
        {
            self.before.set(rest);
            match *sql {
                "unreadable" => return Err(Error::state("unreadable")),
                "refused" => return Err(Error::refused("unknown_rule")),
                sql => self.write(sql),
            }
        }
        Ok(())
    }
}

fn args(text: &str) -> Map {
    from_str(text).unwrap().into_object().unwrap()
}
fn same(actual: &Value, expected: &str) {
    let encode = |v: &Value| to_string(v, &Default::default()).unwrap();
    assert_eq!(encode(actual), encode(&from_str(expected).unwrap()));
}

const CREDIT: &str =
    r#"{"generation":0,"kind":"credit","bucket":"codex","minutes":300,"ordinal":1}"#;
const MESSAGE: &str = r#"{"generation":0,"kind":"message","bucket":"codex","minutes":300,"ordinal":2,
    "thread_id":"11111111-1111-4111-8111-111111111111","words":"continue"}"#;
const SEED: &str =
    "INSERT INTO reset_rules(capability,bucket,minutes,ordinal,repeat,ask_first,created_at,state)
    VALUES('reset_credit','premium',60,2,1,0,10,'ready')";
const WINDOW: &str = "INSERT INTO windows VALUES ('codex',300,800,1,NULL,3,6,100,0)";
const NEW_GENERATION: &str = "UPDATE meta SET generation=7";
const ADDED: &str = r#"{"done":true,"refusal":null,"rule":1,"generation":0}"#;
const UNAVAILABLE: &str = r#"{"done":false,"refusal":"state_unavailable","generation":0}"#;
const ADD_ORDER: &[&str] = &[
    "meta",
    "states",
    "add_reset_rule",
    "created",
    "wake",
    "meta",
];

#[test]
fn ordinary_add_then_view_and_counts() {
    let c = Card::new();
    c.check(resets::add(&c, &args(CREDIT)).unwrap(), ADDED, ADD_ORDER);
    c.check(resets::view(&c).unwrap(), r#"{
        "done":true,"refusal":null,"generation":0,"rules":[
          {"rule_id":1,"capability":"reset_credit","bucket":"codex","minutes":300,"ordinal":1,
           "repeat":false,"ask_first":false,"state":"counting","reason":null,"gate":null,"gate_reason":null,
           "created_at":100.25,"adopted_at":null,"due_at":null,"sent_at":null,"finished_at":null,
           "thread_id":null,"counted":null,"next_reset":null,"words":null,"being_sent":false}],
        "families":[{"bucket":"codex","minutes":300,"open_reset_at":null,"open_full":false},
                    {"bucket":"codex","minutes":10080,"open_reset_at":null,"open_full":false}],
        "reading":{"read_at":null,"credits":null,"nearest_expiry":null,"expiry_known":false},
        "last_spend":null,"count_unproven":true,"count_failed":false,"credit_failed":false,
        "limits":{"messages":50,"credit_rules":4,"words":2000,"ordinals":9,"use_now_minutes":15}}"#, VIEW_ORDER);
    c.check(
        Value::Object(resets::counts(&c)),
        r#"{"messages":0,"credit_rules":1,"ready":0}"#,
        &["reset_rules"],
    );
}

const VIEW_ORDER: &[&str] = &[
    "reset_rules",
    "windows",
    "reading",
    "credit_spends",
    "meta",
    "now",
    "states",
    "states",
];

#[test]
fn each_read_observes_its_own_snapshot() {
    let c = Card::new();
    c.write(SEED);
    c.write("UPDATE reset_rules SET state='cancelled', finished_at=111");
    c.before.set(&[
        ("windows", WINDOW),
        ("reading", "UPDATE readings SET credits=2,read_at=120; UPDATE windows SET open_full=0"),
        ("credit_spends", "UPDATE readings SET credits=5;
           INSERT INTO credit_spends VALUES (1,1,'codex',300,1,'11111111-1111-4111-8111-111111111111',110,1,'reset',115)"),
        ("meta",NEW_GENERATION)
    ]);
    c.check(resets::view(&c).unwrap(), r#"{
        "done":true,"refusal":null,"generation":7,"rules":[
          {"rule_id":1,"capability":"reset_credit","bucket":"premium","minutes":60,"ordinal":2,
           "repeat":true,"ask_first":false,"state":"cancelled","reason":null,"gate":null,"gate_reason":null,
           "created_at":10.0,"adopted_at":null,"due_at":null,"sent_at":null,"finished_at":111.0,
           "thread_id":null,"counted":null,"next_reset":null,"words":null,"being_sent":false}],
        "families":[{"bucket":"codex","minutes":300,"open_reset_at":800,"open_full":true},
                    {"bucket":"codex","minutes":10080,"open_reset_at":null,"open_full":false}],
        "reading":{"read_at":120.0,"credits":2,"nearest_expiry":null,"expiry_known":false},
        "last_spend":{"outcome":"reset","at":115.0},"count_unproven":true,"count_failed":false,"credit_failed":false,
        "limits":{"messages":50,"credit_rules":4,"words":2000,"ordinals":9,"use_now_minutes":15}}"#, VIEW_ORDER);
    c.before.set(&[("reset_rules", SEED)]);
    c.check(
        Value::Object(resets::counts(&c)),
        r#"{"messages":0,"credit_rules":1,"ready":1}"#,
        &["reset_rules"],
    );
}

#[test]
fn scheduled_adds_reread_after_the_wake() {
    for (request, order) in [
        (
            r#"{"generation":0,"kind":"credit","bucket":"codex","minutes":300,"ordinal":1,"ask_first":true}"#,
            ADD_ORDER,
        ),
        (
            MESSAGE,
            &[
                "meta",
                "states",
                "states",
                "token",
                "add_reset_rule",
                "created",
                "wake",
                "meta",
            ][..],
        ),
    ] {
        let c = Card::new();
        c.before
            .set(&[("add_reset_rule", SEED), ("meta", NEW_GENERATION)]);
        c.check(
            resets::add(&c, &args(request)).unwrap(),
            r#"{"done":true,"refusal":null,"rule":2,"generation":7}"#,
            order,
        );
        let row = c.db.reset_rule(&int(2)).unwrap().unwrap();
        same(
            &Value::Object(row),
            if request == MESSAGE {
                r#"{"rule_id":2,"capability":"reset_message","bucket":"codex","minutes":300,"ordinal":2,"repeat":false,"ask_first":false,
            "record_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","words":"continue","created_at":100.25,
            "adopted_at":null,"base":null,"state":"counting","reason":null,"gate":null,"gate_reason":null,"due_at":null,
            "launching_at":null,"sent_at":null,"finished_at":null,"thread_id":"11111111-1111-4111-8111-111111111111",
            "record_state":"waiting","queue_id":null,"withdraw":false,"waiting_since":100.25}"#
            } else {
                r#"{"rule_id":2,"capability":"reset_credit","bucket":"codex","minutes":300,"ordinal":1,"repeat":false,"ask_first":true,
            "record_id":null,"words":null,"created_at":100.25,"adopted_at":null,"base":null,"state":"counting","reason":null,
            "gate":null,"gate_reason":null,"due_at":null,"launching_at":null,"sent_at":null,"finished_at":null,"thread_id":null,
            "record_state":null,"queue_id":null,"withdraw":false,"waiting_since":null}"#
            },
        );
    }
}

#[test]
fn read_and_add_failures_stop_at_the_fault() {
    let c = Card::new();
    c.before.set(&[("credit_spends", "unreadable")]);
    c.check(
        resets::view(&c).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable"}"#,
        &VIEW_ORDER[..4],
    );
    c.before.set(&[("reset_rules", "unreadable")]);
    c.check(Value::Object(resets::counts(&c)), "{}", &["reset_rules"]);
    c.before.set(&[("add_reset_rule", "unreadable")]);
    c.check(
        resets::add(&c, &args(CREDIT)).unwrap(),
        UNAVAILABLE,
        &["meta", "states", "add_reset_rule", "meta"],
    );
    assert!(
        c.db.reset_rules(&Value::Null, &Value::Null)
            .unwrap()
            .is_empty()
    );
}

const UNKNOWN: &str = r#"{"done":false,"refusal":"unknown_rule","generation":0}"#;
const HELD: &str = "UPDATE reset_rules SET state='held',reason='count_gap',base=4,adopted_at=42";
const NOW: &str = r#"{"generation":0,"rule":1}"#;
const USE_ORDER: &[&str] = &[
    "meta",
    "states",
    "reset_rule",
    "now",
    "add_ready_credit",
    "created",
    "wake",
];

#[test]
fn cancel_uses_the_current_record_and_the_callers_clock() {
    let c = Card::new();
    c.check(
        resets::cancel(&c, &int(1), &int(0)).unwrap(),
        UNKNOWN,
        &["meta", "now", "cancel_reset_rule", "meta"],
    );
    c.before.set(&[("cancel_reset_rule", SEED)]);
    c.check(
        resets::cancel(&c, &int(1), &int(0)).unwrap(),
        r#"{"done":true,"refusal":null,"rule":1,"withdrawing":false}"#,
        &["meta", "now", "cancel_reset_rule"],
    );
    same(
        &Value::Object(c.db.reset_rule(&int(1)).unwrap().unwrap()),
        r#"{
        "rule_id":1,"capability":"reset_credit","bucket":"premium","minutes":60,"ordinal":2,
        "repeat":true,"ask_first":false,"record_id":null,"words":null,"created_at":10.0,
        "adopted_at":null,"base":null,"state":"cancelled","reason":"by_person","gate":null,"gate_reason":null,
        "due_at":null,"launching_at":null,"sent_at":null,"finished_at":200.5,"thread_id":null,
        "record_state":null,"queue_id":null,"withdraw":false,"waiting_since":null}"#,
    );
    c.before.set(&[("cancel_reset_rule", "unreadable")]);
    c.check(
        resets::cancel(&c, &int(1), &int(0)).unwrap(),
        UNAVAILABLE,
        &["meta", "now", "cancel_reset_rule", "meta"],
    );
}

#[test]
fn sent_between_check_and_cancel_requests_withdrawal() {
    let c = Card::new();
    c.check(
        resets::add(&c, &args(MESSAGE)).unwrap(),
        ADDED,
        &[
            "meta",
            "states",
            "states",
            "token",
            "add_reset_rule",
            "created",
            "wake",
            "meta",
        ],
    );
    c.before.set(&[("cancel_reset_rule","UPDATE records SET state='in_flight'; UPDATE reset_rules SET state='ready',sent_at=135,words=NULL")]);
    c.check(
        resets::cancel(&c, &int(1), &int(0)).unwrap(),
        r#"{"done":true,"refusal":null,"rule":1,"withdrawing":true}"#,
        &["meta", "now", "cancel_reset_rule"],
    );
}

#[test]
fn only_a_still_held_rule_can_restart() {
    let c = Card::new();
    let resume = || resets::go_on(&c, &int(1), &int(0)).unwrap();
    c.check(resume(), UNKNOWN, &["meta", "reset_rule", "meta"]);
    c.write(SEED);
    c.before.set(&[
        ("reset_rule", HELD),
        ("change_rule", "UPDATE reset_rules SET state='ready'"),
        ("meta", NEW_GENERATION),
    ]);
    c.check(
        resume(),
        r#"{"done":false,"refusal":"unknown_rule","generation":7}"#,
        &["meta", "reset_rule", "states", "change_rule", "meta"],
    );
    same(
        &Value::Object(c.db.reset_rule(&int(1)).unwrap().unwrap()),
        r#"{
        "rule_id":1,"capability":"reset_credit","bucket":"premium","minutes":60,"ordinal":2,
        "repeat":true,"ask_first":false,"record_id":null,"words":null,"created_at":10.0,
        "adopted_at":42.0,"base":4,"state":"ready","reason":"count_gap","gate":null,"gate_reason":null,
        "due_at":null,"launching_at":null,"sent_at":null,"finished_at":null,"thread_id":null,
        "record_state":null,"queue_id":null,"withdraw":false,"waiting_since":null}"#,
    );
    c.check(
        resume(),
        r#"{"done":false,"refusal":"stale_generation","generation":7}"#,
        &["meta", "meta"],
    );
    c.write(HELD);
    c.check(
        resets::go_on(&c, &int(1), &int(7)).unwrap(),
        r#"{"done":true,"refusal":null,"rule":1}"#,
        &["meta", "reset_rule", "states", "change_rule", "wake"],
    );
    same(
        &Value::Object(c.db.reset_rule(&int(1)).unwrap().unwrap()),
        r#"{
        "rule_id":1,"capability":"reset_credit","bucket":"premium","minutes":60,"ordinal":2,
        "repeat":true,"ask_first":false,"record_id":null,"words":null,"created_at":10.0,
        "adopted_at":null,"base":null,"state":"counting","reason":null,"gate":null,"gate_reason":null,
        "due_at":null,"launching_at":null,"sent_at":null,"finished_at":null,"thread_id":null,
        "record_state":null,"queue_id":null,"withdraw":false,"waiting_since":null}"#,
    );
}

#[test]
fn lookup_failures_have_different_callers() {
    let c = Card::new();
    c.before.set(&[("reset_rule", "unreadable")]);
    c.check(
        resets::go_on(&c, &int(1), &int(0)).unwrap(),
        UNAVAILABLE,
        &["meta", "reset_rule", "meta"],
    );
    c.before.set(&[("reset_rule", "unreadable")]);
    let e = resets::credit_now(&c, &args(NOW)).unwrap_err();
    assert_eq!(
        (e.class(), e.message()),
        ("StateError", "unreadable".into())
    );
    trace(&["meta", "states", "reset_rule"]);
    c.check(
        resets::credit_now(&c, &args(NOW)).unwrap(),
        UNKNOWN,
        &["meta", "states", "reset_rule", "meta"],
    );
    c.write(SEED);
    c.write(HELD);
    c.before.set(&[("change_rule", "refused")]);
    c.check(
        resets::go_on(&c, &int(1), &int(0)).unwrap(),
        UNAVAILABLE,
        &["meta", "reset_rule", "states", "change_rule", "meta"],
    );
    c.check(
        resets::credit_now(&c, &args(NOW)).unwrap(),
        UNKNOWN,
        &["meta", "states", "reset_rule", "meta"],
    );
}

#[test]
fn use_once_keeps_the_selected_family_and_marks_only_the_new_row() {
    let c = Card::new();
    c.before.set(&[
        ("reset_rule", SEED),
        ("add_ready_credit", "UPDATE reset_rules SET minutes=90"),
    ]);
    c.check(
        resets::credit_now(&c, &args(NOW)).unwrap(),
        r#"{"done":true,"refusal":null,"rule":2,"expires_at":1100.5}"#,
        USE_ORDER,
    );
    same(
        &Value::Object(c.db.reset_rule(&int(2)).unwrap().unwrap()),
        r#"{
        "rule_id":2,"capability":"reset_credit","bucket":"premium","minutes":60,"ordinal":0,
        "repeat":false,"ask_first":false,"record_id":null,"words":null,"created_at":100.25,
        "adopted_at":null,"base":null,"state":"ready","reason":null,"gate":null,"gate_reason":null,
        "due_at":200.5,"launching_at":null,"sent_at":null,"finished_at":null,"thread_id":null,
        "record_state":null,"queue_id":null,"withdraw":false,"waiting_since":null}"#,
    );
    assert!(c.db.credit_spends(&Value::Null).unwrap().is_empty());
}

#[test]
fn the_only_full_window_is_taken_where_none_is_named() {
    let c = Card::new();
    c.before.set(&[
        ("windows", WINDOW),
        ("add_ready_credit", "DELETE FROM windows"),
    ]);
    c.check(
        resets::credit_now(&c, &args(r#"{"generation":0}"#)).unwrap(),
        r#"{"done":true,"refusal":null,"rule":1,"expires_at":1100.5}"#,
        &[
            "meta",
            "states",
            "windows",
            "now",
            "add_ready_credit",
            "created",
            "wake",
        ],
    );
    same(
        &Value::Object(c.db.reset_rule(&int(1)).unwrap().unwrap()),
        r#"{
        "rule_id":1,"capability":"reset_credit","bucket":"codex","minutes":300,"ordinal":0,
        "repeat":false,"ask_first":false,"record_id":null,"words":null,"created_at":100.25,
        "adopted_at":null,"base":null,"state":"ready","reason":null,"gate":null,"gate_reason":null,
        "due_at":200.5,"launching_at":null,"sent_at":null,"finished_at":null,"thread_id":null,
        "record_state":null,"queue_id":null,"withdraw":false,"waiting_since":null}"#,
    );
    assert!(c.db.credit_spends(&Value::Null).unwrap().is_empty());
}

#[test]
fn a_refused_use_now_answers_with_the_generation_of_now_and_never_wakes() {
    let c = Card::new();
    c.write(SEED);
    c.before
        .set(&[("add_ready_credit", "refused"), ("meta", NEW_GENERATION)]);
    c.check(
        resets::credit_now(&c, &args(NOW)).unwrap(),
        r#"{"done":false,"refusal":"unknown_rule","generation":7}"#,
        &[
            "meta",
            "states",
            "reset_rule",
            "now",
            "add_ready_credit",
            "meta",
        ],
    );
    assert_eq!(c.db.reset_rule(&int(2)).unwrap(), None);
    assert!(c.db.credit_spends(&Value::Null).unwrap().is_empty());
}

/// Windows, the disk or another program can refuse any write. Where the rule cannot be made ready, there is no rule: one
/// left counting would spend a credit a moment after the person was told that nothing was done.
#[test]
fn a_refused_use_now_leaves_no_rule_behind() {
    const NEVER_READY: &str =
        "CREATE TRIGGER never_made BEFORE INSERT ON reset_rules WHEN NEW.state='ready'
        BEGIN SELECT RAISE(ABORT,'refused'); END;
        CREATE TRIGGER never_changed BEFORE UPDATE ON reset_rules WHEN NEW.state='ready'
        BEGIN SELECT RAISE(ABORT,'refused'); END";
    let c = Card::new();
    c.write(SEED);
    c.write(NEVER_READY);
    let answer = resets::credit_now(&c, &args(NOW)).unwrap();
    TRACE.with_borrow_mut(|log| assert!(!std::mem::take(log).contains(&"wake".to_owned())));
    same(&answer, UNAVAILABLE);
    let rules = c.db.reset_rules(&Value::Null, &Value::Null).unwrap();
    assert_eq!(rules.len(), 1, "{rules:?}");
}

#[path = "reset_actions/homes.rs"]
mod homes;
