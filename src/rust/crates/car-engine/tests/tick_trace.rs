//! r6_tick_order covers ordinary ticks, r6_defaults the scalar reads and
//! r6_seam_panics the individual adapters. hunt_delivery checks claim recovery.
//! Here the refusal, log details, remaining work and cleanup share one trace.
mod r6_world;
use car_machine::json::{self, Value};
use car_policy::plug::{
    Answer, Edition, Errand, Guarded, Hook, Plug, RecordCandidates, RecordQuery, TickQuestion,
};
use r6_world::{NOW, World, record};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

fn json(v: &Value) -> String {
    json::to_string(v, &json::Options::new().separators(",", ":")).unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    ClaimRead,
    Accepted,
    Notice,
    PlugPanic,
    Between,
    Both,
}
use Case::*;

// The plug is Send + Sync. This tick and its fake store run on the test thread.
thread_local! {
 static CALLS: Rc<RefCell<Vec<String>>> = Rc::default();
}
struct Questions(Case);
impl Plug for Questions {
    fn edition(&self) -> Edition {
        Edition::Advanced
    }
    fn tick_question(&self, _: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        CALLS.with(|calls| calls.borrow_mut().push("plug.tick".into()));
        if self.0 == PlugPanic {
            panic!("offline")
        }
        Ok(Answer::Defer)
    }
    fn record_candidates(&self, _: RecordQuery<'_>) -> Hook<RecordCandidates> {
        CALLS.with(|calls| calls.borrow_mut().push("plug.records".into()));
        if self.0 == PlugPanic {
            return Ok(Answer::Defer);
        }
        let mut rows = vec![];
        for (id, letter) in [
            ("0a1b2c3d-0001-7000-8000-000000000001", "b"),
            ("0a1b2c3d-0001-7000-8000-000000000002", "c"),
        ] {
            let key = letter.repeat(64);
            rows.push(Value::Object(car_engine::py::row(vec![
                ("thread_id", id.into()),
                ("record_id", Value::from(key.as_str())),
                (
                    "marker",
                    Value::from(car_machine::domain::ids::short_marker(&key).as_str()),
                ),
                ("state", "waiting".into()),
                ("purpose", "message".into()),
                ("words", "hello".into()),
                ("sent_at", Value::Null),
            ])));
        }
        Ok(Answer::Is(RecordCandidates::new(rows)))
    }
}

fn observe(case: Case) -> String {
    let calls = CALLS.with(Rc::clone);
    let world = World {
        calls: calls.clone(),
        ..Default::default()
    };
    let mut engine = world.engine();
    calls.borrow_mut().clear();
    if matches!(case, PlugPanic | Between | Both) {
        engine.plug = Arc::new(Guarded::new(Box::new(Questions(case))));
    } else {
        let mut row = record();
        row.insert("next_retry_at".into(), Value::Float(NOW));
        world.current.replace(Some(row));
        world.fail_claim_read.set(case == ClaimRead);
    }
    let log = calls.clone();
    engine.log_sink = Box::new(move |thread, event, detail| {
        log.borrow_mut().push(format!(
            "log({},{event},{})",
            thread.unwrap_or("-"),
            json(detail)
        ));
    });
    let notices = calls.clone();
    engine.notify_sink = Box::new(move |event, detail| {
        notices.borrow_mut().push(format!(
            "notice({event},{})",
            json(&Value::Object(detail.clone()))
        ));
        if case == Notice {
            Err("OSError")
        } else {
            Ok(())
        }
    });
    let stop = calls.clone();
    let checks = Cell::new(0);
    engine.stop_pending = Box::new(move |launch| {
        if !launch {
            checks.set(checks.get() + 1);
        }
        // One check after the core rows, then one per waiting record.
        let answer = case == Between && checks.get() >= 3;
        stop.borrow_mut().push(format!("stop({launch})={answer}"));
        answer
    });
    assert_eq!(engine.tick(), Ok(()));
    assert_eq!(engine.detection_failed, Some(false));
    assert!(!world.fail_claim_read.get());
    calls.borrow_mut().push(format!(
        "faults={} row={}",
        engine.plug.failures(),
        world
            .current
            .take()
            .map(|row| json(&Value::Object(row)))
            .unwrap_or_else(|| "absent".into())
    ));
    calls.take().join(" ")
}
const CLEANUP: &str = "clock usage_checks_asked get.other usage_check_taken";
const CLAIM: &str = "clock usage_checks_asked records.first projection clock clock records.watch records.observe \
 prune settings set_kinds records.due taken taken clock settings corroborates latest_failures passed_over \
 log(-,failed_turns_seen,\"None\") records.due stop(false)=false clock settings thread_enabled engine_state \
 home_lock others_in_flight latest detect projection clock app_identity loaded session_holder \
 log(fixture-thread,loaded,null) foreign_queued recent_claims recent_claim_count clock usage clock thread_tier \
 get settings thread_enabled latest detect app_identity loaded clock words clock reserve_ledgered get";
