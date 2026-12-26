mod r6_world;
use car_engine::py::{get, text_of};
use car_machine::json::Value;
use r6_world::{NOW, World, record};

fn chain(state: &str) -> World {
    let mut parent = record();
    parent.insert("state".into(), state.into());
    parent.insert("home_key".into(), "".into());
    parent.insert("interruption_id".into(), "parent".into());
    if state != "submission_unknown" {
        parent.insert("recovery_turn_id".into(), "child".into());
    }
    World {
        parent: Some(parent),
        listed: true,
        progress: Some(true),
        ..World::default()
    }
}

fn called(w: &World, name: &str) -> bool {
    w.calls.borrow().iter().any(|s| s == name)
}

#[test]
fn a_failed_marker_lookup_cannot_start_a_new_chain() {
    let mut w = chain("submission_unknown");
    w.markers_error = true;
    w.parent
        .as_mut()
        .unwrap()
        .insert("cancel_requested".into(), Value::Bool(true));
    let result = w.engine().collect();
    assert!(called(&w, "turn_markers"));
    assert!(!called(&w, "register"), "orphaned child");
    assert!(result.is_err());
    w.markers_error = false;
    w.engine().collect().unwrap();
    assert!(called(&w, "register"));
}

#[test]
fn a_child_waits_until_the_failed_turn_was_observed_for_handover() {
    let mut w = chain("turn_started");
    w.engine().collect().unwrap();
    assert!(!called(&w, "register"));
    let parent = w.parent.as_mut().unwrap();
    parent.insert("user_joined".into(), Value::Bool(true));
    parent.insert("state".into(), "handed_over".into());
    w.engine().collect().unwrap();
    assert!(called(&w, "register"));
}

#[test]
fn unreadable_progress_does_not_spend_a_childs_budget() {
    let mut w = chain("turn_completed");
    w.progress = None;
    w.engine().collect().unwrap();
    assert!(!called(&w, "register"));
    w.progress = Some(true);
    w.engine().collect().unwrap();
    assert!(called(&w, "register"));
}

#[test]
fn lag_at_the_first_look_is_durable_before_settle() {
    let w = World::default();
    let mut row = record();
    row.insert("state".into(), "withdrawn_unconfirmed".into());
    row.insert("withdraw_reason".into(), "paused".into());
    row.insert("withdraw_deleted".into(), Value::Bool(true));
    row.insert("withdrawn_at".into(), Value::Float(NOW - 1.0));
    w.current.replace(Some(row));
    w.lagging.set(true);
    let mut engine = w.engine();
    engine.observe_projections().unwrap();
    w.lagging.set(false);
    engine.watch().unwrap();
    assert_eq!(
        text_of(w.current.borrow().as_ref().unwrap(), "withdraw_reason"),
        Some("projection_stale")
    );
}

#[test]
fn missing_history_is_not_a_later_turn() {
    let mut w = World {
        missing: true,
        ..World::default()
    };
    w.current.replace(Some(record()));
    w.lagging.set(true);
    w.engine().tick().unwrap();
    assert!(!called(&w, "send"));
    assert_ne!(
        get(w.current.borrow().as_ref().unwrap(), "state"),
        &Value::from("superseded")
    );
    w.missing = false;
    w.lagging.set(false);
    w.engine().tick().unwrap();
    assert!(called(&w, "send"));
}

#[test]
fn a_failed_last_marker_read_gives_the_claim_back() {
    let w = World {
        marker_error: true,
        ..World::default()
    };
    w.current.replace(Some(record()));
    w.engine().tick().unwrap();
    assert!(called(&w, "marker_presence"));
    assert!(!called(&w, "send"));
    assert!(called(&w, "release_claim"));
}

#[test]
fn already_removed_words_cannot_be_spent_again() {
    let w = World::default();
    w.current.replace(Some(record()));
    w.once.replace(Some("Only for the first attempt".into()));
    w.engine().tick().unwrap();
    assert!(called(&w, "unchanged"));
    let sent = w.sent.borrow();
    let words = sent.as_ref().unwrap().as_str().unwrap();
    assert!(!words.contains("Only for the first attempt"));
    assert!(!called(&w, "log.once_words_sent"));
    assert!(!called(&w, "restore"));
}
