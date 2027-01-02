#[path = "direct_store/runtime.rs"]
mod runtime;
use car_adv_control::{
    control::{
        keepgoing,
        kit::{int, text},
        sendnow,
    },
    surfaces,
};
use car_machine::json::{self, Map, Options, Value};
use runtime::{Room, THREAD};

const KEY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn argument(s: &str) -> Map {
    json::from_str(s).unwrap().into_object().unwrap()
}

fn answer(actual: Value, expected: &str) {
    let wire = |value: &Value| json::to_string(value, &Options::wire()).unwrap();
    assert_eq!(wire(&actual), wire(&json::from_str(expected).unwrap()));
}

#[test]
fn run_controls_use_store_methods_directly() {
    for source in [
        include_str!("../src/control/keepgoing.rs"),
        include_str!("../src/surfaces.rs"),
    ] {
        assert!(!source.contains("call("));
    }
}

fn kept(row: &str, generation: i64) -> String {
    format!(
        r#"{{"done":true,"refusal":null,"generation":{generation},"rows":[{row}],"count_capped":true,"count_failed":false,"limits":{{"count":10,"unmeasured":3}}}}"#
    )
}

#[test]
fn a_stop_reads_one_row_then_acknowledges_even_if_the_other_writer_stopped_first() {
    let r = Room::new("stop");
    let args = argument(
        r#"{"thread_id":"11111111-1111-4111-8111-111111111111","count":5,"generation":0}"#,
    );
    answer(keepgoing::view(&r).unwrap(), &kept("", 0));
    answer(
        keepgoing::stop(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"invalid_request","generation":0}"#,
    );
    assert!(!r.store.exists());
    r.trace();
    answer(
        keepgoing::set_one(&r, &args).unwrap(),
        &kept(
            r#"{"thread_id":"11111111-1111-4111-8111-111111111111","count":5,"used":0,"armed_at":1800000001.0,"state":"on","reason":null,"finished_at":null,"allowed":3}"#,
            0,
        ),
    );
    assert_eq!(r.trace(), ["meta", "set_keep_going", "keep_going", "meta"]);
    r.intervene("stop_keep_going","BEGIN IMMEDIATE; UPDATE keep_going SET state='done',reason='count_spent',finished_at=42; UPDATE meta SET generation=7; COMMIT");
    answer(
        keepgoing::stop(&r, &args).unwrap(),
        &kept(
            r#"{"thread_id":"11111111-1111-4111-8111-111111111111","count":5,"used":0,"armed_at":1800000001.0,"state":"done","reason":"count_spent","finished_at":42.0,"allowed":3}"#,
            7,
        ),
    );
    assert_eq!(
        r.trace(),
        [
            "meta",
            "keep_going",
            "stop_keep_going",
            "keep_going",
            "meta"
        ]
    );
    r.faults.set("keep_going", true);
    answer(
        keepgoing::view(&r).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable"}"#,
    );
    assert_eq!(r.trace(), ["keep_going"]);
}

