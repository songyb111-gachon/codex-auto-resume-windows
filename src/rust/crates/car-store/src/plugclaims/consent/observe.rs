use super::*;

thread_local! {
    static WINDOW: std::cell::Cell<Option<Store>> = const { std::cell::Cell::new(None) };
}

// Run the other writer on this test thread only, with the launch stamp
// committed and the confirmation transaction not yet started.
pub(in crate::plugclaims) fn after_launch() {
    if let Some(window) = WINDOW.take() {
        toggle(&window);
    }
}

fn toggle(store: &Store) {
    assert!(store.set_observe_only(true).unwrap());
    assert!(store.set_observe_only(false).unwrap());
}

#[test]
fn observing_even_briefly_withdraws_the_old_consent_only() {
    for own in [true, false] {
        let (folder, store) = scratch(&format!("observing-{own}"));
        let window = Store::open(&folder, Arc::new(NoLinks)).unwrap();
        let plug = Guarded::new(Box::new(Allows));
        let row = row();
        let claim = || assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
        let launch = || store.record_guard(&row, &plug, NOW, |yes| yes).unwrap();
        claim();
        toggle(if own { &store } else { &window });
        assert!(!launch(), "same connection: {own}");
        assert!(!launch());
        claim();
        assert!(launch());
        drop((window, store));
        drop(folder);
    }
}

#[test]
fn observing_between_launch_and_confirmation_stops_this_launch() {
    let (folder, store) = scratch("observing-at-confirm");
    let window = Store::open(&folder, Arc::new(NoLinks)).unwrap();
    let plug = Guarded::new(Box::new(Allows));
    let row = row();
    assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
    WINDOW.set(Some(window));
    let permitted = store.record_guard(&row, &plug, NOW, |yes| yes).unwrap();
    assert!(WINDOW.take().is_none());
    assert!(!permitted);
    assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
    assert!(store.record_guard(&row, &plug, NOW, |yes| yes).unwrap());
    drop(store);
    drop(folder);
}

#[test]
fn an_unrelated_commit_costs_one_snapshot_and_does_not_disable_the_plug() {
    let (folder, store) = scratch("new-snapshot");
    let window = Store::open(&folder, Arc::new(NoLinks)).unwrap();
    let plug = Guarded::new(Box::new(Allows));
    let row = row();
    assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
    window
        .set_thread_tier(
            "0a1b2c3d-0006-7000-8000-000000000043",
            &car_machine::json::Value::from("automatic"),
            NOW,
            "gui",
        )
        .unwrap();
    assert!(!store.record_guard(&row, &plug, NOW, |yes| yes).unwrap());
    assert!(store.reserve_record(&row, NOW, &plug, None).unwrap().0);
    assert!(store.record_guard(&row, &plug, NOW, |yes| yes).unwrap());
}
