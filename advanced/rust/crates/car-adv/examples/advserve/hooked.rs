//! A test's patch of a shipped code's hook on the reference's class (seat proxy3): `patch.object(StartWithCodex,
//! "start_route", side_effect=RuntimeError("boom"))` makes the reference's code raise at that hook, so car-adv's code
//! of that capability raises the same class there while the patch stands - what runtime.py's tripwire meets either
//! way. The test names the hooks patched with a raise on each request (`"patched": [[capability, hook, class], ...]`,
//! advproxy pipe.py), and every code advserve makes for a shipped capability is wrapped in [`Hooked`], which asks that
//! list before handing each hook to car-adv's code. Nothing is patched in the product; here a hook no request names is
//! car-adv's, unchanged.

//!
//! Seat proxy5a2: a hook patched with a FUNCTION of the test's own (named `"__function__"`; advproxy
//! proxy5a2_hooked.py) is asked of the test (`{"ask": "hooked", "session", "capability", "hook"}`), which calls its
//! function with its code; where that function calls the class's own hook it replaced, the forwarded class asks
//! car-adv's code back (`{"call": "p5a2", "method": "hooked.inner"}`), on the view this hook was handed - the inner
//! code and the view reached through `INNER` while the ask waits, as worlds.rs's gates are.

use std::cell::RefCell;
use std::collections::HashMap;

use car_adv::capabilities::{Binding, Code, Raised, Said, Spoke};
use car_machine::json::{Map, Value};
use car_policy::plug::{Point, View};

use crate::proxied::{Wants, int, said_of};
use crate::wire::{self, field, text, word};

type InnerAt = (*mut (dyn Code + 'static), *const (dyn View + 'static));

thread_local! {
    /// (capability, hook, class it raises - or `__function__`) of the request being handled.
    static PATCHED: RefCell<Vec<(String, String, String)>> = const { RefCell::new(Vec::new()) };
    /// The inner code and the view of each hook asking the test's function, innermost last (seat proxy5a2).
    static INNER: RefCell<Vec<(String, InnerAt)>> = const { RefCell::new(Vec::new()) };
    /// What car-adv's own hook answered a nested `hooked.inner`, kept by number until the test's answer names it.
    static KEPT: RefCell<HashMap<i64, Said>> = RefCell::new(HashMap::new());
}

/// `{"call": "p5a2", "method": "hooked.inner", "capability", "hook"}`: the class's own hook, car-adv's, of the code whose
/// patched hook is asking now - its answer as the test reads a hook's (`{"inner": n}` for what stays car-adv's).
pub fn inner_call(capability: &str, hook: &str) -> Result<Value, String> {
    let found = INNER.with(|inner| {
        inner
            .borrow()
            .iter()
            .rev()
            .find(|(id, _)| id == capability)
            .map(|(_, at)| *at)
    });
    let Some((code, view)) = found else {
        return Err("RuntimeError".to_owned());
    };
    // SAFETY: see `Hooked::asked` - both are alive and borrowed for the ask this request is made inside.
    let (code, view) = unsafe { (&mut *code, &*view) };
    let said = match hook {
        "tick" => code.tick(view),
        "records" => code.records(view),
        _ => return Err("AttributeError".to_owned()),
    }
    .map_err(|raised| raised.class)?;
    let mut map = Map::new();
    match said {
        Said::Defer => {
            map.insert("defer".into(), Value::Bool(true));
        }
        Said::Word(word) => {
            map.insert("word".into(), text(word.as_str()));
        }
        Said::Value(value) => {
            map.insert("value".into(), value);
        }
        Said::Tuple(items) => {
            map.insert("tuple".into(), Value::Array(items));
        }
        Said::Set(items) => {
            map.insert("set".into(), Value::Array(items));
        }
        other => {
            let number = KEPT.with(|kept| {
                let mut kept = kept.borrow_mut();
                let number = kept.len() as i64 + 1;
                kept.insert(number, other);
                number
            });
            map.insert("inner".into(), Value::from(number));
        }
    }
    Ok(Value::Object(map))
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
    /// The runtime's session (seat proxy5a2): what a hook patched with a function is asked of.
    pub session: i64,
    pub inner: Box<dyn Code>,
}

