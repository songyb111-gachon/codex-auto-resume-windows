//! The plug: the one way an edition's own code reaches core, and what core does with none (`domain/plug.py`).
//!
//! Core never names the advanced edition's code. It asks a [`Plug`] at a fixed list of points (P2-P22, and P23 from the
//! v0.6.27 betas: [`beta`]; there is no P1), and in the standard edition the plug is [`NullPlug`], which answers every
//! question as core alone does. Core holds a plug only as [`Guarded`], which asks every hook through one `consult` and
//! checks every value a hook hands back before core takes it:
//!
//! * Only core acts. A hook answers; at a decision point it answers [`Answer::Defer`] or a member of that point's closed
//!   set ([`alternatives`]), and core carries the member out itself.
//! * A hook that fails costs its own answer and nothing else: an `Err` or a panic (caught here, D15) puts NULL's
//!   answer in its place and counts in `failures`.
//! * A hook is handed borrows: what core reads again after asking is never the value a hook could change.
//!
//! # How the advanced edition plugs in (D2)
//!
//! The advanced workspace depends on this trait by path and supplies an [`edition::Factory`]
//! to [`edition::load`]. A failed factory becomes a [`DamagedPlug`]. The standard binaries
//! use [`Guarded::null`] and link no advanced code.
//!
//! What a hook is handed that core owns and car-policy cannot name - the engine's view of its store (P2, P8, P22),
//! the claim's connection (P11) - is a trait object of this module ([`View`], [`Ledger`]), which car-engine and
//! car-store implement; what a plug names that core carries out - a channel (P5), a route (P16), an errand (P8, P22),
//! a start route (P9) - is a trait object the plug implements ([`Channel`], [`Route`], [`Errand`], [`StartRoute`]).

pub mod answers;
pub mod beta;
pub mod edition;
mod fault;
pub mod hands;
mod kept;
mod ledger;
mod provider;
pub use kept::KeptRecovery;
pub use provider::Plug;
pub mod questions;
mod typed;
mod view;
pub use view::{Read, SessionSettings, View};
#[rustfmt::skip]
pub mod vocab_gen;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};

use car_machine::domain::record::RecordRef;
use car_machine::json::{Str, Value, Value::Null};
use car_machine::vocab::Node;

pub use answers::*;
pub use beta::{Alternative, Point, Still};
pub use ledger::{Ledger, LedgerRows};
pub use questions::*;
pub use vocab_gen::domain_plughands::{RecordMove, RecordPurpose, SessionKind, Widening};
pub use vocab_gen::domain_plugwords::{Edition, FailureForm, PlugFailure, Surface};

/// The interface's version: the advanced crate writes the number it was written for, and core takes its plug only
/// when the two agree. 8 (v0.6.22): P22. 9 (v0.6.27 beta, #70's try, verify and fall back): P23 - an intended difference
/// from the tag's 8, which an advanced crate written for 8 cannot be mistaken for.
pub const PLUG_API: i64 = 9;
/// P21's words, and how many conversations its answer may name at most.
pub const POWER_TASKS: &[&str] = vocab_gen::domain_plug::POWER_TASKS;
pub const POWER_THREADS: usize = hands::POWER_THREADS;
/// The key a surface puts a plug's fields under. NULL never adds any.
pub const EXTRA: &str = vocab_gen::domain_plug::EXTRA;

/// An answer of a hook: DEFER - core decides, as if there were no plug - or the plug's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer<T> {
    Defer,
    Is(T),
}

/// A hook that raised: it costs its own answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HookFailed;

/// What a hook returns.
pub type Hook<T> = Result<Answer<T>, HookFailed>;
/// A read through a [`View`] or a [`Ledger`] that failed: the class of the exception the reference raises there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadFailed(pub &'static str);

/// A channel a plug named at P5: core calls `send` once, after its claim and inside its launch guard, which a channel
/// that takes time to reach Codex asks again (`still`) right before its first request (FLOW-4).
pub trait Channel: Send {
    fn send(&self, thread_id: &str, prompt: &Str, client_id: Option<&str>, still: Still) -> Value;
    /// Whether this send may wait for its receipt on a worker beside others (P12); held to `true` itself.
    fn pools(&self) -> Result<bool, HookFailed> {
        Ok(false)
    }
    /// What `pools()` itself answered, for the plug's own runtime (`runtime._alone` reads a warning word there): None
    /// where the channel has no `pools`. Core reads `pools` alone.
    fn pools_said(&self) -> Option<Result<Value, HookFailed>> {
        None
    }
}

