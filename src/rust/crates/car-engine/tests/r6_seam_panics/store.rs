use super::*;
use car_engine::seam::Detection;
use car_machine::domain::usage::UsageRequests;
use car_machine::lax::{Lax, Number};

type Answer<T> = Result<T, &'static str>;

struct Script {
    row: Answer<Option<Row>>,
    reads: RefCell<Vec<&'static str>>,
}

impl Script {
    fn read(&self, method: &'static str) -> Answer<Option<Row>> {
        self.reads.borrow_mut().push(method);
        self.row.clone()
    }
}

impl car_scheduler::Store for Script {
    unused! {
        fn get(&self, id: &str) -> Answer<Option<Row>>;
        fn thread_enabled(&self, id: &str) -> Answer<bool>;
        fn correlate(&self, id: &str, turn: &str, now: f64, options: &Correlate) -> Answer<bool>;
        fn release_withdrawn(&self, id: &str, now: f64, proofs: &Withdrawn) -> Answer<bool>;
        fn records_where(&self, states: &[&str], home: Option<&str>, wanted: &mut dyn FnMut(&Row) -> bool) -> Answer<Vec<Row>>;
    }

    fn update(
        &self,
        id: &str,
        changes: &Row,
        at: Option<f64>,
        event: Option<&str>,
        flags: i64,
    ) -> Answer<()> {
        assert_eq!((id, at, event, flags), ("item", Some(1.), None, 0));
        assert!(
            self.row
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap()
                .iter()
                .eq(changes.iter())
        );
        self.reads.borrow_mut().push("update");
        Ok(())
    }
    fn settings(&self) -> Answer<Row> {
        self.read("settings").map(Option::unwrap_or_default)
    }
}

impl Store for Script {
    unused! {
        fn record_gates(&self, interruption_id: &str, gates: &Vector, now: f64) -> Answer<()>;
        fn record_would_send(&self, interruption_id: &str, gates: &Vector, now: f64, next_retry_at: f64) -> Answer<bool>;
        fn recent_claim_count(&self, thread_id: &str, since: f64) -> Answer<i64>;
        fn others_in_flight(&self, thread_id: &str, exclude: &str) -> Answer<i64>;
        fn register(&self, detection: &Row, now: f64, options: &Register) -> Answer<bool>;
        fn thread_tier(&self, thread_id: &str) -> Answer<Value>;
        fn enrol_conversation(&self, thread_id: &str, tier: &str, now: f64) -> Answer<bool>;
        fn hold_changed(&self, interruption_id: &str, task_print: &Value, now: f64) -> Answer<bool>;
        fn hold_waiting(&self, interruption_ids: &[String], hold: &str, now: f64) -> Answer<i64>;
        fn cancel_waiting(&self, interruption_ids: &[String], now: f64, reason: &str) -> Answer<Vec<Value>>;
        fn open_objection_window(&self, interruption_id: &str, until: f64, now: f64) -> Answer<bool>;
        fn raise_notice(&self, notice_key: &str, thread_id: &str, kind: &str, now: f64) -> Answer<bool>;
        fn watcher_status(&self) -> Answer<Option<Row>>;
        fn usage_not_checked(&self, interruption_id: &str, now: f64, why: &str) -> Answer<()>;
        fn usage_check_taken(&self, interruption_id: &str) -> Answer<Value>;
        fn early_check_asked(&self, now: f64) -> Answer<bool>;
        fn early_check_taken(&self) -> Answer<()>;
    }

    fn submission_guard(&self, _: &str, _: &mut dyn FnMut(bool) -> Value) -> Answer<Value> {
        unreachable!("the consent override is authoritative")
    }
    fn submission_consent(
        &self,
        id: &str,
        body: &mut dyn FnMut(Option<bool>) -> Value,
    ) -> Answer<Value> {
        self.reads.borrow_mut().push("consent");
        Ok(body(match id {
            "yes" => Some(true),
            "no" => Some(false),
            "busy" => None,
            _ => unreachable!(),
        }))
    }
    fn reserve_detailed(&self, id: &str, now: f64, _: &Claim) -> Answer<Claimed> {
        assert_eq!(now, 1.);
        self.reads.borrow_mut().push("detailed");
        if id == "broken" {
            return Err("ClaimFailed");
        }
        Ok((
            id == "grant",
            matches!(id, "gate" | "both").then(|| "gate".into()),
            matches!(id, "reason" | "both").then(|| "reason".into()),
        ))
    }
    fn release_claim(
        &self,
        id: &str,
        target: &str,
        reason: &str,
        now: f64,
        next: Option<f64>,
    ) -> Answer<bool> {
        assert_eq!(
            (id, target, reason, now, next),
            ("item", "waiting_retry", "why", 1., Some(2.))
        );
        self.reads.borrow_mut().push("release");
        Ok(false)
    }
    fn errand_guard(
        &self,
        held: &mut dyn FnMut() -> Answer<bool>,
        body: &mut dyn FnMut(bool) -> Value,
    ) -> Answer<Value> {
        Ok(body(!held()?))
    }

