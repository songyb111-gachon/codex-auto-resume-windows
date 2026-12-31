//! A point asked with its arguments in a list, answered with [`Said`] (test seam): every point for a script that asks
//! with anything, as the reference's `ask(point, *arguments)` does.

use car_machine::domain::record::RecordRef;
use car_machine::json::{Map, NULL, Value};
use car_policy::plug::answers::QueuedRoute;
use car_policy::plug::{
    Alternative, Answer, Channel, ClaimQuestion, Ledger, Movement, Point, RecordCandidates, View,
    WorkerCount, alternatives,
};

use super::question::{Answered, Question, TakenParts};
use super::{QUEUED, Runtime};
use crate::arming::States;
use crate::capabilities::anycode::{Asked, sends_again};
use crate::capabilities::{Code, Raised, Reply, Said, Told};
use crate::registry::sending;
use crate::runtime::claim::first_loan;
use crate::runtime::{HookResult, field};

impl Answered for Said {
    fn text(&self) -> Option<&str> {
        Said::text(self)
    }
    fn is(&self, word: Alternative) -> bool {
        Said::is(self, word)
    }
    fn of(word: Alternative) -> Answer<Self> {
        Answer::Is(Said::Word(word))
    }
    fn channel(&self) -> Option<&dyn Channel> {
        match self {
            Said::Channel(channel) => Some(&**channel),
            _ => None,
        }
    }
}

/// `point` asked with `args`, the backend left out at P5.
pub(crate) struct Listed<'a> {
    pub point: Point,
    pub args: &'a [&'a Value],
}

impl Listed<'_> {
    fn arg(&self, index: usize) -> &Value {
        self.args.get(index).copied().unwrap_or(&NULL)
    }
}

impl Question for Listed<'_> {
    type Answer = Said;

    fn point(&self) -> Point {
        self.point
    }

    fn subject(&self) -> &Value {
        self.arg(sending(self.point).unwrap_or(0))
    }

    fn put(&self, code: &mut dyn Code) -> Reply<Said> {
        Ok(match Asked(code).hook(self.point, self.args)? {
            Said::Defer => Answer::Defer,
            said => Answer::Is(said),
        })
    }

    fn takes(&self, said: &Said) -> bool {
        if let Some(accepted) = alternatives(self.point) {
            return said
                .text()
                .is_some_and(|word| accepted.iter().any(|each| each.as_str() == word));
        }
        match self.point {
            Point::Text => said.to_value().is_some_and(|words| {
                car_policy::classify::continuation::validate_custom(&words).is_ok()
            }),
            Point::Sender => matches!(said, Said::Channel(_)),
            Point::Unloaded => match said.text() {
                Some(word) => QUEUED.contains(&word),
                None => matches!(said, Said::Route(_)),
            },
            _ => true,
        }
    }

    fn gate(&self) -> Option<&str> {
        match self.arg(0) {
            Value::Str(name) if self.point == Point::Gates => name.as_str(),
            _ => None,
        }
    }

    /// DEFER - and at P5 the backend it was handed.
    fn unanswered(&self) -> Answer<Said> {
        if self.point == Point::Sender {
            Answer::Is(Said::Backend)
        } else {
            Answer::Defer
        }
    }

    fn allowed(&self, runtime: &Runtime, said: &Said) -> bool {
        let queued = match said {
            Said::Route(_) => None,
            Said::Word(Alternative::QueueForOpen) => Some(QueuedRoute::QueueForOpen),
            Said::Word(Alternative::ToSession) => Some(QueuedRoute::ToSession),
            _ => return true,
        };
        self.point != Point::Unloaded || runtime.route_allowed(self.subject(), queued)
    }

    fn again(&self, runtime: &Runtime, states: &States) -> HookResult<Option<Answer<Said>>> {
        if let Some(replaced) = sends_again() {
            return Ok(replaced(self.subject(), states)?.map(Answer::Is));
        }
        Ok(runtime
            .send_again(self.subject(), states)?
            .then(|| Said::of(Alternative::Resend)))
    }

    fn taken(&self, code: &mut dyn Code, said: &Said) -> Option<Result<TakenParts, Raised>> {
        let word = said.to_value().unwrap_or(Value::Null);
        let kept = Asked(code).taken(self.point, &word, self.args)?;
        Some(kept.map(|kept| TakenParts {
            code: field(&kept, "code").clone(),
            sample: field(&kept, "sample").clone(),
        }))
    }

    fn not_taken(&self, code: &mut dyn Code) -> Told {
        Asked(code).not_taken(self.subject())
    }

    fn rule(&self, code: &mut dyn Code, said: &Said) -> Option<Result<Value, Raised>> {
        Asked(code).rule_for(self.subject(), &said.to_value().unwrap_or(Value::Null))
    }
}

