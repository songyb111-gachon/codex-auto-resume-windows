//! A capability as a script has it (test seam): every hook takes anything and answers anything, as the reference's
//! classes do. [`AnyCode`] is what a script writes, [`Loose`] makes a code of it the runtime can hold, and [`Asked`]
//! asks any code - a script's, or a shipped one - with values where the point has types of its own. A shipped code is
//! asked in those types: a record that is none reads as an empty one, and gates that are none as no gates at all.

use std::cell::RefCell;
use std::rc::Rc;

use car_machine::domain::record::RecordRef;
use car_machine::json::{Int, Map, NULL, Str, Value};
use car_policy::classify::gates::Vector;
use car_policy::plug::answers::{QueuedRoute, Unloaded};
use car_policy::plug::{
    AdmissionDecision, Alternative, Answer, Channel, DeliveryDecision, DeliveryQuestion,
    FailureFacts, GateDecision, GateQuestion, Movement, NoticeFacts, OutcomeDecision,
    OutcomeQuestion, Point, PowerAnswer, PowerFacts, ScheduleDecision, ScheduleQuestion,
    SenderQuestion, StartRequest, StartRoute, SupervisionDecision, SupervisionFacts, TextQuestion,
    UnloadedQuestion, VerifyDecision, VerifyQuestion, View,
};

use super::{Binding, Carried, Code, Raised, Reply, Said, Spoke, Taken, Told};
use crate::runtime::HookResult;
use crate::vocabulary::ArmingWarning;