    fn record_facts(&self, id: &str, thread: &str) -> Option<Answer<RecordFacts>> {
        assert_eq!(thread, "thread");
        if id.is_empty() {
            return None;
        }
        Some(self.read("facts").map(|record| RecordFacts {
            record,
            thread_enabled: false,
        }))
    }
    fn recent_claims(&self, _: &str, _: f64) -> Answer<Vec<Value>> {
        self.read("claims")
            .map(|r| r.unwrap_or_default().into_values().collect())
    }
    fn claimed_on_thread(&self, thread: &str) -> Answer<Vec<Row>> {
        assert_eq!(thread, "thread");
        self.read("claimed").map(|row| match row {
            Some(r) => vec![r.clone(), Row::new(), r],
            None => Vec::new(),
        })
    }
    fn chain_parent(&self, thread: &str, turn: &str, owner: Option<&str>) -> Answer<Option<Row>> {
        assert_eq!((thread, turn, owner), ("thread", "turn", Some("owner")));
        self.read("parent")
    }
    fn usage_checks_asked(&self, now: f64) -> Answer<Row> {
        assert_eq!(now, 4.0);
        self.read("requests").map(Option::unwrap_or_default)
    }
    fn usage_answered(&self, id: &str, asked: f64, now: f64, read: &str) -> Answer<Option<Row>> {
        assert_eq!((id, asked, now, read), ("id", 1.5, 4., "foreign"));
        self.read("answered")
    }
}

fn answers() -> Vec<Answer<Option<Row>>> {
    let mut cases = vec![Ok(None), Ok(Some(Row::new())), Err("ForeignFailure")];
    for value in [
        Value::Null,
        Value::Bool(false),
        Value::from(8_i64),
        Value::Float(-0.5),
        Value::from("foreign"),
        Value::Array(vec![Value::Null]),
        Value::Object(Row::new()),
    ] {
        cases.push(Ok(Some(Row::from([
            ("other".into(), Value::from("foreign")),
            ("id".into(), value.clone()),
            ("state".into(), Value::from("unknown_state")),
            ("enabled".into(), value.clone()),
            ("observe_only".into(), Value::Bool(true)),
            ("poll_seconds".into(), value.clone()),
            ("armed_at".into(), value),
        ]))));
    }
    cases
}

fn ordered(row: Row) -> Vec<(Str, Value)> {
    row.into_iter().collect()
}

#[test]
fn complete_answers_and_one_call_per_read() {
    for row in answers() {
        let script = Script {
            row,
            reads: RefCell::default(),
        };
        let store: &dyn Store = &script;
        assert!(store.try_record_facts("", "thread").is_none());
        assert!(script.reads.take().is_empty());
        macro_rules! compare {
            ($call:literal, $old:expr, $new:expr) => {{
                let old = $old.map_err(Fault::from_class);
                assert_eq!(script.reads.take(), [$call]);
                assert_eq!($new, old);
                assert_eq!(script.reads.take(), [$call]);
            }};
        }
        compare!(
            "settings",
            store.session().map(|session| ordered(Row::from([
                ("enabled".into(), session.enabled.into()),
                ("armed_at".into(), session.armed_at),
                ("poll_seconds".into(), session.poll_seconds),
                ("observe_only".into(), session.observe_only.into()),
            ]))),
            store.try_session().map(|s| ordered(s.into_row()))
        );
        compare!(
            "facts",
            store
                .record_facts("id", "thread")
                .unwrap()
                .map(|f| (f.thread_enabled, f.record.map(ordered))),
            store
                .try_record_facts("id", "thread")
                .unwrap()
                .map(|f| (f.thread_enabled, f.record.map(|r| ordered(r.into_row()))))
        );
        compare!(
            "requests",
            store.usage_check_asked("id", 4.),
            store.try_get_usage_request("id", 4.)
        );
        compare!(
            "requests",
            store.usage_checks_asked(4.).map(ordered),
            store.try_usage_checks_asked(4.).map(|r| ordered(r.0))
        );
        assert_eq!(
            ordered(store.try_usage_snapshot(4.).0),
            ordered(store.usage_snapshot(4.))
        );
        assert_eq!(script.reads.take(), ["requests", "requests"]);
        compare!(
            "claimed",
            store
                .claimed_on_thread("thread")
                .map(|rows| rows.into_iter().map(ordered).collect::<Vec<_>>()),
            store.try_claimed_on_thread("thread").map(|rows| rows
                .into_iter()
                .map(|r| ordered(r.into_row()))
                .collect::<Vec<_>>())
        );
        compare!(
            "parent",
            store
                .chain_parent("thread", "turn", Some("owner"))
                .map(|r| r.map(ordered)),
            store
                .try_chain_parent("thread", "turn", Some("owner"))
                .map(|r| r.map(|r| ordered(r.into_row())))
        );
        compare!(
            "answered",
            store
                .usage_answered("id", 1.5, 4., "foreign")
                .map(|r| r.map(ordered)),
            store
                .try_usage_answered("id", 1.5, 4., "foreign")
                .map(|r| r.map(|r| ordered(r.into_row())))
        );
        compare!(
            "claims",
            store
                .recent_claims("thread", 1.)
                .map(|v| v.into_iter().map(Lax::<Number>::decode).collect::<Vec<_>>()),
            store.try_recent_claims("thread", 1.)
        );
    }
}

