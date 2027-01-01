use super::*;

#[test]
fn a_failed_listing_cannot_renew_a_spent_allowance() {
    let (_folder, store) = Scratch::new("spent");
    let values = json(r#"{"keep_awake":"always","keep_awake_hours":"m15"}"#);
    let clock = Rc::new(Cell::new(NOW));
    let time = clock.clone();
    let mut waking = Waking::new(
        Box::new(Port),
        Arc::new(|| Ok(())),
        Box::new(move || time.get()),
    );
    for (seconds, listed, awake) in [
        (0., Some("waiting_reset"), true),
        (901., Some("waiting_reset"), false),
        (902., None, false),
        (903., Some("waiting_reset"), false),
        (904., Some(""), false),
        (905., Some("waiting_reset"), true),
    ] {
        clock.set(NOW + seconds);
        waking = waking.beside(Arc::new(Guarded::new(Box::new(Keeps(Mutex::new(listed))))));
        assert_eq!(
            waking
                .after(&store, &values, true, false, &|_| {})
                .unwrap()
                .is_some(),
            awake,
            "{seconds}"
        );
    }
}
