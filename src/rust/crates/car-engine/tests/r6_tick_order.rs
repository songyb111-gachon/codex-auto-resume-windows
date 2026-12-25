//! The complete calls in one tick, excluding the clock read that constructs the engine.
mod r6_world;
use car_machine::json::Value;
use r6_world::{NOW, World, record};

fn tick(name: &str, expected: &str) {
    let world = World {
        paused: name == "paused",
        failed: name == "failed",
        ..World::default()
    };
    if name != "empty" {
        let mut row = record();
        let delay = if name == "waiting" { 60.0 } else { 0.0 };
        row.insert("next_retry_at".into(), Value::Float(NOW + delay));
        world.current.replace(Some(row));
    }
    let mut engine = world.engine();
    engine.retiring = name == "retiring";
    world.calls.borrow_mut().clear();
    engine.tick().unwrap();
    assert_eq!(world.calls.borrow().join(" "), expected);
}
#[test]
fn empty() {
    tick(
        "empty",
        "clock usage_checks_asked records.first clock records.watch records.observe prune settings \
        set_kinds records.due clock settings corroborates latest_failures passed_over \
        log.failed_turns_seen records.due clock usage_checks_asked get.other usage_check_taken",
    )
}
#[test]
fn waiting() {
    tick(
        "waiting",
        "clock usage_checks_asked records.first projection clock clock records.watch records.observe \
        prune settings set_kinds records.due taken taken clock settings corroborates latest_failures \
        passed_over log.failed_turns_seen records.due clock settings thread_enabled clock \
        usage_checks_asked get.other usage_check_taken",
    )
}
#[test]
fn sending() {
    tick(
        "sending",
        "clock usage_checks_asked records.first projection clock clock records.watch records.observe \
        prune settings set_kinds records.due taken taken clock settings corroborates latest_failures \
        passed_over log.failed_turns_seen records.due clock settings thread_enabled engine_state \
        home_lock others_in_flight latest detect projection clock app_identity loaded session_holder \
        log.loaded foreign_queued recent_claims recent_claim_count clock usage thread_tier get \
        settings thread_enabled latest detect app_identity loaded clock words clock reserve_ledgered \
        get clock settings thread_enabled latest detect projection clock foreign_queued \
        marker_presence home_lock unchanged log.queue_submission_started send submission_guard clock \
        launch get clock clock clock update log.queued log.continuation_submitted notice.starting \
        clock usage_checks_asked get.other usage_check_taken",
    )
}
#[test]
fn paused() {
    tick(
        "paused",
        "clock usage_checks_asked records.first projection clock clock records.watch records.observe \
        prune settings log.recovery_off clock usage_checks_asked get.other usage_check_taken",
    )
}
#[test]
fn retiring() {
    tick(
        "retiring",
        "clock usage_checks_asked records.first projection clock clock records.watch records.observe \
        prune clock usage_checks_asked get.other usage_check_taken",
    )
}
#[test]
fn failed() {
    tick(
        "failed",
        "clock usage_checks_asked records.first projection clock clock records.watch records.observe \
        prune settings set_kinds records.due taken taken clock settings corroborates latest_failures \
        log.detection_unavailable_no_submission clock usage_checks_asked get.other \
        usage_check_taken",
    )
}

#[test]
fn usage_cleanup_also_runs_on_error_and_before_resuming_a_panic() {
    for panic_in_listing in [false, true] {
        let world = World {
            panic_in_listing,
            settings_error: !panic_in_listing,
            ..World::default()
        };
        let mut engine = world.engine();
        let result = car_machine::caught::catch(|| engine.tick());
        if panic_in_listing {
            assert!(result.is_err());
        } else {
            assert_eq!(result.unwrap(), Err("StoreError"));
        }
        assert!(
            world
                .calls
                .borrow()
                .join(" ")
                .ends_with("clock usage_checks_asked get.other usage_check_taken")
        );
    }
}
