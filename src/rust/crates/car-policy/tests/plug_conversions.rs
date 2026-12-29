//! The public vocabulary and the ordered, borrowed arguments at the overlap.
use car_machine::domain::record::{Field, NumberRef, RecordRef};
use car_machine::json::{self, Value};
use car_policy::classify::gates::Vector;
use car_policy::plug::*;

fn value(s: &str) -> Value {
    json::from_str(s).unwrap()
}
fn written(v: &Value) -> String {
    json::to_string(v, &json::Options::new()).unwrap()
}

#[test]
fn each_word_round_trips_only_at_its_own_points() {
    fn check<D: TryFrom<Alternative, Error = Alternative> + Into<Alternative>>(
        accepted: &[Alternative],
    ) {
        for &word in Alternative::ALL.iter().chain(Alternative::BETA) {
            let got = D::try_from(word).map(Into::into);
            assert_eq!(
                got,
                if accepted.contains(&word) {
                    Ok(word)
                } else {
                    Err(word)
                }
            );
        }
    }
    check::<GateDecision>(&alternatives(Point::Gates).unwrap());
    check::<AdmissionDecision>(&alternatives(Point::Admission).unwrap());
    check::<DeliveryDecision>(&alternatives(Point::Delivery).unwrap());
    check::<ClaimDecision>(&alternatives(Point::ClaimLedger).unwrap());
    check::<OutcomeDecision>(&alternatives(Point::Outcome).unwrap());
    check::<ScheduleDecision>(&alternatives(Point::Schedule).unwrap());
    check::<SupervisionDecision>(&alternatives(Point::Supervision).unwrap());
    check::<VerifyDecision>(&alternatives(Point::Verify).unwrap());
    check::<QueuedRoute>(QUEUED);
    for n in -1..=10 {
        assert_eq!(
            WorkerCount::new(n).map(WorkerCount::get),
            (2..=8).contains(&n).then_some(n)
        );
    }
    assert_eq!(WorkerCount::checked(&Value::Float(3.0)), None);
}