/// A route a plug named at P16: core calls `resume` once, after its claim and its pre-send look.
pub trait Route: Send {
    fn resume(
        &self,
        thread_id: &str,
        still_unloaded: Option<&dyn Fn() -> bool>,
        words: Option<&Str>,
        client_id: Option<&str>,
    ) -> Value;
    /// Whether the route takes core's words (v0.6.16-beta.4).
    fn takes_words(&self) -> Result<bool, HookFailed> {
        Ok(false)
    }
}

/// The guards an errand may ask for (`with guard() as permitted:`, `store.errand_guard(held=engine.errand_held)`): each
/// call runs `body` once inside one guard, with `permitted` read under the store's write lock, and answers what `body`
/// answered - or the failure of a guard that could not be taken, which the errand lets go on as the reference's raise.
pub type Guards<'a> = dyn FnMut(&mut dyn FnMut(bool) -> Value) -> Result<Value, HookFailed> + 'a;

/// An errand a plug answered at P8 or P22: core runs it once, last in the tick, with the tick's view of its store (the
/// one the hook was handed, which a Python errand keeps) and a way to ask for guards. An `Err` is the reference's raise:
/// core logs `plug_errand_failed` and goes on.
pub trait Errand: Send {
    fn run(&self, view: &dyn View, guards: &mut Guards<'_>) -> Result<Value, HookFailed>;
}

/// A route that starts the watcher outside Codex's job (P9): core calls `start` with the command line it built.
pub trait StartRoute: Send {
    fn start(&self, command: &[String]) -> Value;
    /// `told(word)`: what core made of the route (`control/codexstart.py` `_tell`: OUTCOMES' words, and "ended"). The
    /// reference's is optional (`getattr(route, "told", None)`): a route without one is told nothing, as here.
    fn told(&self, _word: &str) {}
}

/// What P16 answers beside DEFER: a route, or one of the two queued answers core carries out as its ordinary send.
pub enum Unloaded {
    Route(Box<dyn Route>),
    Queued(Alternative),
}

/// NULL: the standard edition's plug, the trait's defaults and nothing more.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullPlug;

impl Plug for NullPlug {}

/// `NULL`.
pub static NULL: NullPlug = NullPlug;

/// An advanced installation whose plug could not be made: it does everything NULL does and says why.
#[derive(Debug, Clone, Copy)]
pub struct DamagedPlug {
    pub reason: PlugFailure,
}

impl Plug for DamagedPlug {
    fn edition(&self) -> Edition {
        Edition::Advanced
    }

    fn badge(&self) -> &'static str {
        "Advanced - not loaded"
    }

    fn damaged(&self) -> Option<PlugFailure> {
        Some(self.reason)
    }
}

/// `HOOKS[point]`: the name of the hook each point calls (a beta point's from [`beta::HOOKS`]).
pub fn hook_name(point: Point) -> &'static str {
    if let Some((_, hook)) = beta::HOOKS.iter().find(|(each, _)| *each == point) {
        return hook;
    }
    match &vocab_gen::domain_plug::HOOKS {
        Node::Map(pairs) => pairs
            .iter()
            .find(|(name, _)| *name == point.as_str())
            .and_then(|(_, hook)| hook.as_str())
            .unwrap_or(""),
        _ => "",
    }
}

/// `ALTERNATIVES[point]`: what a decision point accepts besides DEFER; None for a value point (a beta point's from
/// [`beta::ALTERNATIVES`]).
pub fn alternatives(point: Point) -> Option<Vec<Alternative>> {
    if let Some((_, accepted)) = beta::ALTERNATIVES.iter().find(|(each, _)| *each == point) {
        return Some(accepted.to_vec());
    }
    let Node::Map(pairs) = &vocab_gen::domain_plug::ALTERNATIVES else {
        return None;
    };
    let (_, Node::List(words)) = pairs.iter().find(|(name, _)| *name == point.as_str())? else {
        return None;
    };
    Some(
        words
            .iter()
            .filter_map(|word| word.as_str().and_then(Alternative::parse))
            .collect(),
    )
}

/// `PACED_AS[word]`: the temporary kind each AS_ word waits, counts and is switched off as.
pub fn paced_as(word: Alternative) -> Option<&'static str> {
    match &vocab_gen::domain_plug::PACED_AS {
        Node::Map(pairs) => pairs
            .iter()
            .find(|(name, _)| *name == word.as_str())
            .and_then(|(_, kind)| kind.as_str()),
        _ => None,
    }
}

