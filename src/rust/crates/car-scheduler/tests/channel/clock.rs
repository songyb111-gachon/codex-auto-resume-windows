//! What is dated by when it was known, and what a clock that was set back does not make new.
use super::*;

#[test]
fn a_withdrawal_is_observed_in_full_from_its_confirmation() {
    let mut core = Core::new(Guarded::null());
    core.queued(&[("attempt_count", 1.into())]);
    core.world.enabled.set(false);
    core.world.duration.set(25.);
    core.at(1.);
    assert_eq!(core.state(), "withdrawn_unconfirmed");
    assert_eq!(get(&core.row(), "withdrawn_at"), &Value::Float(T0 + 26.));
    assert_eq!(get(&core.row(), "next_retry_at"), &Value::Float(T0 + 27.));
    core.world.enabled.set(true);
    core.world.elapsed.set(0.);
    core.at(302.).at(325.);
    assert_eq!(core.world.released.get(), 0);
    core.at(326.);
    assert_eq!(core.world.released.get(), 1);
}

#[test]
fn an_item_that_went_by_itself_is_dated_by_the_look_that_missed_it() {
    let mut core = Core::new(Guarded::null());
    core.queued(&[("cancel_requested", true.into())]);
    core.world.lock = Some(Arc::new(Mutex::new(())));
    core.world.duration.set(25.);
    core.world.deletes.borrow_mut().push(false);
    core.world
        .between
        .set(Some(|world| world.queue.borrow_mut().clear()));
    core.at(1.);
    assert_eq!(core.state(), "withdrawn_unconfirmed");
    assert_eq!(get(&core.row(), "withdraw_deleted"), &Value::Bool(false));
    assert_eq!(get(&core.row(), "withdrawn_at"), &Value::Float(T0 + 26.));
}

/// Looks each second for as long as the watch asks for that, and how many that were.
fn hurried(core: &mut Core, from: f64) -> usize {
    (0..600)
        .take_while(|second| {
            let wanted = watch::watch_needed(core).unwrap();
            core.at(from + f64::from(*second));
            wanted
        })
        .count()
}

#[test]
fn a_clock_set_back_makes_no_send_new_again() {
    for state in ["submitting", "queued"] {
        let mut core = Core::new(Guarded::null());
        let own = if state == "queued" {
            QUEUE_ID.into()
        } else {
            Value::Null
        };
        core.queued(&[("state", state.into()), ("queue_id", own)]);
        core.world.queue.borrow_mut().clear();
        core.at(1.);
        assert_eq!(core.state(), state);
        let before = core.world.writes.get();
        core.at(-86_400.);
        assert!(hurried(&mut core, -86_399.) <= 2, "{state}");
        assert!(core.world.writes.get() - before <= 2, "{state}");
        assert_eq!(core.state(), "submission_unknown");
        assert_eq!(
            text_of(&core.row(), "last_error"),
            Some("no_receipt_do_not_resend")
        );
        core.at(1_000.).at(90_000.);
        assert_eq!(core.world.released.get(), 0);
        assert_eq!(core.state(), "submission_unknown");
    }
}

#[test]
fn a_clock_set_back_leaves_a_withdrawal_to_the_ordinary_looks() {
    let mut core = receipts::withdrawn("paused", "paused", false);
    assert!(watch::watch_needed(&core).unwrap());
    let before = core.world.writes.get();
    core.at(-86_400.);
    assert_eq!(hurried(&mut core, -86_399.), 0);
    assert_eq!(core.world.writes.get(), before);
    // The whole time is still observed, as this clock tells it.
    core.at(309.);
    assert!(watch::watch_needed(&core).unwrap());
    assert_eq!(core.world.released.get(), 0);
    core.at(310.);
    assert_eq!(core.world.released.get(), 1);
}