#[test]
fn borrowed_questions_preserve_odd_cells_order_and_prior_clock_position() {
    let row = value(
        r#"{"record_id":"own","now":-1,"phase":"start","chain":{},"takes":null,"completed_at":false}"#,
    );
    let r = RecordRef::from_value(&row).unwrap();
    let facts = FailureFacts::from(r);
    assert!(matches!(facts.chain(), Field::Present(_)));
    assert_eq!(facts.completed_at(), Field::Odd(&Value::Bool(false)));
    assert_eq!(facts.takes(), Field::Null);
    assert!(
        matches!(SupervisionFacts::from(&row).phase(),Field::Present(s) if s.as_str()==Some("start"))
    );
    assert_eq!(SupervisionFacts::from(&value("{}")).phase(), Field::Missing);
    let gates = value(r#"{"z":["PASS","ok"],"a":["WAIT","other"]}"#);
    let vector = GateQuestion::read_gates(&gates).unwrap();
    assert_eq!(
        vector,
        Vector(vec![
            ("z".into(), ("PASS".into(), "ok".into())),
            ("a".into(), ("WAIT".into(), "other".into()))
        ])
    );
    let gate = GateQuestion::new("z", r, &vector);
    assert_eq!(written(&gate.gate_values()), written(&gates));
    assert!(GateQuestion::read_gates(&value(r#"{"a":["PASS"]}"#)).is_none());
    for due in [
        "123456789123456789123456789",
        "-0.0",
        "null",
        "false",
        r#"{"odd":1}"#,
    ] {
        let raw = value(due);
        let q = ScheduleQuestion::from_due(r, &raw);
        assert_eq!(written(&q.due_value()), written(&raw));
        match raw {
            Value::Int(_) => assert!(matches!(q.due, Field::Present(NumberRef::Int(_)))),
            Value::Float(_) => assert!(matches!(q.due, Field::Present(NumberRef::Float(_)))),
            Value::Null => assert_eq!(q.due, Field::Null),
            _ => assert!(matches!(q.due, Field::Odd(v) if std::ptr::eq(v,&raw))),
        }
    }
    let told = VerifyQuestion::new(r, 12.5).with_clock();
    assert_eq!(written(&told), written(&row).replace("-1", "12.5"));
    assert_eq!(VerifyQuestion::from_told(&told).unwrap().with_clock(), told);
    assert_eq!(r.to_row()["now"], value("-1"));
    assert!(matches!(
        Movement::new(r, "handed_over").state,
        MovementState::Own(_)
    ));
    assert!(matches!(
        Movement::new(r, "session_withdrawn").state,
        MovementState::SessionWithdrawn
    ));
    let core = value(r#"{"interruption_id":"i"}"#);
    let core = RecordRef::from_value(&core).unwrap();
    assert!(matches!(
        Movement::new(core, "handed_over").state,
        MovementState::Core(_)
    ));
    for s in [
        "session_withdrawn",
        "handed_over",
        "sent",
        "queued",
        "future",
    ] {
        assert_eq!(Movement::new(core, s).state.as_str(), s);
    }
}

#[test]
fn checked_values_convert_both_ways() {
    for word in POWER_TASKS {
        let raw = value(&format!(
            r#"{{"threads":["12345678-1234-1234-1234-123456789abc","00000000-0000-0000-0000-000000000000","12345678-1234-1234-1234-123456789abc"],"tasks":"{word}"}}"#
        ));
        let expected = value(&format!(
            r#"{{"tasks":"{word}","threads":["12345678-1234-1234-1234-123456789abc","00000000-0000-0000-0000-000000000000"]}}"#
        ));
        assert_eq!(
            written(&PowerAnswer::checked(&raw).unwrap().into_value()),
            written(&expected)
        );
    }
    for invalid in [
        r#"{"threads":["x"],"tasks":"unknown"}"#,
        r#"{"tasks":"met","threads":[],"extra":0}"#,
    ] {
        assert_eq!(PowerAnswer::checked(&value(invalid)), None);
    }
    let surface = value(r#"{"z":true,"a":[null,{}]}"#);
    assert_eq!(
        written(&SurfaceFields::checked(&surface).unwrap().into()),
        written(&surface)
    );
    assert_eq!(SurfaceFields::checked(&Value::Null), None);
    for n in 2..=8 {
        let raw = Value::from(WorkerCount::new(n).unwrap());
        assert_eq!(WorkerCount::checked(&raw).unwrap().get(), n);
    }
    let sessions = ["ide".into(), "cli".into(), "ide".into()];
    assert_eq!(
        session_values(&session_kinds(&sessions)),
        vec![Value::from("cli"), Value::from("ide")]
    );
    assert!(session_kinds(&["cli".into(), value("[]")]).is_empty());
    let words = vec![Value::from("every_desktop")];
    assert_eq!(widening_values(&widenings(&words)), words);
    assert!(widenings(&["every_desktop".into(), value("false")]).is_empty());
    for &word in Alternative::ALL.iter().chain(Alternative::BETA) {
        let answer = answers::Unloaded::try_from(Unloaded::Queued(word));
        if QUEUED.contains(&word) {
            assert!(matches!(Unloaded::from(answer.unwrap()), Unloaded::Queued(q) if q==word));
        } else {
            assert!(matches!(answer,Err(q) if q==word));
        }
    }
    for raw in [Value::from("first"), Value::Null] {
        assert_eq!(held_value(held_reason(raw.clone())), raw);
    }
}

#[test]
fn first_held_reason_and_fresh_reads() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Reasons(AtomicUsize);
    impl Plug for Reasons {
        fn start_held(&self) -> Result<Value, HookFailed> {
            let reasons = ["first", "second", "third"];
            Ok(reasons[self.0.fetch_add(1, Ordering::Relaxed)].into())
        }
        fn supervise_held(&self) -> Result<Value, HookFailed> {
            Ok("supervision".into())
        }
    }
    let g = Guarded::new(Box::new(Reasons(AtomicUsize::new(0))));
    assert_eq!(g.read_start_held(), Some("first".into()));
    assert_eq!(g.read_supervise_held(), Some("supervision".into()));
    assert_eq!(g.read_start_held(), Some("second".into()));
    assert_eq!(g.start_held(), Value::from("third"));
    assert_eq!(g.failures(), 0);
}