/// The plug core holds: NULL itself, or an edition's.
enum Held {
    Null,
    Plug(Box<dyn Plug>),
}

/// A plug as core holds it (`Guarded`): every hook asked through one consult, every value checked before core takes
/// it. `failures` counts the hooks that raised, over every caller on every thread.
pub struct Guarded {
    held: Held,
    failures: AtomicU64,
}

/// What `Guarded.sender` answers: core's own backend, or the plug's channel held to the launch guard.
pub enum Sender {
    Backend,
    Channel {
        channel: Box<dyn Channel>,
        concurrent: bool,
    },
}

/// What `Guarded.unloaded` answers.
pub enum UnloadedAnswer {
    Defer,
    Queued(Alternative),
    Route { route: Box<dyn Route>, words: bool },
}

impl Guarded {
    /// The standard edition's plug: core does exactly what it does with no plug at all.
    pub fn null() -> Guarded {
        Guarded {
            held: Held::Null,
            failures: AtomicU64::new(0),
        }
    }

    /// An edition's plug.
    pub fn new(plug: Box<dyn Plug>) -> Guarded {
        Guarded {
            held: Held::Plug(plug),
            failures: AtomicU64::new(0),
        }
    }

    fn plug(&self) -> &dyn Plug {
        match &self.held {
            Held::Null => &NULL,
            Held::Plug(plug) => plug.as_ref(),
        }
    }

    /// Whether this is the standard edition's plug.
    pub fn is_null(&self) -> bool {
        matches!(self.held, Held::Null)
    }

    pub fn edition(&self) -> Edition {
        self.plug().edition()
    }