#[test]
fn the_stop_and_the_pending_words_commit_together() {
    let r = Room::new("pending");
    let s = &r.store;
    s.set_keep_going(&text(THREAD), &int(2), &int(9)).unwrap();
    assert!(
        s.add_continuation(
            &text(KEY),
            &text("keep_going"),
            &text("keep_going"),
            &text(THREAD),
            &text("once"),
            &int(1),
            &int(1),
            &int(9)
        )
        .unwrap()
    );
    let args = argument(r#"{"thread_id":"11111111-1111-4111-8111-111111111111","generation":0}"#);
    r.writer(
        "CREATE TRIGGER fail_last BEFORE UPDATE ON records BEGIN SELECT RAISE(ABORT,'busy'); END",
    );
    answer(
        keepgoing::stop(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable","generation":0}"#,
    );
    let rows = || {
        s.read(|db|car_adv_store::state::sql::tuples(db.unwrap(),"SELECT k.state,k.reason,n.words,n.reason,c.state FROM keep_going k JOIN continuations n USING(thread_id) JOIN records c USING(record_id)",&[])).unwrap()
    };
    assert_eq!(
        rows(),
        [vec![
            text("on"),
            Value::Null,
            text("once"),
            Value::Null,
            text("waiting")
        ]]
    );
    r.writer("DROP TRIGGER fail_last");
    answer(
        keepgoing::stop(&r, &args).unwrap(),
        &kept(
            r#"{"thread_id":"11111111-1111-4111-8111-111111111111","count":2,"used":0,"armed_at":9.0,"state":"done","reason":"by_person","finished_at":1800000001.0,"allowed":2}"#,
            0,
        ),
    );
    assert_eq!(
        rows(),
        [vec![
            text("done"),
            text("by_person"),
            Value::Null,
            text("turned_off"),
            text("cancelled")
        ]]
    );
}

#[test]
fn live_runs_and_ended_debts_are_separate_and_only_a_success_wakes() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    sendnow::install_wake(Box::new(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
        Ok(true)
    }));
    let r = Room::new("live");
    let key = text(KEY);
    r.store
        .run_owed(
            &key,
            &text("model_fallback"),
            &text(THREAD),
            &text("old"),
            &int(9),
            &int(30),
        )
        .unwrap();
    assert!(surfaces::rows(&r).unwrap().is_empty());
    assert_eq!(r.trace(), ["runs_owed", "runs"]);
    r.faults.set("run_stop", true);
    answer(
        surfaces::headless_stop(&r, &key).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable"}"#,
    );
    r.faults.set("run_stop", false);
    answer(
        surfaces::headless_stop(&r, &key).unwrap(),
        r#"{"done":true,"refusal":null}"#,
    );
    answer(
        Value::Array(surfaces::runs(&r)),
        r#"[{"interruption_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","capability":"model_fallback","started_at":9.0,"ends_by":30.0,"stopping":true}]"#,
    );
    r.intervene(
        "run_stop",
        "UPDATE headless_runs SET ended_at=12,end='completed'",
    );
    answer(
        surfaces::headless_stop(&r, &key).unwrap(),
        r#"{"done":false,"refusal":"not_on"}"#,
    );
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    assert!(surfaces::runs(&r).is_empty());
    answer(
        Value::Object(surfaces::rows(&r).unwrap()),
        r#"{"model_not_restored":["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"]}"#,
    );
    r.faults.set("runs_owed", true);
    assert!(surfaces::rows(&r).unwrap().is_empty());
}

use car_adv_control::control::prompts;
use car_machine::json::Str;

#[test]
fn reads_and_add_use_store_methods_directly() {
    let source = include_str!("../src/control/prompts.rs");
    assert!(
        !source
            .split_once("pub fn cancel(")
            .unwrap()
            .0
            .contains("call(")
    );
}

fn add_args() -> Map {
    argument(
        r#"{"generation":0,"thread_id":"11111111-1111-4111-8111-111111111111","words":"once","trigger":"after_turn","request_id":"11111111111111111111111111111111","depends":1,"while_running":""}"#,
    )
}

fn queue(rows: &str, extra: &str) -> String {
    format!(
        r#"{{"done":true,"refusal":null,"generation":0,"prompts":[{rows}],"after_turn_unproven":true,"after_turn_failed":false,"steers":[],"limits":{{"prompts":50,"per_conversation":20,"words":2000,"occurrences":30,"days":30,"images":10,"image_bytes":20971520}},"images_unavailable":false,"images_kept":{{"count":0,"bytes":0}}{extra}}}"#
    )
}

const WAITING: &str = r#"{"prompt_id":1,"thread_id":"11111111-1111-4111-8111-111111111111","trigger":"after_turn","at":null,"every":null,"occurrences":1,"sent_count":0,"until":null,"depends":false,"position":0,"state":"waiting","reason":null,"gate":null,"gate_reason":null,"created_at":1800000000.0,"due_at":1800000000.0,"sent_at":null,"finished_at":null,"while_running":"queue","words":"once","in_codex":false,"being_sent":false,"completed":false,"images":[]}"#;