impl Hooked {
    fn function(&self, hook: &str) -> bool {
        PATCHED.with(|patched| {
            patched.borrow().iter().any(|(capability, name, class)| {
                *capability == self.id && name == hook && class == "__function__"
            })
        })
    }

    /// The test's function for `hook`, asked while the inner code and `view` can be reached by a nested request.
    fn asked(&mut self, hook: &str, view: &dyn View, wants: Wants) -> Spoke {
        let code: *mut (dyn Code + '_) = self.inner.as_mut();
        let seen: *const (dyn View + '_) = view;
        // SAFETY: the pointers are used only by `inner_call`, from a request read while this ask waits for its answer -
        // inside this call, where the code and the view are borrowed - and they are taken off the stack before this
        // returns.
        let at: InnerAt = unsafe {
            (
                std::mem::transmute::<*mut (dyn Code + '_), *mut (dyn Code + 'static)>(code),
                std::mem::transmute::<*const (dyn View + '_), *const (dyn View + 'static)>(seen),
            )
        };
        let depth = INNER.with(|inner| {
            let mut inner = inner.borrow_mut();
            inner.push((self.id.clone(), at));
            inner.len() - 1
        });
        let found = wire::ask(
            "hooked",
            vec![
                ("session", int(self.session)),
                ("capability", text(&self.id)),
                ("hook", text(hook)),
            ],
        );
        INNER.with(|inner| inner.borrow_mut().truncate(depth));
        let answer = found?;
        if let Value::Int(number) = field(&answer, "inner") {
            let number = number.as_i64().unwrap_or(0);
            return KEPT
                .with(|kept| kept.borrow_mut().remove(&number))
                .ok_or_else(|| Raised::new("RuntimeError"));
        }
        Ok(said_of(&answer, wants, self.session))
    }

    fn raised(&self, hook: &str) -> Option<Raised> {
        PATCHED.with(|patched| {
            patched
                .borrow()
                .iter()
                .find(|(capability, name, class)| {
                    *capability == self.id && name == hook && class != "__function__"
                })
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

/// `code` wrapped for `id`, of the runtime of `session`.
pub fn wrap(id: &str, session: i64, code: Option<Box<dyn Code>>) -> Option<Box<dyn Code>> {
    code.map(|inner| {
        Box::new(Hooked {
            id: id.to_owned(),
            session,
            inner,
        }) as Box<dyn Code>
    })
}

impl Code for Hooked {
    fn records(&mut self, view: &dyn View) -> Spoke {
        if self.function("records") {
            return self.asked("records", view, Wants::Value);
        }
        self.spoke("records", |code| code.records(view))
    }
    fn gate(&mut self, name: &Value, record: &Value, facts: &Value) -> Spoke {
        self.spoke("gate", |code| code.gate(name, record, facts))
    }
    fn text(&mut self, record: &Value, text: &Value) -> Spoke {
        self.spoke("text", |code| code.text(record, text))
    }
    fn sender(&mut self, record: &Value) -> Spoke {
        // seat proxy5a3: the chat's and the prompt queue's channels kept with their capability (ops_proxy5a3.rs)
        let said = self.spoke("sender", |code| code.sender(record));
        crate::ops_proxy5a3::labelled(&self.id, said)
    }
    fn outcome(&mut self, record: &Value, outcome: &Value) -> Spoke {
        self.spoke("outcome", |code| code.outcome(record, outcome))
    }
    fn schedule(&mut self, record: &Value, due: &Value) -> Spoke {
        self.spoke("schedule", |code| code.schedule(record, due))
    }
    fn tick(&mut self, view: &dyn View) -> Spoke {
        if self.function("tick") {
            return self.asked("tick", view, Wants::Errand);
        }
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
