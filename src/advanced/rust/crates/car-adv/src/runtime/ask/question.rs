//! One question put to a capability and what it may answer, each in the types of its own point. The loop that asks
//! (`Runtime::asked`) is the same for all of them; what differs from point to point is said here.

use car_machine::json::{Str, Value};
use car_policy::classify::continuation::validate_custom;
use car_policy::plug::answers::Unloaded;
use car_policy::plug::{
    AdmissionDecision, Alternative, Answer, Channel, DeliveryDecision, DeliveryQuestion,
    FailureFacts, GateDecision, GateQuestion, NoticeFacts, OutcomeDecision, OutcomeQuestion, Point,
    PowerAnswer, PowerFacts, ScheduleDecision, ScheduleQuestion, SenderQuestion, StartRequest,
    StartRoute, SupervisionDecision, SupervisionFacts, TextQuestion, UnloadedQuestion,
    VerifyDecision, VerifyQuestion,
};

use super::Runtime;
use crate::arming::States;
use crate::capabilities::{Code, Raised, Reply, Taken, Told};
use crate::runtime::HookResult;

/// An answer as the loop reads it: the word it is, if it is one, and the channel it is, if it is one.
pub(crate) trait Answered: Sized {
    /// The word: what the restrictions, the ceilings and the journal go by.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Whether the answer is this very word.
    fn is(&self, word: Alternative) -> bool {
        self.text() == Some(word.as_str())
    }

    /// `word` as the runtime itself answers it here; DEFER where the point does not take it.
    fn of(_word: Alternative) -> Answer<Self> {
        Answer::Defer
    }

    /// The channel a send goes through.
    fn channel(&self) -> Option<&dyn Channel> {
        None
    }
}

macro_rules! words {
    ($($decision:ty),+ $(,)?) => {$(
        impl Answered for $decision {
            fn text(&self) -> Option<&str> {
                Some(Alternative::from(*self).as_str())
            }
            fn of(word: Alternative) -> Answer<Self> {
                Answer::Is(word).decision()
            }
        }
    )+};
}
words!(
    GateDecision,
    OutcomeDecision,
    ScheduleDecision,
    DeliveryDecision,
    VerifyDecision,
    AdmissionDecision,
    SupervisionDecision,
);

impl Answered for Box<dyn StartRoute> {}
impl Answered for PowerAnswer {}
impl Answered for () {}

impl Answered for Str {
    fn text(&self) -> Option<&str> {
        self.as_str()
    }
}

impl Answered for Box<dyn Channel> {
    fn channel(&self) -> Option<&dyn Channel> {
        Some(&**self)
    }
}

impl Answered for Unloaded {
    fn text(&self) -> Option<&str> {
        match self {
            Unloaded::Queued(word) => Some(Alternative::from(*word).as_str()),
            Unloaded::Route(_) => None,
        }
    }
}

/// The two parts of a [`Taken`] as the state's one write takes them.
pub(crate) struct TakenParts {
    pub code: Value,
    pub sample: Value,
}

impl From<Taken> for TakenParts {
    fn from(kept: Taken) -> TakenParts {
        TakenParts {
            code: kept.code.map_or(Value::Null, Value::Str),
            sample: kept.sample.map_or(Value::Null, Value::Object),
        }
    }
}

/// A question at one point.
pub(crate) trait Question {
    type Answer: Answered;

    fn point(&self) -> Point;

    /// What is asked about: the record, the failure, or the facts.
    fn subject(&self) -> &Value;

    /// The question put to `code`.
    fn put(&self, code: &mut dyn Code) -> Reply<Self::Answer>;

    /// Whether core would take `said` here, by the checks core makes itself.
    fn takes(&self, _said: &Self::Answer) -> bool {
        true
    }

    /// The gate asked about, at P3.
    fn gate(&self) -> Option<&str> {
        None
    }

    /// What answers where no capability does.
    fn unanswered(&self) -> Answer<Self::Answer> {
        Answer::Defer
    }

    /// Whether core may go on with `said` as Codex runs now.
    fn allowed(&self, _runtime: &Runtime, _said: &Self::Answer) -> bool {
        true
    }

    /// Keep on's Send again for an uncertain submission, before any capability is asked.
    fn again(
        &self,
        runtime: &Runtime,
        states: &States,
    ) -> HookResult<Option<Answer<Self::Answer>>> {
        Ok(runtime
            .send_again(self.subject(), states)?
            .then(|| Self::Answer::of(Alternative::Resend)))
    }

    /// `code` told that core goes on, for the first time, with a record it took up; None where it has no such hook.
    fn taken(
        &self,
        _code: &mut dyn Code,
        _said: &Self::Answer,
    ) -> Option<Result<TakenParts, Raised>> {
        None
    }

