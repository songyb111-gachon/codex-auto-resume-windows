//! The answers the engine takes, from a plug and from a script that answers anything.
use super::byvalue::{ByValue, Loose, Values};
use car_machine::domain::record::Record;
use car_machine::json::{Map, Value};
use car_policy::plug::*;
use std::sync::{Arc, Mutex};

fn record() -> Record {
    Record::from_row(Map::from([("extra".into(), Value::Null)]))
}

#[derive(Default, Clone)]
struct Calls(Arc<Mutex<Vec<Point>>>);
impl Calls {
    fn note(&self, p: Point) {
        self.0.lock().unwrap().push(p);
    }
    fn expect(&self, points: &[Point]) {
        assert_eq!(*self.0.lock().unwrap(), points);
    }
}
struct Legacy(Calls);
impl Values for Legacy {
    fn tick(&self, view: &dyn View) -> Hook<Box<dyn Errand>> {
        self.0.note(Point::Tick);
        assert_eq!(view.now(), 2.5);
        Ok(Answer::Defer)
    }
    fn resident(&self, view: &dyn View) -> Hook<Box<dyn Errand>> {
        self.0.note(Point::Resident);
        assert_eq!(view.now(), 2.5);
        Ok(Answer::Defer)
    }
    fn moved(&self, _: &Value, state: &str) -> Hook<()> {
        self.0.note(Point::Moved);
        assert_eq!(state, "odd");
        Ok(Answer::Is(()))
    }
    fn sessions(&self) -> Hook<Vec<Value>> {
        self.0.note(Point::Sessions);
        Ok(Answer::Is(vec!["ide".into(), "cli".into(), "ide".into()]))
    }
    fn eligibility(&self) -> Hook<Vec<Value>> {
        self.0.note(Point::Eligibility);
        Ok(Answer::Is(vec![
            "every_desktop".into(),
            Value::Array(vec![]),
        ]))
    }

    fn surface(&self, _: Surface, facts: &Value) -> Hook<Value> {
        self.0.note(Point::Surfaces);
        Ok(Answer::Is(facts.clone()))
    }
    fn power(&self, facts: &Value) -> Hook<Value> {
        self.0.note(Point::Power);
        Ok(Answer::Is(facts.clone()))
    }
    fn notice(&self, _: &Value) -> Hook<()> {
        self.0.note(Point::Notice);
        Ok(Answer::Is(()))
    }

    fn start_route(&self, _: &Value) -> Hook<Box<dyn StartRoute>> {
        self.0.note(Point::StartRoute);
        Ok(Answer::Defer)
    }
    fn start_held(&self) -> Result<Value, HookFailed> {
        self.0.note(Point::StartRoute);
        Ok(false.into())
    }
    fn supervise(&self, _: &Value) -> Hook<Alternative> {
        self.0.note(Point::Supervision);
        Ok(Answer::Is(Alternative::Restart))
    }
    fn supervise_held(&self) -> Result<Value, HookFailed> {
        self.0.note(Point::Supervision);
        Err(HookFailed)
    }
    fn admission(&self, _: &Value) -> Hook<Alternative> {
        self.0.note(Point::Admission);
        Ok(Answer::Is(Alternative::SendNow))
    }

