use super::*;

fn delivered(core: &Core, ordinal: i64) {
    let turn = row_of(&[
        ("ordinal", Value::from(ordinal)),
        ("turn_id", "receipt".into()),
        ("starts_turn", Value::Bool(true)),
        ("client_id", "other".into()),
        ("kind", "ours".into()),
    ]);
    core.world
        .history
        .borrow_mut()
        .push((MARKER.into(), turn.clone()));
    core.world.later.borrow_mut().push(turn);
    core.world.queue.borrow_mut().clear();
}

#[test]
fn ambiguous_history_keeps_only_a_live_queue_id() {
    for duplicate in [true, false] {
        let mut core = Core::new(stub(false).0);
        core.queued(&[("recovery_client_id", "mine".into())]);
        let queue = core.world.queue.borrow().clone();
        delivered(&core, 2);
        if duplicate {
            delivered(&core, 3);
        }
        *core.world.queue.borrow_mut() = queue;
        core.world.deletes.borrow_mut().push(false);
        core.world.deletes.borrow_mut().push(false);
        core.at(1.0).at(89_000.0);
        assert_eq!(text_of(&core.row(), "queue_id"), Some(QUEUE_ID));
        core.world.queue.borrow_mut().clear();
        core.at(90_000.0);
        assert_eq!(core.state(), "submission_unknown");
        assert_eq!(get(&core.row(), "queue_id"), &Value::Null);
    }
}

#[test]
fn a_later_part_can_have_a_smaller_slot() {
    let mut core = Core::new(stub(false).0);
    core.queued(&[("ordinal", Value::from(2_i64 << 40))]);
    delivered(&core, 1_i64 << 40);
    core.at(1.0);
    assert_eq!(core.state(), "turn_started");
}

#[test]
fn a_person_before_the_receipt_in_a_higher_slot_is_seen() {
    let mut core = Core::new(stub(false).0);
    core.queued(&[]);
    core.world.later.borrow_mut().push(row_of(&[
        ("ordinal", Value::from(2_i64 << 40)),
        ("turn_id", "person".into()),
        ("kind", "foreign".into()),
    ]));
    delivered(&core, 1_i64 << 40);
    core.at(1.0);
    assert_eq!(
        core.world.correlated.borrow()[0].1.as_deref(),
        Some("continuation_after_user_turn")
    );
}

#[test]
fn a_cancel_without_a_delete_receipt_still_follows_late_delivery() {
    let mut core = Core::new(stub(false).0);
    core.queued(&[("cancel_requested", Value::Bool(true))]);
    core.world.queue.borrow_mut().clear();
    core.world.deletes.borrow_mut().push(false);
    let row = core.row();
    watch::withdraw(&mut core, &row, &[QUEUE_ID.into()], "cancel").unwrap();
    core.at(301.0);
    assert_eq!(core.state(), "submission_unknown");
    delivered(&core, 2);
    core.at(1300.0);
    assert_eq!(core.state(), "turn_started");
}
