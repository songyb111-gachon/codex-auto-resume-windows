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