    fn delivery(&self, _: &Value) -> Hook<Alternative> {
        Ok(Answer::Is(Alternative::Hold))
    }
    fn unloaded(&self, row: &Value) -> Hook<Unloaded> {
        self.0.note(Point::Unloaded);
        assert_eq!(row, record().as_value());
        Ok(Answer::Is(Unloaded::Route(Box::new(NamedRoute(
            self.0.clone(),
        )))))
    }
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        self.0.note(point);
        Ok(true)
    }
    fn verify(&self, row: &Value) -> Hook<Alternative> {
        self.0.note(Point::Verify);
        Ok(Answer::Is(if row == &told() {
            Alternative::NotConfirmed
        } else {
            Alternative::Hold
        }))
    }

    fn text(&self, _: &Value, text: &car_machine::json::Str) -> Hook<car_machine::json::Str> {
        self.0.note(Point::Text);
        Ok(Answer::Is(text.clone()))
    }
    fn sender(&self, _: &Value) -> Hook<Box<dyn Channel>> {
        self.0.note(Point::Sender);
        Ok(Answer::Is(Box::new(Named(self.0.clone()))))
    }

    fn gate(&self, _: &str, row: &Value, facts: &Value) -> Hook<Alternative> {
        assert_eq!(row, record().as_value());
        self.0.note(Point::Gates);
        Ok(Answer::Is(if facts == &Value::Object(Map::new()) {
            Alternative::Hold
        } else {
            Alternative::Early
        }))
    }
    fn outcome(&self, _: &Value, outcome: &str) -> Hook<Alternative> {
        self.0.note(Point::Outcome);
        if outcome == "failed" {
            Err(HookFailed)
        } else {
            Ok(Answer::Is(Alternative::Hold))
        }
    }
    fn schedule(&self, _: &Value, due: &Value) -> Hook<Alternative> {
        self.0.note(Point::Schedule);
        Ok(Answer::Is(if due == &Value::Null {
            Alternative::Early
        } else {
            Alternative::Resend
        }))
    }
}

#[test]
fn a_wrong_word_and_an_ignored_answer_are_not_failures() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Loose(Legacy(calls.clone()))));
    let row = record();
    let r = row.as_value();
    assert_eq!(
        plug.gate("g", r, &Value::Object(Map::new())),
        Answer::Is(Alternative::Hold)
    );
    let gates = car_machine::json::from_str(r#"{"g":["PASS","ok"]}"#).unwrap();
    assert_eq!(plug.gate("g", r, &gates), Answer::Defer);
    assert_eq!(plug.gate("g", r, &Value::Null), Answer::Defer);
    assert_eq!(plug.outcome(r, "ok"), Answer::Defer);
    assert_eq!(
        plug.schedule(r, &Value::Null),
        Answer::Is(Alternative::Early)
    );
    assert_eq!(
        plug.schedule(r, &false.into()),
        Answer::Is(Alternative::Resend)
    );
    assert_eq!(plug.failures(), 0);
    assert_eq!(plug.outcome(r, "failed"), Answer::Defer);
    assert_eq!(plug.failures(), 1);
    calls.expect(&[
        Point::Gates,
        Point::Gates,
        Point::Outcome,
        Point::Schedule,
        Point::Schedule,
        Point::Outcome,
    ]);
}

struct Typed(Calls);
impl Plug for Typed {
    fn tick_question(&self, q: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        self.0.note(Point::Tick);
        assert_eq!(q.view.now(), 2.5);
        Ok(Answer::Defer)
    }
    fn resident_question(&self, q: ResidentQuestion<'_>) -> Hook<Box<dyn Errand>> {
        self.0.note(Point::Resident);
        assert_eq!(q.view.now(), 2.5);
        Ok(Answer::Defer)
    }
    fn movement(&self, q: Movement<'_>) -> Hook<()> {
        self.0.note(Point::Moved);
        assert!(matches!(q.state, MovementState::SessionWithdrawn));
        Ok(Answer::Is(()))
    }
    fn session_kinds(&self) -> Hook<Vec<SessionKind>> {
        self.0.note(Point::Sessions);
        Ok(Answer::Is(vec![
            SessionKind::Ide,
            SessionKind::Cli,
            SessionKind::Ide,
        ]))
    }
    fn widenings(&self) -> Hook<Vec<Widening>> {
        self.0.note(Point::Eligibility);
        Ok(Answer::Is(vec![Widening::EveryDesktop; 2]))
    }

    fn surface_question(&self, q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
        self.0.note(Point::Surfaces);
        Ok(Answer::Is(SurfaceFields::checked(q.fields).unwrap()))
    }
    fn notice_question(&self, q: NoticeFacts<'_>) -> Hook<()> {
        self.0.note(Point::Notice);
        assert_eq!(q.fields, &Value::Null);
        Ok(Answer::Is(()))
    }
    fn power_question(&self, q: PowerFacts<'_>) -> Hook<PowerAnswer> {
        self.0.note(Point::Power);
        Ok(Answer::Is(PowerAnswer::checked(q.fields).unwrap()))
    }