const SEND: &str = "clock settings thread_enabled latest detect projection clock foreign_queued marker_presence \
 home_lock unchanged log(fixture-thread,queue_submission_started,null) send submission_guard clock stop(true)=false \
 launch get clock clock clock update log(fixture-thread,queued,null) log(fixture-thread,continuation_submitted,null)";
const STARTING: &str = r#"notice(starting,{"thread_id":"fixture-thread","interruption_id":"00000000000000000000000000000000000000000000000000000000000000a1","category":"server_5xx","reset_at":null})"#;
const QUEUED: &str = r#"{"interruption_id":"00000000000000000000000000000000000000000000000000000000000000a1","thread_id":"fixture-thread","state":"queued","category":"server_5xx","marker":"[codex-auto-resume:00000000a1]","next_retry_at":1790000001.0,"last_error":null,"queue_id":"fixture","first_queued_at":1790000000.0}"#;
// The store double records release_claim and returns false without changing its row.
const CLAIMED: &str = r#"{"interruption_id":"00000000000000000000000000000000000000000000000000000000000000a1","thread_id":"fixture-thread","state":"submitting","category":"server_5xx","marker":"[codex-auto-resume:00000000a1]","next_retry_at":1790000000.0}"#;

#[test]
fn refusal_before_send_and_after_queueing() {
    for (case, after_read, row) in [
        (Accepted, format!("{SEND} {STARTING}"), QUEUED),
        (
            ClaimRead,
            r#"clock release_claim log(fixture-thread,waiting_retry,"released_before_send")"#
                .into(),
            CLAIMED,
        ),
        (
            Notice,
            format!("{SEND} {STARTING} log(fixture-thread,notification_failed,\"starting\")"),
            QUEUED,
        ),
    ] {
        let expected =
            format!("{CLAIM} {after_read} stop(false)=false {CLEANUP} faults=0 row={row}");
        assert_eq!(observe(case), expected, "{case:?}");
    }
}

const PLUG: &str = "clock usage_checks_asked records.first clock records.watch records.observe clock records_where \
 prune settings set_kinds records.due clock plug.tick settings corroborates latest_failures passed_over \
 log(-,failed_turns_seen,\"None\") records.due stop(false)=false clock plug.records";
const CHECK: &str = "stop(false)=false clock settings thread_enabled engine_state home_lock others_in_flight \
 projection clock latest app_identity loaded foreign_queued clock";
const FIRST: &str = "usage clock clock reserve_record log(0a1b2c3d-0001-7000-8000-000000000001,plug_record_check_failed,null)";
const SECOND: &str =
    "clock reserve_record log(0a1b2c3d-0001-7000-8000-000000000002,plug_record_check_failed,null)";

#[test]
fn a_failed_record_does_not_hide_a_stop_or_the_next_record() {
    for (case, expected) in [
        (
            Both,
            format!("{PLUG} {CHECK} {FIRST} {CHECK} {SECOND} {CLEANUP} faults=0 row=absent"),
        ),
        (
            Between,
            format!("{PLUG} {CHECK} {FIRST} stop(false)=true {CLEANUP} faults=0 row=absent"),
        ),
        (PlugPanic, format!("{PLUG} {CLEANUP} faults=1 row=absent")),
    ] {
        assert_eq!(observe(case), expected, "{case:?}");
    }
}