#[test]
fn empty_then_one_request_replayed_then_history_only() {
    let r = Room::new("queue");
    answer(prompts::view(&r).unwrap(), &queue("", ""));
    assert!(prompts::counts(&r).is_empty());
    assert!(!r.store.exists());
    r.trace();
    for _ in 0..2 {
        answer(
            prompts::add(&r, &add_args()).unwrap(),
            &queue(WAITING, r#","prompt":1"#),
        );
        assert_eq!(
            r.trace(),
            ["meta", "add_prompt", "prompts", "prompts", "meta", "steers"]
        );
    }
    answer(
        Value::Object(prompts::counts(&r)),
        r#"{"prompts":1,"prompt_revision":2072405449}"#,
    );
    r.intervene(
        "prompts",
        "UPDATE prompts SET state='done',words=NULL,reason='delivered',finished_at=1800000001",
    );
    assert!(prompts::counts(&r).is_empty());
    let ended = WAITING
        .replace(
            r#""state":"waiting","reason":null"#,
            r#""state":"done","reason":"delivered""#,
        )
        .replace(r#""finished_at":null"#, r#""finished_at":1800000001.0"#)
        .replace(r#""words":"once""#, r#""words":null"#)
        .replace(r#""completed":false,"images":[]"#, r#""completed":true"#);
    answer(prompts::view(&r).unwrap(), &queue(&ended, ""));
    r.trace();
    r.faults.set("prompts", true);
    answer(
        prompts::view(&r).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable"}"#,
    );
    assert!(prompts::counts(&r).is_empty());
    prompts::sweep(&r);
    assert_eq!(r.trace(), ["prompts", "prompts", "prompts"]);
}

#[test]
fn an_explicit_null_is_refused_with_the_generation_after_the_other_write() {
    let r = Room::new("null");
    r.store.writing(|_| Ok(())).unwrap();
    let mut args = add_args();
    args.insert(Str::new("occurrences"), Value::Null);
    r.intervene("add_prompt", "UPDATE meta SET generation=9");
    answer(
        prompts::add(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"occasion_invalid","generation":9}"#,
    );
    assert_eq!(r.trace(), ["meta", "add_prompt", "meta"]);
    assert!(
        r.store
            .prompts(&Value::Null, &Value::Null)
            .unwrap()
            .is_empty()
    );
    r.faults.set("meta", true);
    answer(
        prompts::add(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"stale_generation"}"#,
    );
}

#[test]
fn a_failed_placement_cancels_before_sweeping_and_a_lost_release_stays_held() {
    use car_adv_store::images;
    let here = std::thread::current().id();
    images::install_replaced_place(Box::new(move |id, _| {
        (std::thread::current().id() == here && id == &int(1))
            .then_some(Err(images::ImageError::Refused("image_refused")))
    }));
    let r = Room::new("copies");
    r.store.writing(|_| Ok(())).unwrap();
    let file = r.home.join("copy.gif");
    std::fs::write(&file, b"GIF89a").unwrap();
    let mut args = add_args();
    args.swap_remove("request_id");
    args.insert(
        Str::new("images"),
        Value::Array(vec![car_adv_control::control::kit::object(vec![(
            "path",
            text(file.to_str().unwrap()),
        )])]),
    );
    let failed = r#"{"done":false,"refusal":"state_unavailable","generation":0}"#;
    answer(prompts::add(&r, &args).unwrap(), failed);
    assert_eq!(
        r.trace(),
        ["meta", "add_prompt", "cancel_prompt", "prompts", "meta"]
    );
    assert!(
        r.store
            .prompts(&Value::Null, &Value::Bool(true))
            .unwrap()
            .is_empty()
    );
    r.intervene(
        "placed_prompt",
        "UPDATE prompts SET reason='dependency_failed' WHERE prompt_id=2",
    );
    answer(prompts::add(&r, &args).unwrap(), failed);
    assert_eq!(r.trace(), ["meta", "add_prompt", "placed_prompt", "meta"]);
    assert!(!r.store.go_on_prompt(&int(2), &Value::Null).unwrap());
}

#[test]
fn the_remaining_changes_use_store_methods_directly() {
    assert!(!include_str!("../src/control/prompts.rs").contains("call("));
}

fn queued(name: &str) -> Room {
    let r = Room::new(name);
    answer(
        prompts::add(&r, &add_args()).unwrap(),
        &queue(WAITING, r#","prompt":1"#),
    );
    r.trace();
    r
}

#[test]
fn edits_check_the_revision_under_the_write_lock_and_restore_on_a_failed_release() {
    let r = queued("edit");
    let mut args = argument(
        r#"{"generation":0,"prompt":1,"words":"again","trigger":"after_turn","images":[]}"#,
    );
    r.faults.set("placed_prompt", true);
    answer(
        prompts::edit(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable","generation":0}"#,
    );
    assert_eq!(
        r.trace(),
        ["meta", "prompt", "edit_prompt", "placed_prompt", "meta"]
    );
    answer(prompts::view(&r).unwrap(), &queue(WAITING, ""));
    r.faults.set("placed_prompt", false);
    let updated = WAITING
        .replace("once", "again")
        .replace("1800000000.0,\"sent_at\"", "1800000001.0,\"sent_at\"");
    answer(
        prompts::edit(&r, &args).unwrap(),
        &queue(&updated, r#","prompt":1"#),
    );
    args.swap_remove("images");
    args.insert(Str::new("revision"), json::from_str(&updated).unwrap());
    r.intervene("edit_prompt", "UPDATE prompts SET words='elsewhere'");
    answer(
        prompts::edit(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"stale_generation","generation":0}"#,
    );
    answer(
        prompts::view(&r).unwrap(),
        &queue(&updated.replace("again", "elsewhere"), ""),
    );
    r.intervene("prompt", "DELETE FROM prompts");
    answer(
        prompts::edit(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"invalid_request","generation":0}"#,
    );
    r.faults.set("prompt", true);
    answer(
        prompts::edit(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"state_unavailable","generation":0}"#,
    );
}

#[test]
fn only_one_release_can_make_a_record_and_cancellation_rechecks_the_launch() {
    let mut r = queued("resume");
    r.intervene(
        "go_on_prompt",
        "UPDATE prompts SET state='held',reason='dependency_failed'",
    );
    struct Contender(std::path::PathBuf);
    impl car_adv_store::state::seam::Tokens for Contender {
        fn hex(&self, count: usize) -> String {
            assert_eq!(count, 32);
            let other = rusqlite::Connection::open(&self.0).unwrap();
            other.busy_timeout(std::time::Duration::ZERO).unwrap();
            let err = other
                .execute("UPDATE prompts SET words='changed'", [])
                .unwrap_err();
            assert_eq!(
                err.sqlite_error_code(),
                Some(rusqlite::ErrorCode::DatabaseBusy)
            );
            KEY.to_owned()
        }
    }
    r.store.tokens = std::sync::Arc::new(Contender(r.store.path.clone()));
    let ready = WAITING.replace("waiting", "ready");
    answer(
        prompts::go_on(&r, &int(1), &int(0)).unwrap(),
        &queue(&ready, ""),
    );
    answer(
        prompts::go_on(&r, &int(1), &int(0)).unwrap(),
        r#"{"done":false,"refusal":"invalid_request","generation":0}"#,
    );
    r.intervene("cancel_prompt", "UPDATE prompts SET launching_at=12");
    answer(
        prompts::cancel(&r, &int(1), &int(0)).unwrap(),
        r#"{"done":false,"refusal":"being_sent","generation":0}"#,
    );
    r.writer("UPDATE prompts SET launching_at=NULL");
    let cancelled = WAITING
        .replace(
            r#""state":"waiting","reason":null"#,
            r#""state":"cancelled","reason":"by_person""#,
        )
        .replace(r#""finished_at":null"#, r#""finished_at":1800000001.0"#)
        .replace(r#""words":"once""#, r#""words":null"#)
        .replace(r#","images":[]"#, "");
    answer(
        prompts::cancel(&r, &int(1), &int(0)).unwrap(),
        &queue(&cancelled, r#","cancelled":"cancelled""#),
    );
    let rows = r
        .store
        .read(|db| {
            car_adv_store::state::sql::tuples(
                db.unwrap(),
                "SELECT record_id,state,finished_at FROM records",
                &[],
            )
        })
        .unwrap();
    assert_eq!(
        rows,
        [vec![
            text(KEY),
            text("cancelled"),
            Value::Float(1800000001.0)
        ]]
    );
}

#[test]
fn clear_counts_only_completed_ids_and_checks_generation_again() {
    let r = queued("clear");
    let args = argument(r#"{"generation":0,"prompts":[1,2,3]}"#);
    r.intervene(
        "clear_done",
        "UPDATE prompts SET state='done',reason='delivered',words=NULL",
    );
    answer(
        prompts::clear_done(&r, &args).unwrap(),
        &queue("", r#","deleted":1,"skipped":2"#),
    );
    assert_eq!(
        r.trace(),
        ["meta", "clear_done", "prompts", "prompts", "meta", "steers"]
    );
    r.intervene("clear_done", "UPDATE meta SET generation=8");
    answer(
        prompts::clear_done(&r, &args).unwrap(),
        r#"{"done":false,"refusal":"stale_generation","generation":8}"#,
    );
    assert_eq!(r.trace(), ["meta", "clear_done", "meta"]);
}

#[test]
fn reads_and_generation_are_separate_snapshots() {
    let r = Room::new("snapshots");
    r.store.writing(|_| Ok(())).unwrap();
    r.intervene("set_keep_going", "UPDATE meta SET generation=2");
    let args = argument(
        r#"{"thread_id":"11111111-1111-4111-8111-111111111111","count":3,"generation":0}"#,
    );
    let on = r#"{"thread_id":"11111111-1111-4111-8111-111111111111","count":3,"used":0,"armed_at":1800000001.0,"state":"on","reason":null,"finished_at":null,"allowed":3}"#;
    answer(keepgoing::set_one(&r, &args).unwrap(), &kept(on, 2));
    r.intervene(
        "meta",
        "BEGIN IMMEDIATE; DELETE FROM keep_going; UPDATE meta SET generation=3; COMMIT",
    );
    answer(keepgoing::view(&r).unwrap(), &kept(on, 3));
    answer(keepgoing::view(&r).unwrap(), &kept("", 3));

    let q = queued("readback");
    q.intervene(
        "meta",
        "BEGIN IMMEDIATE; DELETE FROM prompts; UPDATE meta SET generation=4; COMMIT",
    );
    answer(
        prompts::view(&q).unwrap(),
        &queue(WAITING, "").replace(r#""generation":0"#, r#""generation":4"#),
    );
    assert!(prompts::counts(&q).is_empty());
}

#[test]
fn the_newest_twenty_are_live_and_history_can_change_between_reads() {
    let r = Room::new("limit");
    let mut expected = Vec::new();
    for i in 0..21 {
        let key = format!("{i:064x}");
        r.store
            .run_started(
                &text(&key),
                &text("headless_run"),
                &text(THREAD),
                &int(i),
                &int(99),
            )
            .unwrap();
        if i > 0 {
            expected.push(json::from_str(&format!(r#"{{"interruption_id":"{key}","capability":"headless_run","started_at":{i}.0,"ends_by":99.0,"stopping":false}}"#)).unwrap());
        }
    }
    expected.reverse();
    assert_eq!(surfaces::runs(&r), expected);
    r.faults.set("runs", true);
    assert!(surfaces::runs(&r).is_empty());
    r.faults.set("runs", false);
    r.intervene(
        "runs",
        "UPDATE headless_runs SET ended_at=60,end='completed'",
    );
    assert!(surfaces::rows(&r).unwrap().is_empty());
    assert!(surfaces::runs(&r).is_empty());
}

/// A claim given back takes its unit out of the ledger. Nothing was pruned, so the report still tells every claim.
#[test]
fn a_refunded_claim_hides_nothing_from_the_report() {
    use car_adv_control::report::{evidence::Reach, records};
    use car_adv_store::ledger::{Answer, ClaimLedger};
    use runtime::NOW;
    let r = Room::new("refunded");
    let s = &r.store;
    let key = text(KEY);
    assert!(
        s.add_continuation(
            &key,
            &text("empty_response"),
            &text("empty_response"),
            &text(THREAD),
            &text("once"),
            &int(0),
            &int(1),
            &Value::Float(NOW),
        )
        .unwrap()
    );
    r.writer(
        "INSERT INTO arming(capability,state,since,actor) VALUES('empty_response','armed',1,'dashboard')",
    );
    let mut core = rusqlite::Connection::open_in_memory().unwrap();
    core.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,attempt_count,submitted_at,last_claim_at)").unwrap();
    assert!(s.attach(&core).unwrap());
    let reach = |now| records::ledger(&s.paths, now).unwrap().2;
    let mut claim = |at| {
        let tx = core.transaction().unwrap();
        let row = Map::from_iter([
            ("record_id".into(), key.clone()),
            ("thread_id".into(), text(THREAD)),
            ("phase".into(), text("claim")),
        ]);
        let answer = ClaimLedger { state: s }.record_in(&tx, &row, at, || None);
        tx.commit().unwrap();
        assert_eq!(answer.unwrap(), Answer::Defer);
    };
    for back in [NOW, NOW + 100., NOW + 300.] {
        claim(back);
        assert_eq!(reach(back), Reach::All);
        s.continuation_moved(&key, &text("released"), &Value::Float(back), &Value::Null)
            .unwrap()
            .unwrap();
        assert_eq!(reach(back), Reach::All);
    }
    claim(NOW + 1000.);
    assert_eq!(reach(NOW + 1000.), Reach::All);
    // What was really pruned still bounds it, a refund beside it or not.
    r.writer("DELETE FROM spend");
    assert!(matches!(reach(NOW + 1000.), Reach::From(_)));
}
