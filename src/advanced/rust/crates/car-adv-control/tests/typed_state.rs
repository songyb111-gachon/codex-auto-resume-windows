use car_adv_control::control::{
    chat,
    context::{Context, Owner},
    earlycheck, fleet, follow,
    kit::{int, text},
    powertasks, resets, sendnow, steer,
};
use car_adv_machine::vocabulary::{ArmingState, OptionKey};
use car_adv_policy::{
    arming::{Arming, States},
    registry::{self, Registry},
};
use car_adv_store::state::{AdvancedState, Error, faults::Faults, seam::Tokens};
use car_config::Paths;
use car_machine::json::{Value, from_str};
use car_policy::plug::Point;
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{Arc, Weak},
};

struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, count: usize) -> String {
        "ab".repeat(count)
    }
}
struct Fixture {
    store: AdvancedState,
    dir: PathBuf,
    fail: &'static str,
    trace: RefCell<Vec<String>>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.store.close();
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}
impl Fixture {
    fn new(name: &str) -> Self {
        sendnow::install_wake(Box::new(|_| Ok(false)));
        let dir = std::env::temp_dir().join(format!("control-state-{}-{name}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let root = dir.to_string_lossy();
        let os = car_config::Os::here(false, Arc::new(car_control::host::Probe));
        let paths = Paths::new(Some(&root), &root, &|_| None, os).unwrap();
        let store = AdvancedState::new(
            paths,
            Arc::new(registry::shipped(false).unwrap()),
            Box::new(|| 1000.5),
            Arc::new(Fixed),
        );
        Self {
            store,
            dir,
            fail: "",
            trace: RefCell::default(),
        }
    }
}
impl Context for Fixture {
    fn state(&self) -> &AdvancedState {
        self.trace.borrow_mut().push("read".into());
        &self.store
    }
    fn faults(&self) -> &Faults {
        unreachable!()
    }
    fn registry(&self) -> &Registry {
        &self.store.registry
    }
    fn paths(&self) -> &Paths {
        &self.store.paths
    }
    fn now(&self) -> f64 {
        1000.5
    }
    fn states(&self, fresh: bool, live: &[&str]) -> car_adv_store::state::Result<States> {
        assert!(fresh && live.is_empty());
        Ok(States(
            self.registry()
                .ids()
                .into_iter()
                .filter(|id| *id != chat::CAPABILITY)
                .map(|id| (id.to_owned(), ArmingState::Armed))
                .collect(),
        ))
    }
    fn arming(&self) -> Arming<'_> {
        unreachable!()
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
        self.trace.borrow_mut().push(method.to_owned());
        if method == self.fail {
            Err(Error::state("unavailable"))
        } else {
            Ok(())
        }
    }
}

fn direct(sources: &[&str]) {
    for source in sources {
        assert!(
            !source
                .split_whitespace()
                .collect::<String>()
                .contains("call(runtime,")
        );
    }
}

#[test]
fn first_group_uses_store_methods() {
    direct(&[
        include_str!("../src/control/account.rs"),
        include_str!("../src/control/follow.rs"),
        include_str!("../src/control/sendnow.rs"),
    ]);
}

#[test]
fn absent_and_failed_reads_differ() {
    let mut f = Fixture::new("absent");
    assert_eq!(
        follow::view(&f, &int(9), None).unwrap(),
        from_str(r#"{"done":false,"refusal":"invalid_request","generation":0}"#).unwrap()
    );
    assert_eq!(f.trace.take(), ["prompt", "read", "meta", "read"]);
    f.fail = "prompt";
    assert_eq!(
        follow::view(&f, &int(9), None).unwrap(),
        from_str(r#"{"done":false,"refusal":"state_unavailable","generation":0}"#).unwrap()
    );
    assert_eq!(f.trace.take(), ["prompt", "meta", "read"]);
}

#[test]
fn write_then_count_before_wake() {
    let mut f = Fixture::new("write");
    let id = text("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let refused: Value = from_str(r#"{"done":false,"refusal":"state_unavailable"}"#).unwrap();
    f.fail = "renew_override";
    assert_eq!(sendnow::request(&f, &id).unwrap(), refused);
    assert_eq!(f.trace.take(), ["renew_override"]);
    f.fail = "";

    assert_eq!(
        sendnow::request(&f, &id).unwrap(),
        from_str(r#"{"done":true,"refusal":null,"expires_at":1900.5}"#).unwrap()
    );
    assert_eq!(f.trace.take(), ["renew_override", "read"]);
}

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";

#[test]
fn second_group_uses_store_methods() {
    direct(&[
        include_str!("../src/control/chat.rs"),
        include_str!("../src/control/steer.rs"),
    ]);
}

#[test]
fn newest_first_with_equal_times() {
    let mut f = Fixture::new("order");
    for (word, client) in [
        ("one", THREAD),
        ("two", "0a1b2c3d-0001-7000-8000-000000000002"),
    ] {
        f.store
            .add_steer(
                &text(THREAD),
                &text(word),
                &text(client),
                &int(700),
                &Value::Null,
            )
            .unwrap();
    }
    assert_eq!(Value::Array(steer::rows(&f)),from_str(r#"[
 {"steer_id":2,"thread_id":"0a1b2c3d-0001-7000-8000-000000000001","words":"two","state":"requested","reason":null,"created_at":700.0,"finished_at":null},
 {"steer_id":1,"thread_id":"0a1b2c3d-0001-7000-8000-000000000001","words":"one","state":"requested","reason":null,"created_at":700.0,"finished_at":null}
 ]"#).unwrap());
    assert_eq!(steer::waiting(&f), 2);
    assert_eq!(f.trace.take(), ["steers", "read", "waiting_steers", "read"]);
    f.fail = "steers";
    assert!(steer::rows(&f).is_empty());
    f.fail = "waiting_steers";
    assert_eq!(steer::waiting(&f), 0);
    assert_eq!(f.trace.take(), ["steers", "waiting_steers"]);
}

#[test]
fn cancellation_survives_an_unavailable_view() {
    let mut f = Fixture::new("cancel");
    let id = text("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    f.store
        .add_chat(&text(THREAD), &text("one"), &id, &int(700))
        .unwrap();
    let args = from_str(
        r#"{"thread_id":"0a1b2c3d-0001-7000-8000-000000000001","generation":0,"chat_id":1}"#,
    )
    .unwrap()
    .into_object()
    .unwrap();
    f.fail = "cancel_chat";
    assert_eq!(
        chat::cancel(&f, &args).unwrap(),
        from_str(r#"{"done":false,"refusal":"state_unavailable","generation":0}"#).unwrap()
    );
    assert_eq!(
        f.trace.take(),
        [
            "meta",
            "read",
            "chats",
            "read",
            "cancel_chat",
            "meta",
            "read"
        ]
    );
    f.fail = "";
    assert_eq!(
        chat::cancel(&f, &args).unwrap(),
        from_str(r#"{"done":true,"refusal":"not_on","generation":0}"#).unwrap()
    );
    assert_eq!(
        chat::cancel(&f, &args).unwrap(),
        from_str(r#"{"done":false,"refusal":"being_sent","generation":0}"#).unwrap()
    );
}

#[test]
fn third_group_uses_store_methods() {
    direct(&[
        include_str!("../src/control/earlycheck.rs"),
        include_str!("../src/control/fleet.rs"),
    ]);
}

#[test]
fn absent_words_and_failed_read() {
    let mut f = Fixture::new("words");
    assert_eq!(fleet::view(&f).unwrap(),from_str(r#"{"done":true,"refusal":null,"state":"armed","alias":null,"folder":null,"stand":"unset","peers":[],"ignored":0,"generation":0}"#).unwrap());
    assert_eq!(f.trace.take(), ["wordings", "read", "meta", "read"]);
    f.fail = "wordings";
    assert_eq!(
        fleet::view(&f).unwrap(),
        from_str(r#"{"done":false,"refusal":"state_unavailable","generation":0}"#).unwrap()
    );
    assert_eq!(f.trace.take(), ["wordings", "meta", "read"]);
}

#[test]
fn failed_wake_removes_both_requests() {
    let f = Fixture::new("cleanup");

    let core = resets::core(&f).unwrap();
    let row=from_str(r#"{"thread_id":"0a1b2c3d-0001-7000-8000-000000000001","turn_id":"0a1b2c3d-0002-7000-8000-000000000001","completed_at":110.0,"started_at":105.0,"ordinal":0,"interruption_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","reset_at":null,"limit_type":"x","uncertain":false,"category":"usage_limit"}"#).unwrap().into_object().unwrap();
    let options = car_store::records::Register {
        state: "waiting_poll".into(),
        next_retry_at: Some(1300.0),
        ..Default::default()
    };
    assert!(core.register(&row, 900.0, &options).unwrap());
    assert_eq!(
        earlycheck::check(&f).unwrap(),
        from_str(r#"{"done":true,"refusal":null,"check":"not_running"}"#).unwrap()
    );
    assert_eq!(
        f.trace.take(),
        [
            "stamped", "read", "stamped", "read", "stamp", "read", "unstamp", "read"
        ]
    );
    assert!(!core.early_check_asked(f.now()));
    assert_eq!(
        f.store
            .stamped(
                &text(earlycheck::CAPABILITY),
                &text(OptionKey::CheckAsked.as_str())
            )
            .unwrap(),
        Value::Null
    );
}

/// A person told that nothing was changed finds the schedule as it was: the order goes only with the line that counts it.
#[test]
fn a_refused_send_now_leaves_the_schedule_as_it_was() {
    let f = Fixture::new("one-write");
    let id = text(&"a".repeat(64));
    let send_now = text(sendnow::CAPABILITY);
    f.store.writing(|_| Ok(())).unwrap();
    let other = rusqlite::Connection::open(&f.store.path).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER no_line BEFORE INSERT ON journal BEGIN SELECT RAISE(ABORT,'refused'); END",
        )
        .unwrap();
    assert_eq!(
        sendnow::request(&f, &id).unwrap(),
        from_str(r#"{"done":false,"refusal":"state_unavailable"}"#).unwrap()
    );
    assert_eq!(f.store.override_of(&id, &send_now).unwrap(), None);
    other.execute_batch("DROP TRIGGER no_line").unwrap();
    let asked = sendnow::request(&f, &id).unwrap().into_object().unwrap();
    assert_eq!(asked["done"], Value::Bool(true));
    assert!(f.store.override_of(&id, &send_now).unwrap().is_some());
    let lines: i64 = other
        .query_row("SELECT count(*) FROM journal", [], |row| row.get(0))
        .unwrap();
    assert_eq!(lines, 1);
}
