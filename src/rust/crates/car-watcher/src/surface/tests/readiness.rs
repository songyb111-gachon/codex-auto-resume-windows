use super::*;

#[test]
fn real_popup_readiness_matches_the_event_even_after_a_failed_refresh() {
    use car_surface::wire::{NotReady, PopupField};
    let mut shared = Shared::default();
    shared.adopt(&catalog());
    let now = 1_700_000_000.0;
    let mut control = SlowWrite {
        entered: std::sync::mpsc::channel().0,
        release: Mutex::new(std::sync::mpsc::channel().1),
        reads: std::sync::atomic::AtomicUsize::new(0),
        rows: None,
    };
    let check = |shared: &mut Shared, expected: Readiness| {
        let field = shared.field(now);
        assert_eq!(field.readiness, expected);
        let want = match field.readiness {
            Readiness::NeverRead => Err(NotReady::NeverRead),
            Readiness::ReadFailed => Err(NotReady::ReadFailed),
            Readiness::NoStatus => Err(NotReady::NoStatus),
            Readiness::Ready => Ok(()),
        };
        let raw = Value::Object(field.map);
        let bytes =
            car_machine::json::to_string(&raw, &car_machine::json::Options::wire()).unwrap();
        let wire = PopupField::read(car_machine::compat::loads(&bytes).unwrap()).unwrap();
        assert_eq!(wire.ready(), want);
        assert_eq!(
            car_machine::json::to_string(&wire.into_value(), &car_machine::json::Options::wire())
                .unwrap(),
            bytes
        );
    };
    check(&mut shared, Readiness::NeverRead);
    shared.read(&control, now);
    check(&mut shared, Readiness::ReadFailed);
    control.rows = Some(vec![Value::Object(Map::from([
        ("interruption_id".into(), Value::from("example")),
        ("thread_id".into(), Value::from("thread")),
        ("state".into(), Value::from("waiting_retry")),
    ]))]);
    shared.read(&control, now);
    check(&mut shared, Readiness::Ready);
    let retained = control.rows.take();
    shared.read(&control, now);
    assert!(shared.model.read_failed);
    assert_eq!(shared.model.rows, retained);
    check(&mut shared, Readiness::ReadFailed);
    let unavailable = shared.field(now).map;
    assert_eq!(unavailable.get("menus"), Some(&Value::Array(vec![])));
    control.rows = Some(Vec::new());
    shared.read(&control, now);
    check(&mut shared, Readiness::Ready);
    assert_eq!(shared.model.rows, Some(Vec::new()));
    shared.model.status = None;
    check(&mut shared, Readiness::NoStatus);
}