    fn start_request(&self, _: StartRequest<'_>) -> Hook<Box<dyn StartRoute>> {
        self.0.note(Point::StartRoute);
        Ok(Answer::Defer)
    }
    fn supervision_question(&self, _: SupervisionFacts<'_>) -> Hook<SupervisionDecision> {
        self.0.note(Point::Supervision);
        Ok(Answer::Is(SupervisionDecision::Supervise))
    }
    fn admission_question(&self, _: FailureFacts<'_>) -> Hook<AdmissionDecision> {
        self.0.note(Point::Admission);
        Ok(Answer::Is(AdmissionDecision::Admit))
    }
    fn read_start_held(&self) -> Result<Option<car_machine::json::Str>, HookFailed> {
        Ok(Some("a".into()))
    }
    fn read_supervise_held(&self) -> Result<Option<car_machine::json::Str>, HookFailed> {
        Ok(Some("b".into()))
    }

    fn delivery_question(&self, _: DeliveryQuestion<'_>) -> Hook<DeliveryDecision> {
        self.0.note(Point::Delivery);
        Ok(Answer::Is(DeliveryDecision::Silent))
    }
    fn unloaded_question(&self, _: UnloadedQuestion<'_>) -> Hook<Unloaded> {
        self.0.note(Point::Unloaded);
        Ok(Answer::Is(Unloaded::Queued(QueuedRoute::ToSession)))
    }
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        self.0.note(point);
        Ok(true)
    }
    fn verify_question(&self, q: VerifyQuestion<'_>) -> Hook<VerifyDecision> {
        self.0.note(Point::Verify);
        assert_eq!(q.now, 2.5);
        Ok(Answer::Is(VerifyDecision::NotConfirmed))
    }

    fn text_question(&self, q: TextQuestion<'_>) -> Hook<car_machine::json::Str> {
        self.0.note(Point::Text);
        Ok(Answer::Is(q.text.clone()))
    }
    fn sender_question(&self, _: SenderQuestion<'_>) -> Hook<Box<dyn Channel>> {
        self.0.note(Point::Sender);
        Ok(Answer::Is(Box::new(Named(self.0.clone()))))
    }

    fn gate_question(&self, q: GateQuestion<'_>) -> Hook<GateDecision> {
        self.0.note(Point::Gates);
        assert_eq!(q.name, "g");
        assert_eq!(q.record.as_value(), record().as_value());
        Ok(Answer::Is(GateDecision::VerifiedReset))
    }
    fn outcome_question(&self, _: OutcomeQuestion<'_>) -> Hook<OutcomeDecision> {
        self.0.note(Point::Outcome);
        Err(HookFailed)
    }
    fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Hook<ScheduleDecision> {
        self.0.note(Point::Schedule);
        assert_eq!(q.due_value(), Value::Bool(false));
        Ok(Answer::Is(ScheduleDecision::SendNow))
    }
}

#[test]
fn each_question_reaches_the_typed_provider_once() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Typed(calls.clone())));
    let row = record();
    let r = row.as_value();
    assert_eq!(
        plug.gate("g", r, &Value::Object(Map::new())),
        Answer::Is(Alternative::VerifiedReset)
    );
    assert_eq!(plug.outcome(r, "ok"), Answer::Defer);
    assert_eq!(
        plug.schedule(r, &false.into()),
        Answer::Is(Alternative::SendNow)
    );
    assert_eq!(plug.failures(), 1);
    calls.expect(&[Point::Gates, Point::Outcome, Point::Schedule]);
}

struct Named(Calls);
impl Channel for Named {
    fn send(&self, _: &str, _: &car_machine::json::Str, _: Option<&str>, _: Still) -> Value {
        unreachable!()
    }
    fn pools(&self) -> Result<bool, HookFailed> {
        self.0.note(Point::Sender);
        Err(HookFailed)
    }
}

