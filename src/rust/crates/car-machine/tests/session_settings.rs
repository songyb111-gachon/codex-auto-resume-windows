use car_machine::domain::session::SessionSettings;
use car_machine::lax::Number;

#[test]
fn persisted_facts_keep_the_arming_number_and_poll_bounds() {
    for at in [Number::Int(10.into()), Number::Float(10.0)] {
        for poll in [5, 3600] {
            let facts = SessionSettings::new(true, at.clone(), poll, false).unwrap();
            assert!(facts.enabled());
            assert!(!facts.observe_only());
            assert_eq!(facts.armed_at(), &at);
            assert_eq!(facts.poll_seconds(), poll);
        }
    }
    let paused = SessionSettings::new(false, Number::Float(-0.0), 10, true).unwrap();
    assert!(paused.observe_only());
    assert!(!paused.enabled());
    assert!(matches!(paused.armed_at(), Number::Float(n) if n.is_sign_negative()));
}

#[test]
fn invalid_persisted_combinations_are_unrepresentable() {
    for at in [
        Number::Int(0.into()),
        Number::Float(-0.0),
        Number::Float(-1.0),
        Number::Float(f64::INFINITY),
        Number::Float(f64::NAN),
        Number::Int(253_402_300_800i64.into()),
    ] {
        assert!(SessionSettings::new(true, at, 10, false).is_none());
    }
    for poll in [4, 3601] {
        assert!(SessionSettings::new(false, Number::Float(0.0), poll, true).is_none());
    }
}