    /// `code` told that another capability's answer was taken.
    fn not_taken(&self, _code: &mut dyn Code) -> Told {
        None
    }

    /// The rule an admission rests on; None where `code` has no such hook.
    fn rule(&self, _code: &mut dyn Code, _said: &Self::Answer) -> Option<Result<Value, Raised>> {
        None
    }
}

impl Question for GateQuestion<'_> {
    type Answer = GateDecision;

    fn point(&self) -> Point {
        Point::Gates
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<GateDecision> {
        code.gate(*self)
    }
    fn gate(&self) -> Option<&str> {
        Some(self.name)
    }
    fn taken(
        &self,
        code: &mut dyn Code,
        said: &GateDecision,
    ) -> Option<Result<TakenParts, Raised>> {
        Some(code.taken(*self, *said)?.map(TakenParts::from))
    }
}

impl Question for OutcomeQuestion<'_> {
    type Answer = OutcomeDecision;

    fn point(&self) -> Point {
        Point::Outcome
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<OutcomeDecision> {
        code.outcome(*self)
    }
}

impl Question for ScheduleQuestion<'_> {
    type Answer = ScheduleDecision;

    fn point(&self) -> Point {
        Point::Schedule
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<ScheduleDecision> {
        code.schedule(*self)
    }
    fn not_taken(&self, code: &mut dyn Code) -> Told {
        code.not_taken(self.record)
    }
}

impl Question for TextQuestion<'_> {
    type Answer = Str;

    fn point(&self) -> Point {
        Point::Text
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<Str> {
        code.text(*self)
    }
    fn takes(&self, said: &Str) -> bool {
        validate_custom(&Value::Str(said.clone())).is_ok()
    }
}

impl Question for SenderQuestion<'_> {
    type Answer = Box<dyn Channel>;

    fn point(&self) -> Point {
        Point::Sender
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<Box<dyn Channel>> {
        code.sender(*self)
    }
}

impl Question for DeliveryQuestion<'_> {
    type Answer = DeliveryDecision;

    fn point(&self) -> Point {
        Point::Delivery
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<DeliveryDecision> {
        code.delivery(*self)
    }
}

impl Question for UnloadedQuestion<'_> {
    type Answer = Unloaded;

    fn point(&self) -> Point {
        Point::Unloaded
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<Unloaded> {
        code.unloaded(*self)
    }
    fn allowed(&self, runtime: &Runtime, said: &Unloaded) -> bool {
        let queued = match said {
            Unloaded::Queued(word) => Some(*word),
            Unloaded::Route(_) => None,
        };
        runtime.route_allowed(self.subject(), queued)
    }
}

/// A take-back, never a send: no ceiling and no claim.
impl Question for VerifyQuestion<'_> {
    type Answer = VerifyDecision;

    fn point(&self) -> Point {
        Point::Verify
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<VerifyDecision> {
        code.verify(*self)
    }
}

impl Question for StartRequest<'_> {
    type Answer = Box<dyn StartRoute>;

    fn point(&self) -> Point {
        Point::StartRoute
    }
    fn subject(&self) -> &Value {
        self.fields
    }
    fn put(&self, code: &mut dyn Code) -> Reply<Box<dyn StartRoute>> {
        code.start_route(*self)
    }
}

impl Question for SupervisionFacts<'_> {
    type Answer = SupervisionDecision;

    fn point(&self) -> Point {
        Point::Supervision
    }
    fn subject(&self) -> &Value {
        self.fields
    }
    fn put(&self, code: &mut dyn Code) -> Reply<SupervisionDecision> {
        code.supervise(*self)
    }
}

impl Question for FailureFacts<'_> {
    type Answer = AdmissionDecision;

    fn point(&self) -> Point {
        Point::Admission
    }
    fn subject(&self) -> &Value {
        self.record.as_value()
    }
    fn put(&self, code: &mut dyn Code) -> Reply<AdmissionDecision> {
        code.admission(*self)
    }
    fn rule(&self, code: &mut dyn Code, said: &AdmissionDecision) -> Option<Result<Value, Raised>> {
        let rule = code.rule_for(*self, *said)?;
        Some(rule.map(|rule| rule.map_or(Value::Null, Value::Int)))
    }
}

impl Question for NoticeFacts<'_> {
    type Answer = ();

    fn point(&self) -> Point {
        Point::Notice
    }
    fn subject(&self) -> &Value {
        self.fields
    }
    fn put(&self, code: &mut dyn Code) -> Reply<()> {
        code.notice(*self)
    }
}

impl Question for PowerFacts<'_> {
    type Answer = PowerAnswer;

    fn point(&self) -> Point {
        Point::Power
    }
    fn subject(&self) -> &Value {
        self.fields
    }
    fn put(&self, code: &mut dyn Code) -> Reply<PowerAnswer> {
        code.power(*self)
    }
}