#[test]
fn odd_words_survive_and_a_failed_pool_check_keeps_the_channel() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Loose(Legacy(calls.clone()))));
    let row = record();
    let text = car_machine::json::Str::from_wide(&[0xd800]);
    assert_eq!(plug.text(row.as_value(), &text), Answer::Is(text));
    assert!(matches!(
        plug.sender(row.as_value()),
        Sender::Channel {
            concurrent: false,
            ..
        }
    ));
    assert_eq!(plug.failures(), 0);
    calls.expect(&[Point::Text, Point::Sender, Point::Sender]);
}

#[test]
fn the_typed_channel_is_consulted_and_checked_once() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Typed(calls.clone())));
    let row = record();
    assert_eq!(
        plug.text(row.as_value(), &"x".into()),
        Answer::Is("x".into())
    );
    assert!(matches!(
        plug.sender(row.as_value()),
        Sender::Channel {
            concurrent: false,
            ..
        }
    ));
    calls.expect(&[Point::Text, Point::Sender, Point::Sender]);
}

struct NamedRoute(Calls);
impl Route for NamedRoute {
    fn resume(
        &self,
        _: &str,
        _: Option<&dyn Fn() -> bool>,
        _: Option<&car_machine::json::Str>,
        _: Option<&str>,
    ) -> Value {
        unreachable!()
    }
    fn takes_words(&self) -> Result<bool, HookFailed> {
        self.0.note(Point::Unloaded);
        Err(HookFailed)
    }
}
fn told() -> Value {
    Value::Object(Map::from([("now".into(), Value::Float(2.5))]))
}

#[test]
fn a_route_check_is_separate_from_the_hook_and_verification_asks_once() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Loose(Legacy(calls.clone()))));
    let row = record();
    assert_eq!(plug.delivery(row.as_value()), Answer::Defer);
    assert!(matches!(
        plug.unloaded(row.as_value()),
        UnloadedAnswer::Defer
    ));
    assert!(matches!(plug.unloaded(&Value::Null), UnloadedAnswer::Defer));
    assert_eq!(plug.verify(&told()), Answer::Is(Alternative::NotConfirmed));
    let q = VerifyQuestion::new(row.as_ref(), 2.5);
    assert_eq!(plug.verify_question(q), Answer::Defer);
    calls.expect(&[
        Point::Unloaded,
        Point::Unloaded,
        Point::Verify,
        Point::Verify,
        Point::Verify,
        Point::Verify,
    ]);
    assert_eq!(plug.failures(), 0);
}

#[test]
fn a_typed_route_and_clock_do_not_need_a_second_lookup() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Typed(calls.clone())));
    let row = record();
    assert_eq!(
        plug.delivery(row.as_value()),
        Answer::Is(Alternative::Silent)
    );
    assert!(matches!(
        plug.unloaded(row.as_value()),
        UnloadedAnswer::Queued(QueuedRoute::ToSession)
    ));
    assert_eq!(plug.verify(&told()), Answer::Is(Alternative::NotConfirmed));
    calls.expect(&[
        Point::Delivery,
        Point::Unloaded,
        Point::Verify,
        Point::Verify,
    ]);
}

#[test]
fn raw_held_reasons_are_fresh_and_failures_are_counted_only_when_read() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Loose(Legacy(calls.clone()))));
    assert!(matches!(plug.start_route(&Value::Null), Answer::Defer));
    assert_eq!(plug.start_held(), Value::Null);
    assert_eq!(plug.read_start_held(), None);
    assert_eq!(
        plug.supervise(&Value::Null),
        Answer::Is(Alternative::Restart)
    );
    assert_eq!(plug.admission(record().as_value()), Answer::Defer);
    assert_eq!(plug.failures(), 0);
    assert_eq!(plug.read_supervise_held(), None);
    assert_eq!(plug.failures(), 1);
    calls.expect(&[
        Point::StartRoute,
        Point::StartRoute,
        Point::StartRoute,
        Point::Supervision,
        Point::Admission,
        Point::Supervision,
    ]);
}

