//! A capability as a script has it (test seam): every hook takes anything and answers anything, as the reference's
//! classes do. [`AnyCode`] is what a script writes, [`Loose`] makes a code of it the runtime can hold, and [`Asked`]
//! asks any code - a script's, or a shipped one - with values where the point has types of its own. A shipped code is
//! asked in those types: a record that is none reads as an empty one, and gates that are none as no gates at all.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use car_machine::domain::record::RecordRef;
use car_machine::json::{Int, Map, NULL, Str, Value};
use car_policy::classify::gates::Vector;
use car_policy::plug::answers::{self, QueuedRoute, Unloaded};
use car_policy::plug::{
    AdmissionDecision, Alternative, Answer, Channel, DeliveryDecision, DeliveryQuestion, Errand,
    FailureFacts, GateDecision, GateQuestion, Movement, NoticeFacts, OutcomeDecision,
    OutcomeQuestion, PartitionQuestion, Point, PowerAnswer, PowerFacts, RecordCandidates, Route,
    ScheduleDecision, ScheduleQuestion, SenderQuestion, SessionKind, StartRequest, StartRoute,
    SupervisionDecision, SupervisionFacts, TextQuestion, UnloadedQuestion, VerifyDecision,
    VerifyQuestion, View, Widening, WorkerCount, session_values, widening_values,
};

#[path = "asked.rs"]
mod asked;

use super::{Binding, Carried, Code, Raised, Reply, Taken, Told};
use crate::runtime::HookResult;
use crate::vocabulary::ArmingWarning;
pub use asked::{Asked, spoken};
pub(crate) use asked::{on_record, said};

/// What a hook said.
pub enum Said {
    /// DEFER.
    Defer,
    /// An answer word (`Alternative.X`): equal to its text, and the only answer the reference's `is` checks take.
    Word(Alternative),
    /// A plain value: a text, a number, a list (`Value::Array` is a Python list), an object.
    Value(Value),
    /// A tuple: what P2 takes as a list, and P18/P19 as a set of words.
    Tuple(Vec<Value>),
    /// A set or a frozenset: what P18/P19 take (P2 does not).
    Set(Vec<Value>),
    /// P5: the hook handed `backend` (core's BACKEND) back - core's own send.
    Backend,
    /// P5: a channel core sends through.
    Channel(Box<dyn Channel>),
    /// P16: a route core resumes the conversation with.
    Route(Box<dyn Route>),
    /// P8, P22, a run kind's `tend`: an errand core runs once, last in the tick.
    Errand(Box<dyn Errand>),
    /// P9: a route that starts the watcher outside Codex's job.
    StartRoute(Box<dyn StartRoute>),
}

impl Said {
    /// A plain value.
    pub fn value(value: impl Into<Value>) -> Said {
        Said::Value(value.into())
    }

    /// `answer == word`: the word a hook said, as a word or a text equal to one.
    pub fn text(&self) -> Option<&str> {
        match self {
            Said::Word(word) => Some(word.as_str()),
            Said::Value(Value::Str(text)) => text.as_str(),
            _ => None,
        }
    }

    /// `answer is word`.
    pub fn is(&self, word: Alternative) -> bool {
        matches!(self, Said::Word(said) if *said == word)
    }

    /// What core is handed of a plain answer: a word as its text, a value as it is; None for an object.
    pub fn to_value(&self) -> Option<Value> {
        match self {
            Said::Word(word) => Some(Value::Str(word.as_str().into())),
            Said::Value(value) => Some(value.clone()),
            _ => None,
        }
    }

    /// `bool(answer)` as Python reads it: DEFER and every object true; a value by its own truth.
    pub fn truthy(&self) -> bool {
        match self {
            Said::Value(value) => car_machine::pyval::truthy(value),
            Said::Tuple(items) | Said::Set(items) => !items.is_empty(),
            _ => true,
        }
    }

    /// `answer is DEFER`.
    pub fn is_defer(&self) -> bool {
        matches!(self, Said::Defer)
    }

