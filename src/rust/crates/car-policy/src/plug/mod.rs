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

use car_machine::json::{Str, Value};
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

    /// `consult`: ask the plug at one point, and whether this very call raised. A hook that fails (an `Err`, or a
    /// panic) answers DEFER, as NULL does, and is counted; NULL itself is not asked.
    fn ask<T>(&self, call: impl FnOnce(&dyn Plug) -> Hook<T>) -> (Answer<T>, bool) {
        let Held::Plug(plug) = &self.held else {
            return (Answer::Defer, false);
        };
        match catch_unwind(AssertUnwindSafe(|| call(plug.as_ref()))) {
            Ok(Ok(answer)) => (answer, false),
            _ => {
                self.failed();
                (Answer::Defer, true)
            }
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

    /// Plug.wants, true only if it says true: NULL and a failure want nothing.
    pub fn wants(&self, point: Point) -> bool {
        self.quietly(|plug| plug.wants(point), false)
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
