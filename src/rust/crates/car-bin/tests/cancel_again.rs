//! A notification's cancel pressed again tells a recovery that is still being taken back from one that is over.

mod twin_machine;

use car_machine::json::{Map, Str, Value};
use car_store::open::Windows;
use twin_machine::{Knobs, Recording, cli, fresh, guards, machine, nothing_else_reached};

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";

#[test]
fn a_second_cancel_from_a_notification_says_whether_it_is_over() {
    let _one = twin_machine::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let place = guards("cancel-again");
    let home = fresh(&place, "home");
    let name = home.to_string_lossy().into_owned();
    let host = Knobs::new();
    let asked = machine(host.clone(), Recording::new(), car_watcher::api::null, &[]);
    let (code, out, _) = cli(&asked, &["--quiet", "--home", &name, "enable"]);
    assert_eq!(code, 0, "{out}");
    let key = "a".repeat(64);
    let store = car_store::Store::open(&home.join("config"), host.links()).unwrap();
    let row = [
        ("thread_id", Value::from(THREAD)),
        ("turn_id", "0a1b2c3d-0002-7000-8000-000000000002".into()),
        ("started_at", Value::Float(1_788_627_820.)),
        ("completed_at", Value::Float(1_788_628_349.)),
        ("ordinal", 1.into()),
        ("interruption_id", key.as_str().into()),
        ("reset_at", Value::Float(1_788_645_827.)),
        ("limit_type", "codex:primary_hint".into()),
        ("uncertain", true.into()),
    ];
    let row = Map::from_iter(row.map(|(name, value)| (Str::new(name), value)));
    let register = car_store::records::Register::default();
    assert!(store.register(&row, 1_788_628_400., &register).unwrap());
    let now = 1_788_645_828.;
    assert!(store.reserve(&key, now, &Default::default()).unwrap());
    let set = |fields: &[(&str, Value)]| {
        let fields = fields
            .iter()
            .map(|(name, value)| (Str::new(name), value.clone()));
        store
            .update(&key, &Map::from_iter(fields), &Default::default())
            .unwrap();
    };
    set(&[
        ("state", "queued".into()),
        ("submitted_at", Value::Float(now)),
    ]);
    let uri = car_surface::notice_uris::cancel_uri(&key.as_str().into());
    let press = || {
        let (code, out, _) = cli(&asked, &["--home", &name, "activate", &uri]);
        assert_eq!(code, 0, "{out}");
        out
    };
    assert!(press().contains("cancellation requested"));
    let out = press();
    assert!(
        out.contains("is still being taken back; nothing changed"),
        "{out}"
    );
    assert!(!out.contains("already finished"), "{out}");
    set(&[
        ("state", "turn_started".into()),
        (
            "recovery_turn_id",
            "0a1b2c3d-0002-7000-8000-000000000003".into(),
        ),
    ]);
    assert!(press().contains("is still being taken back"));
    set(&[("state", "stopped_by_user".into())]);
    let out = press();
    assert!(
        out.contains("had already finished; nothing changed"),
        "{out}"
    );
    nothing_else_reached(&place);
}