    /// The plain value said, if it was one.
    pub fn as_value(&self) -> Option<&Value> {
        match self {
            Said::Value(value) => Some(value),
            _ => None,
        }
    }
}

/// What a hook returns.
pub type Spoke = Result<Said, Raised>;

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
    fn recall(&mut self, _rows: &[crate::state::sql::Row]) {}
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

fn errand(said: Said) -> Answer<Box<dyn Errand>> {
    match said {
        Said::Errand(errand) => Answer::Is(errand),
        _ => Answer::Defer,
    }
}

thread_local! {
    static NO_LIST: Cell<bool> = const { Cell::new(false) };
}

/// Whether the keys a script just gave cannot be gone through at all, which is a raise out of P2.
pub(crate) fn keys_were_no_list() -> bool {
    NO_LIST.with(|odd| odd.replace(false))
}

/// `for key in keys or ()`: a false answer is none, a text is its characters, an object its keys; what is no text
/// among them is no key.
fn keys_of(said: Said) -> Vec<Str> {
    if !said.truthy() {
        return Vec::new();
    }
    match &said {
        Said::Tuple(items) | Said::Set(items) | Said::Value(Value::Array(items)) => {
            items.iter().filter_map(|key| text(Some(key))).collect()
        }
        Said::Value(Value::Object(map)) => map.keys().cloned().collect(),
        Said::Value(Value::Str(text)) => {
            let text = text.as_str().unwrap_or_default();
            text.chars().map(|each| each.to_string().into()).collect()
        }
        _ => {
            NO_LIST.with(|odd| odd.set(true));
            Vec::new()
        }
    }
}

impl<T: AnyCode + 'static> Code for Loose<T> {
    fn records(&mut self, view: &dyn View) -> Reply<RecordCandidates> {
        let rows = match self.0.records(view)? {
            Said::Tuple(rows) => Some(rows),
            Said::Value(rows) => rows.into_array().ok(),
            _ => None,
        };
        Ok(rows.map_or(Answer::Defer, |rows| {
            Answer::Is(RecordCandidates::new(rows))
        }))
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
    fn tick(&mut self, view: &dyn View) -> Reply<Box<dyn Errand>> {
        self.0.tick(view).map(errand)
    }
    fn start_route(&mut self, q: StartRequest<'_>) -> Reply<Box<dyn StartRoute>> {
        Ok(match self.0.start_route(q.fields)? {
            Said::StartRoute(route) => Answer::Is(route),
            _ => Answer::Defer,
        })
    }
    fn partition(&mut self, q: PartitionQuestion<'_>) -> Reply<WorkerCount> {
        let rows = q.records.iter().map(|row| row.as_value().clone());
        let said = self.0.partition(&Value::Array(rows.collect()))?;
        Ok(said
            .as_value()
            .and_then(WorkerCount::checked)
            .map_or(Answer::Defer, Answer::Is))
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
    fn sessions(&mut self) -> Reply<Vec<SessionKind>> {
        Ok(match self.0.sessions()? {
            Said::Tuple(words) | Said::Set(words) => Answer::Is(answers::session_kinds(&words)),
            _ => Answer::Defer,
        })
    }
    fn eligibility(&mut self) -> Reply<Vec<Widening>> {
        Ok(match self.0.eligibility()? {
            Said::Tuple(words) | Said::Set(words) => Answer::Is(answers::widenings(&words)),
            _ => Answer::Defer,
        })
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
    fn resident(&mut self, view: &dyn View) -> Reply<Box<dyn Errand>> {
        self.0.resident(view).map(errand)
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
    fn watched_due(&mut self, view: &dyn View) -> Option<Result<Vec<Str>, Raised>> {
        Some(self.0.watched_due(view)?.map(keys_of))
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
    fn tend(&mut self, view: &dyn View) -> Option<Reply<Box<dyn Errand>>> {
        Some(self.0.tend(view)?.map(errand))
    }
    fn recall(&mut self, rows: &[crate::state::sql::Row]) {
        self.0.recall(rows);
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