/// A script's code: the hooks as the reference names them. One it does not write raises, as a missing attribute does;
/// an optional one it does not write is none.
pub trait AnyCode: Send {
    fn records(&mut self, _view: &dyn View) -> Spoke {
        Err(Raised::missing())
    }
    fn gate(&mut self, _name: &Value, _record: &Value, _facts: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn text(&mut self, _record: &Value, _text: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn sender(&mut self, _record: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn outcome(&mut self, _record: &Value, _outcome: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn schedule(&mut self, _record: &Value, _due: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn tick(&mut self, _view: &dyn View) -> Spoke {
        Err(Raised::missing())
    }
    fn start_route(&mut self, _request: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn partition(&mut self, _records: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn supervise(&mut self, _facts: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn delivery(&mut self, _record: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn unloaded(&mut self, _record: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn admission(&mut self, _failure: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn sessions(&mut self) -> Spoke {
        Err(Raised::missing())
    }
    fn eligibility(&mut self) -> Spoke {
        Err(Raised::missing())
    }
    fn notice(&mut self, _facts: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn power(&mut self, _facts: &Value) -> Spoke {
        Err(Raised::missing())
    }
    fn resident(&mut self, _view: &dyn View) -> Spoke {
        Err(Raised::missing())
    }
    fn verify(&mut self, _record: &Value) -> Spoke {
        Ok(Said::Defer)
    }

    fn bind(&mut self, _binding: Binding) -> Told {
        None
    }
    fn rule_for(&mut self, _facts: &Value, _answer: &Value) -> Option<Result<Value, Raised>> {
        None
    }
    fn taken(
        &mut self,
        _point: Point,
        _answer: &Value,
        _arguments: &[&Value],
    ) -> Option<Result<Value, Raised>> {
        None
    }
    fn carries(&mut self, _word: &Value) -> Option<Result<Value, Raised>> {
        None
    }
    fn not_taken(&mut self, _record: &Value) -> Told {
        None
    }
    fn holds(&mut self, _record: &Value) -> Option<Result<Value, Raised>> {
        None
    }
    fn watched_due(&mut self, _view: &dyn View) -> Option<Spoke> {
        None
    }
    fn words_sent(&mut self, _record: &Value) -> Told {
        None
    }
    fn moved(&mut self, _record: &Value, _state: &str) -> Told {
        None
    }
    fn taking_back(&mut self, _record: &Value) -> Option<bool> {
        None
    }
    fn acted_when_told(&mut self, _told: Box<dyn FnOnce() + Send>) -> Told {
        None
    }
    fn tend(&mut self, _view: &dyn View) -> Option<Spoke> {
        None
    }
    fn images_of(&mut self, _record: &Value) -> Option<Spoke> {
        None
    }

    fn as_any(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }
}

/// A script's code as the runtime holds one. What it says at a point that has a type of its own is that type's
/// answer, or DEFER, which is what an answer core does not take comes to.
pub struct Loose<T>(pub T);

fn decision<D: TryFrom<Alternative>>(said: Said) -> Answer<D> {
    said.text()
        .and_then(Alternative::parse)
        .map_or(Answer::Defer, Answer::Is)
        .decision()
}

fn text(value: Option<&Value>) -> Option<Str> {
    match value {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    }
}

impl<T: AnyCode + 'static> Code for Loose<T> {
    fn records(&mut self, view: &dyn View) -> Spoke {
        self.0.records(view)
    }
    fn gate(&mut self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        self.0
            .gate(&q.name.into(), q.record.as_value(), &q.gate_values())
            .map(decision)
    }
    fn text(&mut self, q: TextQuestion<'_>) -> Reply<Str> {
        let words = Value::Str(q.text.clone());
        let said = self.0.text(q.record.as_value(), &words)?;
        Ok(text(said.to_value().as_ref()).map_or(Answer::Defer, Answer::Is))
    }
    fn sender(&mut self, q: SenderQuestion<'_>) -> Reply<Box<dyn Channel>> {
        Ok(match self.0.sender(q.record.as_value())? {
            Said::Channel(channel) => Answer::Is(channel),
            _ => Answer::Defer,
        })
    }
    fn outcome(&mut self, q: OutcomeQuestion<'_>) -> Reply<OutcomeDecision> {
        self.0
            .outcome(q.record.as_value(), &q.outcome.into())
            .map(decision)
    }
    fn schedule(&mut self, q: ScheduleQuestion<'_>) -> Reply<ScheduleDecision> {
        self.0
            .schedule(q.record.as_value(), &q.due_value())
            .map(decision)
    }
    fn tick(&mut self, view: &dyn View) -> Spoke {
        self.0.tick(view)
    }
    fn start_route(&mut self, q: StartRequest<'_>) -> Reply<Box<dyn StartRoute>> {
        Ok(match self.0.start_route(q.fields)? {
            Said::StartRoute(route) => Answer::Is(route),
            _ => Answer::Defer,
        })
    }
    fn partition(&mut self, records: &Value) -> Spoke {
        self.0.partition(records)
    }
    fn supervise(&mut self, q: SupervisionFacts<'_>) -> Reply<SupervisionDecision> {
        self.0.supervise(q.fields).map(decision)
    }
    fn delivery(&mut self, q: DeliveryQuestion<'_>) -> Reply<DeliveryDecision> {
        self.0.delivery(q.record.as_value()).map(decision)
    }
    fn unloaded(&mut self, q: UnloadedQuestion<'_>) -> Reply<Unloaded> {
        Ok(match self.0.unloaded(q.record.as_value())? {
            Said::Route(route) => Answer::Is(Unloaded::Route(route)),
            said => decision(said).map(Unloaded::Queued),
        })
    }
    fn admission(&mut self, q: FailureFacts<'_>) -> Reply<AdmissionDecision> {
        self.0.admission(q.record.as_value()).map(decision)
    }
    fn sessions(&mut self) -> Spoke {
        self.0.sessions()
    }
    fn eligibility(&mut self) -> Spoke {
        self.0.eligibility()
    }
    fn notice(&mut self, q: NoticeFacts<'_>) -> Reply<()> {
        Ok(match self.0.notice(q.fields)? {
            Said::Defer => Answer::Defer,
            _ => Answer::Is(()),
        })
    }
    fn power(&mut self, q: PowerFacts<'_>) -> Reply<PowerAnswer> {
        let said = self.0.power(q.fields)?.to_value();
        Ok(said
            .and_then(|said| PowerAnswer::candidate(&said))
            .map_or(Answer::Defer, Answer::Is))
    }
    fn resident(&mut self, view: &dyn View) -> Spoke {
        self.0.resident(view)
    }
    fn verify(&mut self, q: VerifyQuestion<'_>) -> Reply<VerifyDecision> {
        self.0.verify(&q.with_clock()).map(decision)
    }

    fn bind(&mut self, binding: Binding) -> Told {
        self.0.bind(binding)
    }
    fn rule_for(
        &mut self,
        q: FailureFacts<'_>,
        said: AdmissionDecision,
    ) -> Option<Result<Option<Int>, Raised>> {
        let word = Alternative::from(said).as_str().into();
        let rule = self.0.rule_for(q.record.as_value(), &word)?;
        Some(rule.map(|rule| match &rule {
            Value::Int(rule) => Some(rule.clone()),
            _ => None,
        }))
    }
    fn taken(&mut self, q: GateQuestion<'_>, said: GateDecision) -> Option<Result<Taken, Raised>> {
        let word = Alternative::from(said).as_str().into();
        let args = [&q.name.into(), q.record.as_value(), &q.gate_values()];
        let kept = self.0.taken(Point::Gates, &word, &args)?;
        Some(kept.map(|kept| {
            let Value::Object(kept) = &kept else {
                return Taken::default();
            };
            Taken {
                code: text(kept.get("code")),
                sample: kept.get("sample").and_then(|sample| match sample {
                    Value::Object(sample) => Some(sample.clone()),
                    _ => None,
                }),
            }
        }))
    }
    fn carries(&mut self, earlier: QueuedRoute) -> Option<Result<Carried, Raised>> {
        let word = Alternative::from(earlier).as_str().into();
        let why = self.0.carries(&word)?;
        Some(why.map(|why| match why {
            Value::Bool(true) => Carried::Together,
            why => {
                Carried::Apart(text(Some(&why)).and_then(|why| ArmingWarning::parse(why.as_str()?)))
            }
        }))
    }
    fn not_taken(&mut self, record: RecordRef<'_>) -> Told {
        self.0.not_taken(record.as_value())
    }
    fn holds(&mut self, record: RecordRef<'_>) -> Option<Result<bool, Raised>> {
        let held = self.0.holds(record.as_value())?;
        Some(held.map(|held| matches!(held, Value::Bool(true))))
    }
    fn watched_due(&mut self, view: &dyn View) -> Option<Spoke> {
        self.0.watched_due(view)
    }
    fn words_sent(&mut self, record: RecordRef<'_>) -> Told {
        self.0.words_sent(record.as_value())
    }
    fn moved(&mut self, q: Movement<'_>) -> Told {
        self.0.moved(q.record.as_value(), q.state.as_str())
    }
    fn taking_back(&mut self, record: RecordRef<'_>) -> Option<bool> {
        self.0.taking_back(record.as_value())
    }
    fn acted_when_told(&mut self, told: Box<dyn FnOnce() + Send>) -> Told {
        self.0.acted_when_told(told)
    }
    fn tend(&mut self, view: &dyn View) -> Option<Spoke> {
        self.0.tend(view)
    }
    fn pictured(&mut self, record: RecordRef<'_>) -> Option<Result<bool, Raised>> {
        let images = self.0.images_of(record.as_value())?;
        Some(images.map(|images| images.truthy()))
    }

    fn any_code(&mut self) -> Option<&mut dyn AnyCode> {
        Some(&mut self.0)
    }
    fn as_any(&mut self) -> Option<&mut dyn std::any::Any> {
        self.0.as_any()
    }
}

/// Any code asked as a script asks it.
pub struct Asked<'a>(pub &'a mut dyn Code);

pub(crate) fn said<D: Into<Alternative>>(reply: Reply<D>) -> Spoke {
    Ok(match reply? {
        Answer::Is(word) => Said::Word(word.into()),
        Answer::Defer => Said::Defer,
    })
}

/// `ask` with `value` as a record, an empty one where it is none.
pub(crate) fn on_record<R>(value: &Value, ask: impl FnOnce(RecordRef<'_>) -> R) -> R {
    let none = Value::Object(Map::new());
    let record = RecordRef::from_value(value).or_else(|| RecordRef::from_value(&none));
    ask(record.expect("an object is a record"))
}

fn on_gate<R>(args: &[&Value], ask: impl FnOnce(GateQuestion<'_>) -> R) -> R {
    let arg = |index: usize| args.get(index).copied().unwrap_or(&NULL);
    let gates: Vector = GateQuestion::read_gates(arg(2)).unwrap_or_default();
    let name = text(Some(arg(0))).unwrap_or_else(|| Str::from(""));
    on_record(arg(1), |record| {
        ask(GateQuestion::new(
            name.as_str().unwrap_or_default(),
            record,
            &gates,
        ))
    })
}

impl Asked<'_> {
    pub fn gate(&mut self, name: &Value, record: &Value, facts: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.gate(name, record, facts),
            None => said(on_gate(&[name, record, facts], |q| self.0.gate(q))),
        }
    }
    pub fn text(&mut self, record: &Value, words: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.text(record, words);
        }
        let Some(words) = text(Some(words)) else {
            return Ok(Said::Defer);
        };
        let said = on_record(record, |record| {
            self.0.text(TextQuestion::new(record, &words))
        })?;
        Ok(match said {
            Answer::Is(words) => Said::Value(Value::Str(words)),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn sender(&mut self, record: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.sender(record);
        }
        Ok(
            match on_record(record, |record| self.0.sender(record.into()))? {
                Answer::Is(channel) => Said::Channel(channel),
                Answer::Defer => Said::Defer,
            },
        )
    }
    pub fn outcome(&mut self, record: &Value, outcome: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.outcome(record, outcome);
        }
        let word = text(Some(outcome)).unwrap_or_else(|| Str::from(""));
        let word = word.as_str().unwrap_or_default();
        said(on_record(record, |record| {
            self.0.outcome(OutcomeQuestion::new(record, word))
        }))
    }
    pub fn schedule(&mut self, record: &Value, due: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.schedule(record, due),
            None => said(on_record(record, |record| {
                self.0.schedule(ScheduleQuestion::from_due(record, due))
            })),
        }
    }
    pub fn start_route(&mut self, request: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.start_route(request);
        }
        Ok(match self.0.start_route(request.into())? {
            Answer::Is(route) => Said::StartRoute(route),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn partition(&mut self, records: &Value) -> Spoke {
        self.0.partition(records)
    }
    pub fn supervise(&mut self, facts: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.supervise(facts),
            None => said(self.0.supervise(facts.into())),
        }
    }
    pub fn delivery(&mut self, record: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.delivery(record),
            None => said(on_record(record, |record| self.0.delivery(record.into()))),
        }
    }
    pub fn unloaded(&mut self, record: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.unloaded(record);
        }
        Ok(
            match on_record(record, |record| self.0.unloaded(record.into()))? {
                Answer::Is(Unloaded::Route(route)) => Said::Route(route),
                Answer::Is(Unloaded::Queued(word)) => Said::Word(word.into()),
                Answer::Defer => Said::Defer,
            },
        )
    }
    pub fn admission(&mut self, failure: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.admission(failure),
            None => said(on_record(failure, |facts| self.0.admission(facts.into()))),
        }
    }
    pub fn notice(&mut self, facts: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.notice(facts);
        }
        Ok(match self.0.notice(facts.into())? {
            Answer::Is(()) => Said::Value(Point::Notice.as_str().into()),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn power(&mut self, facts: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.power(facts);
        }
        Ok(match self.0.power(facts.into())? {
            Answer::Is(answer) => Said::Value(answer.into_value()),
            Answer::Defer => Said::Defer,
        })
    }
    /// A record with no clock of its own is asked with this moment.
    pub fn verify(&mut self, record: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.verify(record);
        }
        let now = VerifyQuestion::from_told(record).map_or_else(
            || {
                std::time::UNIX_EPOCH
                    .elapsed()
                    .map_or(0.0, |since| since.as_secs_f64())
            },
            |q| q.now,
        );
        said(on_record(record, |record| {
            self.0.verify(VerifyQuestion::new(record, now))
        }))
    }

    pub fn rule_for(&mut self, facts: &Value, answer: &Value) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.rule_for(facts, answer);
        }
        let word = text(Some(answer))?;
        let word = AdmissionDecision::try_from(Alternative::parse(word.as_str()?)?).ok()?;
        let rule = on_record(facts, |facts| self.0.rule_for(facts.into(), word))?;
        Some(rule.map(|rule| rule.map_or(Value::Null, Value::Int)))
    }
    pub fn taken(
        &mut self,
        point: Point,
        answer: &Value,
        arguments: &[&Value],
    ) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.taken(point, answer, arguments);
        }
        let word = text(Some(answer))?;
        let word = GateDecision::try_from(Alternative::parse(word.as_str()?)?).ok()?;
        let taken = on_gate(arguments, |q| self.0.taken(q, word))?;
        Some(taken.map(|taken| {
            let mut kept = Map::new();
            if let Some(code) = taken.code {
                kept.insert("code".into(), Value::Str(code));
            }
            if let Some(sample) = taken.sample {
                kept.insert("sample".into(), Value::Object(sample));
            }
            Value::Object(kept)
        }))
    }
    pub fn not_taken(&mut self, record: &Value) -> Told {
        match self.0.any_code() {
            Some(code) => code.not_taken(record),
            None => on_record(record, |record| self.0.not_taken(record)),
        }
    }
    pub fn holds(&mut self, record: &Value) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.holds(record);
        }
        let held = on_record(record, |record| self.0.holds(record))?;
        Some(held.map(Value::Bool))
    }

    pub fn carries(&mut self, word: &Value) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.carries(word);
        }
        let route = QueuedRoute::try_from(Alternative::parse(text(Some(word))?.as_str()?)?).ok()?;
        Some(self.0.carries(route)?.map(|carried| match carried {
            Carried::Together => Value::Bool(true),
            Carried::Apart(why) => why.map_or(Value::Null, |why| Value::Str(why.as_str().into())),
        }))
    }
    pub fn images_of(&mut self, record: &Value) -> Option<Spoke> {
        if let Some(code) = self.0.any_code() {
            return code.images_of(record);
        }
        let pictured = on_record(record, |record| self.0.pictured(record))?;
        Some(pictured.map(|pictured| Said::Value(Value::Bool(pictured))))
    }
    pub fn words_sent(&mut self, record: &Value) -> Told {
        match self.0.any_code() {
            Some(code) => code.words_sent(record),
            None => on_record(record, |record| self.0.words_sent(record)),
        }
    }

    /// The hook of `point`, called with the point's arguments.
    pub fn hook(&mut self, point: Point, args: &[&Value]) -> Spoke {
        let arg = |index: usize| args.get(index).copied().unwrap_or(&NULL);
        match point {
            Point::Gates => self.gate(arg(0), arg(1), arg(2)),
            Point::Text => self.text(arg(0), arg(1)),
            Point::Sender => self.sender(arg(0)),
            Point::Outcome => self.outcome(arg(0), arg(1)),
            Point::Schedule => self.schedule(arg(0), arg(1)),
            Point::Delivery => self.delivery(arg(0)),
            Point::Unloaded => self.unloaded(arg(0)),
            Point::Admission => self.admission(arg(0)),
            Point::StartRoute => self.start_route(arg(0)),
            Point::Supervision => self.supervise(arg(0)),
            Point::Notice => self.notice(arg(0)),
            Point::Power => self.power(arg(0)),
            Point::Verify => self.verify(arg(0)),
            _ => Err(Raised::missing()),
        }
    }
}

/// A test's `_send_again` in car-adv's own one's place: the record and the states, its answer (None: none answers).
pub type SendAgain = Rc<dyn Fn(&Value, &crate::arming::States) -> HookResult<Option<Said>>>;

thread_local! {
    /// The reference runtime's private `_send_again` as a test replaced it (`patch.object(runtime, "_send_again",
    /// side_effect=...)`), asked at P7 in the runtime's own one's place while [`send_again_replaced`] holds it.
    static SEND_AGAIN: RefCell<Option<SendAgain>> = const { RefCell::new(None) };
}

/// `body` with `replaced` asked in the runtime's `send_again`'s place at P7.
pub fn send_again_replaced<R>(replaced: SendAgain, body: impl FnOnce() -> R) -> R {
    struct Restore(Option<SendAgain>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            SEND_AGAIN.with(|held| *held.borrow_mut() = before);
        }
    }
    let _restore = Restore(SEND_AGAIN.with(|held| held.borrow_mut().replace(replaced)));
    body()
}

/// The replacement held now, if one is.
pub(crate) fn sends_again() -> Option<SendAgain> {
    SEND_AGAIN.with(|held| held.borrow().clone())
}
