use super::world::{NOW, Script, object};
use car_engine::storeview::StoreView;
use car_machine::domain::record::Record;
use car_machine::domain::states::RecordState;
use car_machine::json::Value::{self, Array, Null};
use car_policy::plug::View;

#[test]
fn a_view_reads_each_answer_once_in_its_own_home() {
    let store = Script::default();
    let view = StoreView::new(&store, NOW, Some((1.5, vec![Null])), "here");
    assert!(!view.watch_only());
    assert_eq!(view.now(), NOW);
    let read = view.usage_reading().unwrap();
    assert_eq!((read.at, read.windows), (1.5, vec![Null]));
    assert_eq!(view.read_record("a").unwrap(), None);
    store.set("get", Err("StoreError"));
    assert_eq!(view.read_record("b").unwrap_err().class(), "StoreError");
    let here = object(vec![("home_key", "here".into()), ("extra", Null)]);
    store.set(
        "claimed",
        Ok(Array(vec![
            object(vec![]),
            object(vec![("home_key", "".into())]),
            here.clone(),
        ])),
    );
    let claimed = view.read_claimed("t").unwrap();
    let claimed: Vec<_> = claimed.iter().map(Record::as_value).collect();
    assert_eq!(claimed, [&here]);
    assert_eq!(view.read_records(&[RecordState::Queued]).unwrap(), []);
    let settings = object(vec![("enabled", Null), ("poll_seconds", "odd".into())]);
    store.set("settings", Ok(settings.clone()));
    assert_eq!(view.read_settings().unwrap().as_value(), &settings);
    let claims = vec![Null, true.into(), 0.into(), Value::Float(2.5)];
    store.set("recent_claims", Ok(Array(claims.clone())));
    let found = view.read_claims("t", 3.0).unwrap();
    let found: Vec<_> = found.iter().map(|claim| claim.to_value()).collect();
    assert_eq!(found, claims);
    assert_eq!(view.read_claim_count("t", 3.0).unwrap(), 0);
    assert_eq!(view.read_others_in_flight("t", "k").unwrap(), 0);
    store.set("thread_enabled", Ok(false.into()));
    assert!(!view.read_thread_enabled("t").unwrap());
    store.set("thread_enabled", Err("PermissionError"));
    let refused = view.read_thread_enabled("t").unwrap_err();
    assert_eq!(refused.class(), "PermissionError");
    assert_eq!(
        *store.said.lock().unwrap(),
        [
            "get(a)",
            "get(b)",
            "claimed(t)",
            "records(1,Some(\"here\"))",
            "settings()",
            "recent_claims(t,3)",
            "recent_claim_count(t)",
            "others_in_flight(t,k)",
            "thread_enabled(t)",
            "thread_enabled(t)",
        ]
    );
}

#[test]
fn view_types_preserve_missing_odd_refused_and_failed_reads() {
    use car_machine::lax::FaultKind;
    struct Empty;
    impl View for Empty {}
    assert_eq!(
        Empty.read_record("a").unwrap_err().kind(),
        Some(FaultKind::MissingAttribute)
    );
    let store = Script::default();
    let view = StoreView::new(&store, NOW, None, "");
    assert!(view.usage_reading().is_none());
    assert_eq!(view.read_record("a").unwrap(), None);
    store.set("get", Err("StoreError"));
    assert_eq!(
        view.read_record("a").unwrap_err().kind(),
        Some(FaultKind::Store)
    );
    store.set("thread_enabled", Ok(false.into()));
    assert!(!view.read_thread_enabled("t").unwrap());
    store.set("thread_enabled", Err("PermissionError"));
    assert_eq!(
        view.read_thread_enabled("t").unwrap_err().kind(),
        Some(FaultKind::PermissionDenied)
    );
    let claims = vec![Null, true.into(), 0.into(), Value::Float(2.5)];
    store.set("recent_claims", Ok(Array(claims.clone())));
    let found = view.read_claims("t", 3.0).unwrap();
    assert!(found[0].is_odd() && found[1].is_odd());
    assert_eq!(
        found.iter().map(|v| v.to_value()).collect::<Vec<_>>(),
        claims
    );
    let here = object(vec![("home_key", "".into())]);
    store.set("claimed", Ok(Array(vec![object(vec![]), here.clone()])));
    assert_eq!(view.read_claimed("t").unwrap()[0].as_value(), &here);
    assert!(
        view.read_records(&[RecordState::Queued])
            .unwrap()
            .is_empty()
    );
    use car_machine::domain::record::Field;
    store.set(
        "settings",
        Ok(object(vec![
            ("enabled", Null),
            ("poll_seconds", "odd".into()),
        ])),
    );
    let settings = view.read_settings().unwrap();
    assert!(matches!(settings.enabled(), Field::Null));
    assert!(matches!(settings.armed_at(), Field::Missing));
    assert!(matches!(settings.poll_seconds(), Field::Odd(_)));
    assert_eq!(store.said.lock().unwrap().len(), 8);
}
