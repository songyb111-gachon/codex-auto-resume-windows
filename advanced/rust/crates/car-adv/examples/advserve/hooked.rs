//! A test's patch of a shipped code's hook on the reference's class (seat proxy3): `patch.object(StartWithCodex,
//! "start_route", side_effect=RuntimeError("boom"))` makes the reference's code raise at that hook, so car-adv's code
//! of that capability raises the same class there while the patch stands - what runtime.py's tripwire meets either
//! way. The test names the hooks patched with a raise on each request (`"patched": [[capability, hook, class], ...]`,
//! advproxy pipe.py), and every code advserve makes for a shipped capability is wrapped in [`Hooked`], which asks that
//! list before handing each hook to car-adv's code. Nothing is patched in the product; here a hook no request names is
//! car-adv's, unchanged.

use std::cell::RefCell;

use car_adv::capabilities::{Binding, Code, Raised, Spoke};
use car_machine::json::Value;
use car_policy::plug::{Point, View};

use crate::wire::{field, word};

thread_local! {
    /// (capability, hook, class it raises) of the request being handled.
    static PATCHED: RefCell<Vec<(String, String, String)>> = const { RefCell::new(Vec::new()) };
}

/// The hooks a request names as patched (none where it names none).
pub fn set(line: &Value) {
    let found = match field(line, "patched") {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                Value::Array(parts) if parts.len() == 3 => Some((
                    word(&parts[0])?.to_owned(),
                    word(&parts[1])?.to_owned(),
                    word(&parts[2])?.to_owned(),
                )),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    PATCHED.with(|patched| *patched.borrow_mut() = found);
}

/// A shipped code with the test's patched hooks raising.
pub struct Hooked {
    pub id: String,
    pub inner: Box<dyn Code>,
}

impl Hooked {
    fn raised(&self, hook: &str) -> Option<Raised> {
        PATCHED.with(|patched| {
            patched
                .borrow()
                .iter()
                .find(|(capability, name, _)| *capability == self.id && name == hook)
                .map(|(_, _, class)| Raised::new(class))
        })
    }

    fn spoke(&mut self, hook: &str, call: impl FnOnce(&mut dyn Code) -> Spoke) -> Spoke {
        match self.raised(hook) {
            Some(raised) => Err(raised),
            None => call(self.inner.as_mut()),
        }
    }

    fn own<R>(
        &mut self,
        hook: &str,
        call: impl FnOnce(&mut dyn Code) -> Option<Result<R, Raised>>,
    ) -> Option<Result<R, Raised>> {
        match self.raised(hook) {
            Some(raised) => Some(Err(raised)),
            None => call(self.inner.as_mut()),
        }
    }
}

/// `code` wrapped for `id`.
pub fn wrap(id: &str, code: Option<Box<dyn Code>>) -> Option<Box<dyn Code>> {
    code.map(|inner| {
        Box::new(Hooked {
            id: id.to_owned(),
            inner,
        }) as Box<dyn Code>
    })
}

impl Code for Hooked {
    fn records(&mut self, view: &dyn View) -> Spoke {
        self.spoke("records", |code| code.records(view))
    }
    fn gate(&mut self, name: &Value, record: &Value, facts: &Value) -> Spoke {
        self.spoke("gate", |code| code.gate(name, record, facts))
    }
    fn text(&mut self, record: &Value, text: &Value) -> Spoke {
        self.spoke("text", |code| code.text(record, text))
    }
    fn sender(&mut self, record: &Value) -> Spoke {
        self.spoke("sender", |code| code.sender(record))
    }
    fn outcome(&mut self, record: &Value, outcome: &Value) -> Spoke {
        self.spoke("outcome", |code| code.outcome(record, outcome))
    }
    fn schedule(&mut self, record: &Value, due: &Value) -> Spoke {
        self.spoke("schedule", |code| code.schedule(record, due))
    }
    fn tick(&mut self, view: &dyn View) -> Spoke {
        self.spoke("tick", |code| code.tick(view))
    }
    fn start_route(&mut self, request: &Value) -> Spoke {
        self.spoke("start_route", |code| code.start_route(request))
    }
    fn partition(&mut self, records: &Value) -> Spoke {
        self.spoke("partition", |code| code.partition(records))
    }
    fn supervise(&mut self, facts: &Value) -> Spoke {
        self.spoke("supervise", |code| code.supervise(facts))
    }
    fn delivery(&mut self, record: &Value) -> Spoke {
        self.spoke("delivery", |code| code.delivery(record))
    }
    fn unloaded(&mut self, record: &Value) -> Spoke {
        self.spoke("unloaded", |code| code.unloaded(record))
    }
    fn admission(&mut self, failure: &Value) -> Spoke {
        self.spoke("admission", |code| code.admission(failure))
    }
    fn sessions(&mut self) -> Spoke {
        self.spoke("sessions", |code| code.sessions())
    }
    fn eligibility(&mut self) -> Spoke {
        self.spoke("eligibility", |code| code.eligibility())
    }
    fn notice(&mut self, facts: &Value) -> Spoke {
        self.spoke("notice", |code| code.notice(facts))
    }
    fn power(&mut self, facts: &Value) -> Spoke {
        self.spoke("power", |code| code.power(facts))
    }
    fn resident(&mut self, view: &dyn View) -> Spoke {
        self.spoke("resident", |code| code.resident(view))
    }
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.own("bind", |code| code.bind(binding))
    }
    fn rule_for(&mut self, facts: &Value, answer: &Value) -> Option<Result<Value, Raised>> {
        self.own("rule_for", |code| code.rule_for(facts, answer))
    }
    fn taken(
        &mut self,
        point: Point,
        answer: &Value,
        arguments: &[&Value],
    ) -> Option<Result<Value, Raised>> {
        self.own("taken", |code| code.taken(point, answer, arguments))
    }
    fn carries(&mut self, word: &Value) -> Option<Result<Value, Raised>> {
        self.own("carries", |code| code.carries(word))
    }
    fn not_taken(&mut self, record: &Value) -> Option<Result<(), Raised>> {
        self.own("not_taken", |code| code.not_taken(record))
    }
    fn holds(&mut self, record: &Value) -> Option<Result<Value, Raised>> {
        self.own("holds", |code| code.holds(record))
    }
    fn watched_due(&mut self, view: &dyn View) -> Option<Spoke> {
        self.own("watched_due", |code| code.watched_due(view))
    }
    fn words_sent(&mut self, record: &Value) -> Option<Result<(), Raised>> {
        self.own("words_sent", |code| code.words_sent(record))
    }
    fn acted_when_told(&mut self, told: Box<dyn FnOnce() + Send>) -> Option<Result<(), Raised>> {
        self.own("acted_when_told", |code| code.acted_when_told(told))
    }
    fn tend(&mut self, view: &dyn View) -> Option<Spoke> {
        self.own("tend", |code| code.tend(view))
    }
    fn images_of(&mut self, record: &Value) -> Option<Spoke> {
        self.own("images_of", |code| code.images_of(record))
    }
    fn as_any(&mut self) -> Option<&mut dyn std::any::Any> {
        self.inner.as_any()
    }
}