#[test]
fn start_supervision_and_admission_have_separate_typed_answers() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Typed(calls.clone())));
    assert!(matches!(plug.start_route(&Value::Null), Answer::Defer));
    assert_eq!(plug.read_start_held(), Some("a".into()));
    assert_eq!(
        plug.supervise(&Value::Null),
        Answer::Is(Alternative::Supervise)
    );
    assert_eq!(plug.read_supervise_held(), Some("b".into()));
    assert_eq!(
        plug.admission(record().as_value()),
        Answer::Is(Alternative::Admit)
    );
    calls.expect(&[Point::StartRoute, Point::Supervision, Point::Admission]);
}

fn tasks() -> Value {
    Value::Object(Map::from([
        ("tasks".into(), "met".into()),
        ("threads".into(), Value::Array(vec![])),
    ]))
}

#[test]
fn bad_fields_and_power_defer_and_an_absent_notice_is_not_told() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Loose(Legacy(calls.clone()))));
    assert_eq!(plug.surface(Surface::Bridge, &Value::Null), Answer::Defer);
    assert_eq!(plug.surface(Surface::Bridge, &tasks()), Answer::Is(tasks()));
    assert_eq!(plug.power(&Value::Null), None);
    assert_eq!(plug.power(&tasks()), Some(tasks()));
    plug.notice(&|| None);
    plug.notice(&|| Some(Value::Null));
    calls.expect(&[
        Point::Surfaces,
        Point::Surfaces,
        Point::Power,
        Point::Power,
        Point::Power,
        Point::Power,
        Point::Notice,
        Point::Notice,
        Point::Notice,
    ]);
    assert_eq!(plug.failures(), 0);
}

#[test]
fn typed_notice_and_power_have_one_wants_check_each() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Typed(calls.clone())));
    assert_eq!(plug.surface(Surface::Status, &tasks()), Answer::Is(tasks()));
    assert_eq!(plug.power(&tasks()), Some(tasks()));
    plug.notice(&|| {
        calls.note(Point::Notice);
        Some(Value::Null)
    });
    calls.expect(&[
        Point::Surfaces,
        Point::Power,
        Point::Power,
        Point::Notice,
        Point::Notice,
        Point::Notice,
    ]);
    assert_eq!(plug.failures(), 0);
}

struct Clock;
impl View for Clock {
    fn now(&self) -> f64 {
        2.5
    }
}

#[test]
fn views_lend_the_clock_and_an_odd_member_invalidates_the_whole_list() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Loose(Legacy(calls.clone()))));
    assert!(matches!(plug.tick(&Clock), Answer::Defer));
    assert!(matches!(plug.resident(&Clock), Answer::Defer));
    plug.moved(record().as_value(), "odd");
    assert_eq!(plug.sessions(), ["cli", "ide"]);
    assert!(plug.eligibility().is_empty());
    calls.expect(&[
        Point::Tick,
        Point::Resident,
        Point::Moved,
        Point::Sessions,
        Point::Eligibility,
    ]);
    assert_eq!(plug.failures(), 0);
}

#[test]
fn typed_lists_are_ordered_by_spelling_and_a_movement_is_told_once() {
    let calls = Calls::default();
    let plug = Guarded::new(Box::new(Typed(calls.clone())));
    assert!(matches!(plug.tick(&Clock), Answer::Defer));
    assert!(matches!(plug.resident(&Clock), Answer::Defer));
    plug.moved(record().as_value(), "session_withdrawn");
    assert_eq!(plug.sessions(), ["cli", "ide"]);
    assert_eq!(plug.eligibility(), ["every_desktop"]);
    calls.expect(&[
        Point::Tick,
        Point::Resident,
        Point::Moved,
        Point::Sessions,
        Point::Eligibility,
    ]);
    assert_eq!(plug.failures(), 0);
}