    pub fn badge(&self) -> &'static str {
        self.plug().badge()
    }

    /// The plug held, for `edition::shown`.
    pub fn held(&self) -> &dyn Plug {
        self.plug()
    }

    /// How many hooks raised so far.
    pub fn failures(&self) -> u64 {
        self.failures.load(Ordering::Relaxed)
    }

    fn failed(&self) {
        self.failures.fetch_add(1, Ordering::Relaxed);
    }

    /// `consult`: ask the plug at one point. A hook that fails (an `Err`, or a panic) gets NULL's answer in its place
    /// and is counted; NULL itself is asked directly.
    fn ask<T>(
        &self,
        call: impl FnOnce(&dyn Plug) -> Hook<T>,
        null: impl FnOnce() -> Hook<T>,
    ) -> (Answer<T>, bool) {
        let Held::Plug(plug) = &self.held else {
            return (null().unwrap_or(Answer::Defer), false);
        };
        match catch_unwind(AssertUnwindSafe(|| call(plug.as_ref()))) {
            Ok(Ok(answer)) => (answer, false),
            _ => {
                self.failed();
                (null().unwrap_or(Answer::Defer), true)
            }
        }
    }

    /// A decision point's answer: DEFER, or a member of the point's closed set; another word is DEFER.
    fn decided(
        &self,
        point: Point,
        call: impl FnOnce(&dyn Plug) -> Hook<Alternative>,
    ) -> (Answer<Alternative>, bool) {
        let (answer, broke) = self.ask(call, || Ok(Answer::Defer));
        match answer {
            Answer::Is(word)
                if alternatives(point).is_some_and(|accepted| accepted.contains(&word)) =>
            {
                (Answer::Is(word), broke)
            }
            _ => (Answer::Defer, broke),
        }
    }

    fn quietly<T>(&self, call: impl FnOnce(&dyn Plug) -> Result<T, HookFailed>, null: T) -> T {
        if self.is_null() {
            return null;
        }
        match catch_unwind(AssertUnwindSafe(|| call(self.plug()))) {
            Ok(Ok(found)) => found,
            _ => {
                self.failed();
                null
            }
        }
    }

    /// P3.
    pub fn gate(&self, name: &str, record: &Value, facts: &Value) -> Answer<Alternative> {
        if let Some(row) = RecordRef::from_value(record)
            && let Some(gates) = GateQuestion::read_gates(facts)
        {
            return self
                .gate_question(GateQuestion::new(name, row, &gates))
                .map(Into::into);
        }
        self.decided(Point::Gates, |plug| plug.gate(name, record, facts))
            .0
    }

    /// P4: words, or DEFER.
    pub fn text(&self, record: &Value, text: &Str) -> Answer<Str> {
        if let Some(row) = RecordRef::from_value(record) {
            return self.text_question(TextQuestion::new(row, text));
        }
        self.ask(|plug| plug.text(record, text), || NULL.text(record, text))
            .0
    }

    /// P5: core's backend, or the channel the plug named.
    pub fn sender(&self, record: &Value) -> Sender {
        let answer = match RecordRef::from_value(record) {
            Some(row) => self.ask(
                |plug| plug.sender_question(row.into()),
                || Ok(Answer::Defer),
            ),
            None => self.ask(|plug| plug.sender(record), || NULL.sender(record)),
        };
        match answer.0 {
            Answer::Defer => Sender::Backend,
            Answer::Is(channel) => {
                let concurrent = catch_unwind(AssertUnwindSafe(|| channel.pools()))
                    .is_ok_and(|pools| pools == Ok(true));
                Sender::Channel {
                    channel,
                    concurrent,
                }
            }
        }
    }

    /// P6.
    pub fn outcome(&self, record: &Value, outcome: &str) -> Answer<Alternative> {
        if let Some(row) = RecordRef::from_value(record) {
            return self
                .outcome_question(OutcomeQuestion::new(row, outcome))
                .map(Into::into);
        }
        self.decided(Point::Outcome, |plug| plug.outcome(record, outcome))
            .0
    }

    /// P7.
    pub fn schedule(&self, record: &Value, due: &Value) -> Answer<Alternative> {
        if let Some(row) = RecordRef::from_value(record) {
            return self
                .schedule_question(ScheduleQuestion::from_due(row, due))
                .map(Into::into);
        }
        self.decided(Point::Schedule, |plug| plug.schedule(record, due))
            .0
    }

    /// P8: the errand the plug answered, or DEFER.
    pub fn tick(&self, view: &dyn View) -> Answer<Box<dyn Errand>> {
        self.tick_question(view.into())
    }

    /// P22: the errand the plug answered while recovery is paused, or DEFER.
    pub fn resident(&self, view: &dyn View) -> Answer<Box<dyn Errand>> {
        self.resident_question(view.into())
    }

    /// P9: a route to start the watcher outside Codex's job, or DEFER.
    pub fn start_route(&self, request: &Value) -> Answer<Box<dyn StartRoute>> {
        self.start_request(request.into())
    }

    /// P10: fields for one surface, or DEFER.
    pub fn surface(&self, name: Surface, facts: &Value) -> Answer<Value> {
        self.surface_question(SurfaceFacts::new(name, facts))
            .map(Into::into)
    }

    /// P11 as the claim asks it: the answer, and whether this very call raised.
    pub fn claim_ledger_checked(
        &self,
        connection: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> (Answer<Alternative>, bool) {
        if let Some(record) = RecordRef::from_value(record) {
            let (answer, broke) =
                self.claim_question_checked(ClaimQuestion::new(connection, record, now, carried));
            return (answer.map(Into::into), broke);
        }
        self.decided(Point::ClaimLedger, |plug| {
            plug.claim_ledger(connection, record, now, carried)
        })
    }

    pub fn claim_ledger(
        &self,
        connection: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> Answer<Alternative> {
        self.claim_ledger_checked(connection, record, now, carried)
            .0
    }

    /// P12: how many sends may wait for their receipts at once.
    pub fn partition(&self, records: &[Value]) -> i64 {
        if self.is_null() {
            return 1;
        }
        if let Some(rows) = PartitionQuestion::read_records(records) {
            return self.partition_question(PartitionQuestion::new(&rows));
        }
        // Scripted lists with non-objects still reach their provider intact.
        match self
            .ask(|plug| plug.partition(records), || NULL.partition(records))
            .0
        {
            Answer::Is(found) => hands::workers(Some(&found)),
            Answer::Defer => hands::workers(None),
        }
    }

    /// P13.
    pub fn supervise(&self, facts: &Value) -> Answer<Alternative> {
        self.supervision_question(facts.into()).map(Into::into)
    }

    /// P21: `{"tasks", "threads"}` or None - NULL's, a plug that does not want P21 now, a hook that raised, and any
    /// answer not exactly that shape.
    pub fn power(&self, facts: &Value) -> Option<Value> {
        self.power_question(facts.into())
            .map(PowerAnswer::into_value)
    }

    /// P14. Its answer is not read.
    pub fn moved(&self, record: &Value, state: &str) {
        if let Some(row) = RecordRef::from_value(record) {
            return self.movement(Movement::new(row, state));
        }
        let _ = self.ask(
            |plug| plug.moved(record, state),
            || NULL.moved(record, state),
        );
    }

    /// P15.
    pub fn delivery(&self, record: &Value) -> Answer<Alternative> {
        if let Some(row) = RecordRef::from_value(record) {
            return self.delivery_question(row.into()).map(Into::into);
        }
        self.decided(Point::Delivery, |plug| plug.delivery(record))
            .0
    }

    /// P16: the route the plug names, a queued answer, or DEFER (core's own wait).
    pub fn unloaded(&self, record: &Value) -> UnloadedAnswer {
        if let Some(row) = RecordRef::from_value(record) {
            return self.unloaded_question(row.into()).into();
        }
        let raw = self
            .ask(|plug| plug.unloaded(record), || NULL.unloaded(record))
            .0;
        Self::route_answer(raw.checked(|answer| answer.try_into().ok())).into()
    }

    /// P23 (v0.6.27 beta): asked only while the plug wants it (the P20/P21 pattern), so NULL - the standard edition - is
    /// never asked and answers DEFER; an answer outside P23's set, a hook that raised or panicked, is DEFER.
    pub fn verify(&self, record: &Value) -> Answer<Alternative> {
        if !self.wants(Point::Verify) {
            return Answer::Defer;
        }
        if let Some(q) = VerifyQuestion::from_told(record) {
            return self.verify_wanted(q).map(Into::into);
        }
        self.decided(Point::Verify, |plug| plug.verify(record)).0
    }

    /// P17.
    pub fn admission(&self, failure: &Value) -> Answer<Alternative> {
        if let Some(row) = RecordRef::from_value(failure) {
            return self.admission_question(row.into()).map(Into::into);
        }
        self.decided(Point::Admission, |plug| plug.admission(failure))
            .0
    }

    /// P19: the plug's Widening words, sorted; none for anything else.
    pub fn eligibility(&self) -> Vec<String> {
        self.widenings()
            .into_iter()
            .map(|word| word.as_str().to_owned())
            .collect()
    }

    /// P18: the plug's SessionKind words, sorted; none otherwise.
    pub fn sessions(&self) -> Vec<String> {
        self.session_kinds()
            .into_iter()
            .map(|word| word.as_str().to_owned())
            .collect()
    }

    /// Plug.wants, true only if it says true: NULL and a failure want nothing.
    pub fn wants(&self, point: Point) -> bool {
        self.quietly(|plug| plug.wants(point), false)
    }

    pub fn start_held(&self) -> Value {
        self.quietly(|plug| plug.start_held(), Null)
    }

    pub fn supervise_held(&self) -> Value {
        self.quietly(|plug| plug.supervise_held(), Null)
    }

    /// `plug.served_elsewhere`, read as `runtime/app.py` reads it (the plug's own property, not through `consult`):
    /// NULL's none, and none where it raised - which is not counted among the hooks that failed.
    pub fn served_elsewhere(&self) -> Vec<String> {
        if self.is_null() {
            return Vec::new();
        }
        match catch_unwind(AssertUnwindSafe(|| self.plug().served_elsewhere())) {
            Ok(Ok(found)) => found,
            _ => Vec::new(),
        }
    }

    /// The recoveries the plug keeps in a place of its own, or None where it could not say.
    pub fn recoveries(&self) -> Option<Vec<KeptRecovery>> {
        if self.is_null() {
            return Some(Vec::new());
        }
        self.quietly(|plug| plug.recoveries().map(Some), None)
    }

    /// Tell the plug which Codex this process drives: NULL is told nothing.
    pub fn codex(&self, codex_exe: &str, codex_home: &str) {
        self.quietly(|plug| plug.codex(codex_exe, codex_home), ());
    }

    /// Plug.conversation_off, as `codex` is told.
    pub fn conversation_off(&self, thread_id: &str) {
        self.quietly(|plug| plug.conversation_off(thread_id), ());
    }
}

/// `QUEUED`: P16's two answers core carries out as its ordinary send.
pub const QUEUED: &[Alternative] = &[Alternative::QueueForOpen, Alternative::ToSession];

/// `guard(plug)`: NULL for none.
pub fn guard(plug: Option<Box<dyn Plug>>) -> Guarded {
    plug.map_or_else(Guarded::null, Guarded::new)
}