impl Runtime {
    /// `ask(point, *arguments)`: the answer at `point`. `args` are the hook's arguments, the backend left out at P5.
    pub fn ask(&self, point: Point, args: &[&Value]) -> HookResult<Said> {
        Ok(match self.asked(&Listed { point, args })? {
            Answer::Is(said) => said,
            Answer::Defer => Said::Defer,
        })
    }

    /// `partition(records)` asked with anything.
    pub fn partition(&self, records: &Value) -> HookResult<Option<Value>> {
        let Value::Array(items) = records else {
            return Ok(None);
        };
        let rows: Vec<RecordRef<'_>> = items.iter().filter_map(RecordRef::from_value).collect();
        let count = self.worker_count(&rows, &|code| {
            let said = Asked(code).partition(records)?;
            Ok(said
                .as_value()
                .and_then(WorkerCount::checked)
                .map_or(Answer::Defer, Answer::Is))
        })?;
        Ok(count.map(Into::into))
    }

    /// `eligibility()`'s words.
    pub fn eligibility(&self) -> HookResult<Option<Vec<String>>> {
        let words = self.widenings()?;
        Ok(words.map(|words| words.iter().map(|word| word.as_str().to_owned()).collect()))
    }

    /// `sessions()`'s words.
    pub fn sessions(&self) -> HookResult<Option<Vec<String>>> {
        let words = self.session_kinds()?;
        Ok(words.map(|words| words.iter().map(|word| word.as_str().to_owned()).collect()))
    }

    /// `start_route(request)` asked with anything.
    pub fn start_route(&self, request: &Value) -> HookResult<Said> {
        let point = Point::StartRoute;
        let args = &[request];
        Ok(match self.route_started(&Listed { point, args })? {
            Answer::Is(said) => said,
            Answer::Defer => Said::Defer,
        })
    }

    /// `supervise(facts)` asked with anything.
    pub fn supervise(&self, facts: &Value) -> HookResult<Said> {
        let point = Point::Supervision;
        let args = &[facts];
        Ok(match self.supervised(&Listed { point, args })? {
            Answer::Is(said) => said,
            Answer::Defer => Said::Defer,
        })
    }

    /// `records(view)`: the records as the script reads them.
    pub fn records(&self, view: &dyn View) -> HookResult<Vec<Value>> {
        self.record_candidates(view)
            .map(RecordCandidates::into_values)
    }

    /// `claim(connection, record, now, carried)` asked with anything.
    pub fn claim(
        &self,
        ledger: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> HookResult<Option<Alternative>> {
        let answer = match RecordRef::from_value(record) {
            Some(row) => self.claim_question(ClaimQuestion::new(ledger, row, now, carried)),
            None => first_loan(ledger, |db| self.ordinary_claim(db, record, now, carried)),
        }?;
        Ok(match answer {
            Answer::Is(choice) => Some(choice.into()),
            Answer::Defer => None,
        })
    }

    /// `moved(record, state)` told with anything: what is no record is one with nothing in it.
    pub fn moved(&self, record: &Value, state: &str) -> HookResult<()> {
        let empty = Value::Object(Map::new());
        let row = RecordRef::from_value(record).or_else(|| RecordRef::from_value(&empty));
        row.map_or(Ok(()), |row| self.movement(Movement::new(row, state)))
    }

    /// Why no route was named, as the script reads it.
    pub fn start_held(&self) -> Value {
        self.read_start_held().map_or(Value::Null, Value::Str)
    }

    /// Why no watcher is to be started again, as the script reads it.
    pub fn supervise_held(&self) -> Value {
        self.read_supervise_held().map_or(Value::Null, Value::Str)
    }
}
