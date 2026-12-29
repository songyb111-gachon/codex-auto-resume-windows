use super::*;

#[test]
fn concrete_selection_keeps_its_clock_and_home_checks() {
    let home = Home::new("selection");
    let store = EngineStore(
        Rc::new(Store::open(&home.0, Arc::new(Links)).unwrap()),
        None,
    );
    let key = HomeKey::new(car_machine::json::Str::from_wide(&[0xd800]));
    let calls = std::cell::Cell::new(0);
    let time = || {
        calls.set(calls.get() + 1);
        (NOW, 10.0)
    };
    for states in [&[][..], &[RecordState::Queued][..]] {
        let expected = store.records_with(states, Some(&key));
        assert_eq!(
            store.select_records(states, Some(&key), &mut |_| unreachable!()),
            expected
        );
        assert_eq!(store.followed_records(states, Some(&key), &time), expected);
        assert_eq!(calls.replace(0), 1);
        if states.is_empty() {
            assert_eq!(expected, Ok(Vec::new()));
        } else {
            assert_eq!(expected, Err(Fault::of("StoreError", "Invalid home_key")));
        }
    }
    let id = InterruptionId::lit("id");
    let columns = car_scheduler::RecordChanges::default();
    let expected = store
        .0
        .update(
            "id",
            columns.as_columns(),
            &Update {
                at: Some(NOW),
                actor: "engine".into(),
                event: None,
                flags: 0,
            },
        )
        .map_err(car_store::Error::into_fault);
    assert!(!expected.as_ref().unwrap_err().message().is_empty());
    assert_eq!(
        store.update_record(&id, &columns, Some(NOW), None, 0),
        expected
    );
}

#[test]
fn typed_refusals_reach_the_engine_with_their_original_messages() {
    use car_engine::caught::Caught;
    let home = Home::new("typed-refusal");
    let mut db = Store::open(&home.0, Arc::new(Links)).unwrap();
    db.close();
    let db = Rc::new(db);
    let store: Caught<dyn car_engine::Store> = Caught(Box::new(EngineStore(db, None)));
    let id = "a".repeat(64);
    let key = InterruptionId::new(id.as_str().into());
    let changes = RecordChanges::from_columns(Map::from([("last_error".into(), Value::Null)]));
    let proofs = Withdrawn {
        window: 30.,
        later_turn: false,
        marker_rows: 0,
        row_present: false,
        fresh: true,
        target: "waiting_retry".into(),
        next_retry_at: Some(NOW),
    };
    let closed = Fault::of("StoreError", "Store is closed");
    for fault in [
        store.session_settings().unwrap_err(),
        store.try_thread_enabled(THREAD).unwrap_err(),
        store
            .select_records(&[RecordState::Queued], None, &mut |_| false)
            .unwrap_err(),
        store
            .update_record(&key, &changes, Some(NOW), None, 0)
            .unwrap_err(),
        store
            .try_correlate(&id, THREAD, NOW, &Correlate::default())
            .unwrap_err(),
        store.try_release_withdrawn(&id, NOW, &proofs).unwrap_err(),
    ] {
        assert_eq!(fault, closed);
    }
    assert_eq!(store.settings(), Err(closed.class()));
    assert_eq!(store.thread_enabled(THREAD), Err(closed.class()));
    assert_eq!(
        store.update(&id, changes.as_columns(), Some(NOW), None, 0),
        Err(closed.class())
    );
    assert_eq!(
        store.correlate(&id, THREAD, NOW, &Correlate::default()),
        Err(closed.class())
    );
    assert_eq!(
        store.release_withdrawn(&id, NOW, &proofs),
        Err(closed.class())
    );
}
