//! A point asked with its arguments in a list, answered with [`Said`]: the points whose own types are not in use yet,
//! and every point for a script that asks with anything.

use car_machine::json::{NULL, Value};
use car_policy::plug::{Alternative, Answer, Channel, Point, alternatives};

use super::question::{Answered, Question, TakenParts};
use super::{QUEUED, Runtime};
use crate::arming::States;
use crate::capabilities::{Code, Raised, Reply, Said, Spoke, Told};
use crate::registry::sending;
use crate::runtime::{HookResult, field};

/// The hook of `point`, called with the point's arguments.
#[cfg(feature = "proxy-test")]
pub(crate) fn hook(code: &mut dyn Code, point: Point, args: &[&Value]) -> Spoke {
    crate::capabilities::anycode::Asked(code).hook(point, args)
}

/// The hook of `point`, called with the point's arguments.
#[cfg(not(feature = "proxy-test"))]
pub(crate) fn hook(code: &mut dyn Code, point: Point, args: &[&Value]) -> Spoke {
    let arg = |index: usize| args.get(index).copied().unwrap_or(&NULL);
    match point {
        Point::Text => code.text(arg(0), arg(1)),
        Point::Sender => code.sender(arg(0)),
        Point::Delivery => code.delivery(arg(0)),
        Point::Unloaded => code.unloaded(arg(0)),
        Point::Admission => code.admission(arg(0)),
        Point::StartRoute => code.start_route(arg(0)),
        Point::Supervision => code.supervise(arg(0)),
        Point::Notice => code.notice(arg(0)),
        Point::Power => code.power(arg(0)),
        // P23 (v0.6.27 beta): a take-back, never a send - `sending(Verify)` is None, so no ceiling and no claim.
        Point::Verify => code.verify(arg(0)),
        _ => Err(Raised::missing()),
    }
}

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
        Ok(match hook(code, self.point, self.args)? {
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
        self.point != Point::Unloaded || runtime.route_allowed(self.subject(), said)
    }

    fn again(&self, runtime: &Runtime, states: &States) -> HookResult<Option<Answer<Said>>> {
        #[cfg(feature = "proxy-test")]
        if let Some(replaced) = crate::capabilities::anycode::sends_again() {
            return Ok(replaced(self.subject(), states)?.map(Answer::Is));
        }
        Ok(runtime
            .send_again(self.subject(), states)?
            .then(|| Said::of(Alternative::Resend)))
    }

    #[cfg(feature = "proxy-test")]
    fn taken(&self, code: &mut dyn Code, said: &Said) -> Option<Result<TakenParts, Raised>> {
        let word = said.to_value().unwrap_or(Value::Null);
        let kept = crate::capabilities::anycode::Asked(code).taken(self.point, &word, self.args)?;
        Some(kept.map(|kept| TakenParts {
            code: field(&kept, "code").clone(),
            sample: field(&kept, "sample").clone(),
        }))
    }

    #[cfg(feature = "proxy-test")]
    fn not_taken(&self, code: &mut dyn Code) -> Told {
        crate::capabilities::anycode::Asked(code).not_taken(self.subject())
    }

    fn rule(&self, code: &mut dyn Code, said: &Said) -> Option<Result<Value, Raised>> {
        code.rule_for(self.subject(), &said.to_value().unwrap_or(Value::Null))
    }
}
