//! What the installed plug answers before a person has changed anything.
use super::*;
use car_policy::plug::{Answer, Guarded};

fn row() -> Value {
    Value::Object(Map::from([("extra".into(), Value::Null)]))
}

#[test]
fn ordinary_decisions_defer_even_with_odd_times() {
    let home = Home::new("questions");
    let plug = home.plain();
    assert!(plug.made().is_none());
    let guarded = Guarded::new(Box::new(plug));
    let row = row();
    assert_eq!(
        guarded.gate("consent", &row, &Value::Object(Map::new())),
        Answer::Defer
    );
    assert_eq!(guarded.outcome(&row, "failed"), Answer::Defer);
    for due in [Value::Null, false.into(), Value::Float(-0.0)] {
        assert_eq!(guarded.schedule(&row, &due), Answer::Defer);
    }
    assert_eq!(guarded.failures(), 0);
}

#[test]
fn ordinary_words_and_channel_stay_with_core() {
    let home = Home::new("words");
    let plug = Guarded::new(Box::new(home.plain()));
    for r in [row(), Value::Null] {
        assert_eq!(plug.text(&r, &"".into()), Answer::Defer);
        assert!(matches!(plug.sender(&r), car_policy::plug::Sender::Backend));
    }
    assert_eq!(plug.failures(), 0);
}

#[test]
fn ordinary_routes_and_verification_stay_with_core() {
    let home = Home::new("routes");
    let plug = Guarded::new(Box::new(home.plain()));
    for r in [row(), Value::Null] {
        assert_eq!(plug.delivery(&r), Answer::Defer);
        assert!(matches!(
            plug.unloaded(&r),
            car_policy::plug::UnloadedAnswer::Defer
        ));
        assert_eq!(plug.verify(&r), Answer::Defer);
    }
    assert_eq!(plug.failures(), 0);
}

#[test]
fn early_supervision_does_not_even_open_the_runtime() {
    let home = Home::new("supervision");
    let plug = home.plain();
    for phase in ["runtime", "runtime_failed"] {
        let facts = Value::Object(Map::from([("phase".into(), phase.into())]));
        let asked = plug.supervision_question((&facts).into());
        assert_eq!(asked, Ok(Answer::Defer));
        assert!(plug.made().is_none());
    }
    let plug = Guarded::new(Box::new(plug));
    assert!(matches!(plug.start_route(&row()), Answer::Defer));
    assert_eq!(plug.start_held(), Value::Null);
    assert_eq!(plug.supervise(&Value::Null), Answer::Defer);
    assert_eq!(plug.supervise_held(), Value::Null);
    assert_eq!(plug.admission(&row()), Answer::Defer);
    assert_eq!(plug.failures(), 0);
}

#[test]
fn typed_early_supervision_is_lazy_too() {
    let home = Home::new("early");
    let plug = home.plain();
    let facts = Value::Object(Map::from([("phase".into(), "runtime_failed".into())]));
    assert_eq!(
        plug.supervision_question((&facts).into()),
        Ok(Answer::Defer)
    );
    assert!(plug.made().is_none());
}

#[test]
fn an_unwanted_notice_builds_nothing_and_bad_surface_facts_defer() {
    let home = Home::new("fields");
    let plug = Guarded::new(Box::new(home.plain()));
    let made = std::cell::Cell::new(false);
    plug.notice(&|| {
        made.set(true);
        Some(row())
    });
    assert!(!made.get());
    assert_eq!(plug.power(&Value::Null), None);
    assert_eq!(
        plug.surface(car_policy::plug::Surface::Bridge, &Value::Null),
        Answer::Defer
    );
    assert_eq!(plug.failures(), 0);
}

#[test]
fn ordinary_ticks_do_not_create_an_errand_or_widen_the_session() {
    let home = Home::new("tick");
    let plug = Guarded::new(Box::new(home.plain()));
    assert!(matches!(plug.tick(&NoView), Answer::Defer));
    assert!(matches!(plug.resident(&NoView), Answer::Defer));
    plug.moved(&row(), "session_withdrawn");
    assert!(plug.sessions().is_empty());
    assert!(plug.eligibility().is_empty());
    assert_eq!(plug.failures(), 0);
}

struct Picture(Arc<Mutex<Vec<&'static str>>>);
impl Code for Picture {
    fn pictured(
        &mut self,
        _: car_machine::domain::record::RecordRef<'_>,
    ) -> Option<Result<bool, Raised>> {
        self.0.lock().unwrap().push("images");
        Some(Ok(true))
    }
    fn delivery(
        &mut self,
        _: car_policy::plug::DeliveryQuestion<'_>,
    ) -> Reply<car_policy::plug::DeliveryDecision> {
        self.0.lock().unwrap().push("delivery");
        Ok(Answer::Is(car_policy::plug::DeliveryDecision::Silent))
    }
}

#[test]
fn own_delivery_checks_pictures_before_states_and_key_presence_is_decisive() {
    use car_policy::plug::{Alternative, Sender};
    let home = Home::new("own");
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    let plug = home.plug(Arc::new(move |_, _| Some(Box::new(Picture(seen.clone())))));
    let shared = plug.runtime().clone();
    let guarded = Guarded::new(Box::new(plug));
    let own = Value::Object(Map::from([("record_id".into(), Value::Null)]));
    assert_eq!(guarded.delivery(&own), Answer::Is(Alternative::Silent));
    assert_eq!(shared.enter(|r| r.at.get()), None);
    assert!(matches!(guarded.sender(&own), Sender::Backend));
    assert_eq!(shared.enter(|r| r.at.get()), Some(NOW));
    let both = Value::Object(Map::from([
        ("record_id".into(), Value::Null),
        ("interruption_id".into(), Value::Null),
    ]));
    assert_eq!(guarded.delivery(&both), Answer::Defer);
    assert_eq!(*calls.lock().unwrap(), ["images", "delivery"]);
    assert_eq!(guarded.failures(), 0);
}