#[test]
fn provider_overrides_survive_the_engine_boundary() {
    for fault in [Break::Store, Break::Error] {
        let store: Caught<dyn Store> = Caught(Box::new(Batch(fault, Rc::default())));
        let expected = |class| {
            Fault::from_class(if fault == Break::Store {
                "Exception"
            } else {
                class
            })
        };
        assert_eq!(store.try_session(), Err(expected("SettingsError")));
        assert_eq!(
            store.try_record_facts("id", "thread"),
            Some(Err(expected("SnapshotError")))
        );
        assert_eq!(
            store.try_get_usage_request("id", 4.),
            Err(expected("RequestError"))
        );
    }
}

fn scalar_calls(world: &World, store: &dyn Store, options: &Register) {
    let detection = Detection::from_row(r6_world::record());
    let gates = Vector::default();
    macro_rules! pair {
        ($($old:ident, $typed:ident($($arg:expr),*);)+) => {$(
            let old = store.$old($($arg),*).map_err(Fault::from_class);
            let reads = world.calls.take();
            assert_eq!(store.$typed($($arg),*), old, stringify!($typed));
            assert_eq!(world.calls.take(), reads);
        )+};
    }
    pair! {
        queue_digest, try_queue_digest("id", Some("hash"));
        entered_before, try_entered_before("id", "unknown");
        record_gates, try_record_gates("id", &gates, 2.);
        record_would_send, try_record_would_send("id", &gates, 2., 4.);
        recent_claim_count, try_recent_claim_count("thread", 3.);
        others_in_flight, try_others_in_flight("thread", "exclude");
        thread_tier, try_thread_tier("thread");
        enrol_conversation, try_enrol_conversation("thread", "tier", 1.);
        hold_changed, try_hold_changed("id", &Value::Null, 2.);
        hold_waiting, try_hold_waiting(&[], "hold", 1.);
        cancel_waiting, try_cancel_waiting(&[], 1., "cancel");
        open_objection_window, try_open_objection_window("id", 2., 1.);
        raise_notice, try_post_notice("key", "thread", "kind", 2.);
        watcher_status, try_watcher_status();
        usage_not_checked, try_usage_not_checked("id", 2., "why");
        usage_check_taken, try_usage_check_taken("id");
        early_check_asked, try_early_check_asked(1.);
        early_check_taken, try_early_check_taken();
    }
    assert_eq!(
        store.try_default_owner(detection.as_ref()),
        store
            .default_owner(detection.as_ref().to_row())
            .map_err(Fault::from_class)
    );
    assert_eq!(
        store.try_register(&detection, 2., options),
        store
            .register(detection.as_ref().to_row(), 2., options)
            .map_err(Fault::from_class)
    );
    world.calls.take();
    assert_eq!(
        store.try_usage_snapshot(2.),
        UsageRequests(store.usage_snapshot(2.))
    );
    assert_eq!(world.calls.take(), ["usage_checks_asked"; 2]);
    assert_eq!(
        store.try_usage_check_done("id", 1., 2.),
        store.usage_check_done("id", 1., 2.)
    );
    assert_eq!(world.calls.take(), ["usage_check_done"; 2]);
}

pub(super) fn check_scalars(options: &Register) {
    for explode in [false, true] {
        let world = World {
            explode,
            ..World::default()
        };
        let store: Caught<dyn Store> = Caught(Box::new(world.clone()));
        scalar_calls(&world, &store, options);
    }
}

#[test]
fn caught_calls_the_typed_store_and_preserves_its_source() {
    use car_machine::lax::DatabaseCause;
    for mode in [Break::Error, Break::Store] {
        let calls = Rc::default();
        let inner = Batch(mode, Rc::clone(&calls));
        let store: Caught<dyn Store> = Caught(Box::new(inner));
        let found = store.try_thread_tier("thread").unwrap_err();
        assert_eq!(calls.take(), ["thread"]);
        if mode == Break::Store {
            assert_eq!(found, Fault::from_class("Exception"));
        } else {
            assert_eq!(
                found,
                Fault::database(DatabaseCause::BusyOrLocked, std::io::Error::other("busy"))
            );
            assert_eq!(
                std::error::Error::source(&found).unwrap().to_string(),
                "busy"
            );
        }
    }
}

#[path = "store/guards.rs"]
mod guards;
pub(super) use guards::check_guards;
