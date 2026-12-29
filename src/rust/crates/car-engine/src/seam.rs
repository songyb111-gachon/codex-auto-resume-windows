//! What the engine is handed: its store, its reader of Codex, its backend, and the few things of the watcher's it asks.
//!
//! The reference engine is handed duck-typed objects (`Engine(store, source, backend, ...)`) and imports none of
//! their modules (`tests/test_stack.py` EDGES: engine reaches codex, machine, policy, scheduler and words only). Here
//! each is a trait, keyword for keyword the methods the engine calls, so that:
//!
//! * [`Store`] - car-store's `Store` is implemented over it by whoever holds both (the harness's `EngineStore` today,
//!   car-watcher at its seat): cargo gives car-engine no edge to car-store, as the reference has none.
//! * [`Source`] - car-codex's `LocalSource` as the engine reads it, with the two pure readers of a failure the reference's
//!   engine imports from `codex/payload.py` (`detect`, `admissible`): implemented over car-codex where the engine is
//!   wired (car-watcher's `join::codex::CodexSource`), and by any stand-in.
//! * [`Backend`] - the S3.3 seam (`codex/transport.py`, `appserver.py`, `pairing.py`). Every call and attribute the
//!   engine reads of the reference's `Backend` is a method here, an attribute the reference reads with
//!   `getattr(backend, name, default)` a method whose default is that default. car-watcher's `join::codex::Transport`
//!   implements it over car-codex's `transport::Backend`.
//!
//! B17 (seat a1b17): car-engine names no crate that reads Codex. The reference's engine imports `codex.payload`
//! (test_stack's EDGES allow engine -> codex); here those readers are asked of the [`Source`] the engine is handed, and
//! the adapters over car-codex live in the crate that wires the engine.
//! * [`OnceWords`] - `control/oncewords.py`'s file of a person's words for this time (car-control's, later).
//!
//! Typed methods retain diagnostics. Older providers supply the class alone.

use std::collections::BTreeSet;

use crate::caught::scalar_defaults;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::domain::usage::UsageRequests;
use car_machine::json::{
    Map, Str,
    Value::{self, Null},
};
use car_machine::lax::{Fault, Lax, Number};
use car_machine::pyval::Py;
use car_policy::classify::gates::{Limits, Vector};
use car_policy::plug::{Guarded, Point};

pub use car_scheduler::{Correlate, Row, SessionSettings, Withdrawn};

/// `store.reserve_detailed(...)`'s keywords. `ledger` is the engine's plug - here `plugged`, whether it is not NULL's
/// (`not ledger.null`), which decides every plug branch of the claim - and `carried` what the send carries of its
/// answers, which its ledger pays for (P11, asked by car-store's `reserve_ledgered` for a plugged claim only).
#[derive(Clone, Debug)]
pub struct Claim {
    pub plugged: bool,
    pub limits: Limits,
    pub gates: Vector,
    pub carried: BTreeSet<Point>,
    pub quiet_until: Option<f64>,
    pub relaxed: Option<String>,
    pub resend: Option<(f64, f64)>,
    pub forced: bool,
    pub caps: (f64, f64),
}

/// `store.register(detection, now, ...)`'s keywords.
#[derive(Clone, Debug)]
pub struct Register {
    pub state: crate::RecordState,
    pub next_retry_at: f64,
    pub owner_id: Option<String>,
    pub failed_turn_progress: Value,
    pub legacy_carry: Value,
    pub limits: Limits,
    pub hold: Value,
    pub home_key: String,
    /// The default home's folder key where the record is the default home's, else empty.
    pub folder: String,
    pub task_print: Value,
    pub context_tokens: Value,
}

/// (claimed, refusing gate, reason).
pub type Claimed = (bool, Option<String>, Option<String>);

/// One record and its conversation's consent at a single admission check.
#[derive(Debug, PartialEq)]
pub struct RecordFacts<R = Row> {
    pub record: Option<R>,
    pub thread_enabled: bool,
}

/// The store settings for one decision. Later checks read them again.
#[derive(Debug, PartialEq)]
pub struct Session {
    pub enabled: bool,
    pub observe_only: bool,
    pub armed_at: Value,
    pub poll_seconds: Value,
}

pub use crate::storeview::Detection;
pub use crate::{ClaimDecision, Consent};

pub type GuardBody<'a, T> = &'a mut dyn FnMut(T) -> Value;
pub type GuardReply = Result<Value, Fault>;

/// The engine's store: the reference's `Store` methods the engine calls, beyond the watch's.
pub trait Store: car_scheduler::Store {
    fn queue_digest(&self, _id: &str, _save: Option<&str>) -> Py<Option<String>> {
        Ok(None)
    }

    /// A transient store has no prior session. A persisted journal can recognize repeat results.
    fn entered_before(&self, _id: &str, _state: &str) -> Py<bool> {
        Ok(false)
    }

    /// Bind a watcher engine to its physical folder before its first read.
    fn bind_home(&self, _home: &str, _default: &str) -> Result<(), Fault> {
        Ok(())
    }

    /// A row handed to dispatch can predate a change of default.
    fn owns_record(&self, _id: &str, _folder: &str) -> Result<bool, Fault> {
        Ok(true)
    }

    /// No snapshot or a failed snapshot means the caller asks for consent
    /// first and reads the record only if it still needs it.
    fn record_facts(&self, _interruption_id: &str, _thread_id: &str) -> Option<Py<RecordFacts>> {
        None
    }

    /// One request as it stands now, including a zero time for an unreadable request.
    fn usage_check_asked(&self, interruption_id: &str, now: f64) -> Py<Value> {
        Ok(self
            .usage_checks_asked(now)?
            .swap_remove(interruption_id)
            .unwrap_or(Null))
    }

    fn session(&self) -> Py<Session> {
        use crate::py::{get, truthy};
        let mut settings = self.settings()?;
        Ok(Session {
            enabled: truthy(get(&settings, "enabled")),
            observe_only: truthy(get(&settings, "observe_only")),
            armed_at: settings.swap_remove("armed_at").unwrap_or(Null),
            poll_seconds: settings.swap_remove("poll_seconds").unwrap_or(Null),
        })
    }

    fn record_gates(&self, interruption_id: &str, gates: &Vector, now: f64) -> Py<()>;
    fn record_would_send(
        &self,
        interruption_id: &str,
        gates: &Vector,
        now: f64,
        next_retry_at: f64,
    ) -> Py<bool>;
    /// `with store.submission_guard(key) as permitted:` - `body` runs inside the write lock.
    fn submission_guard(
        &self,
        interruption_id: &str,
        body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value>;
    fn submission_consent(
        &self,
        id: &str,
        body: &mut dyn FnMut(Option<bool>) -> Value,
    ) -> Py<Value> {
        self.submission_guard(id, &mut |allowed| body(Some(allowed)))
    }
    fn recent_claims(&self, thread_id: &str, since: f64) -> Py<Vec<Value>>;
    fn recent_claim_count(&self, thread_id: &str, since: f64) -> Py<i64>;
    fn others_in_flight(&self, thread_id: &str, exclude: &str) -> Py<i64>;
    fn reserve_detailed(&self, interruption_id: &str, now: f64, claim: &Claim) -> Py<Claimed>;
    fn refund_launch(
        &self,
        before: &Row,
        _submitted: &Value,
        target: &str,
        reason: &str,
        now: f64,
        next: f64,
    ) -> Py<bool> {
        let key = crate::py::text_of(before, "interruption_id").ok_or("KeyError")?;
        // Older stores cannot release a resend to submission_unknown.
        // Restore only the previous submission fields, never a stop flag.
        if target == "submission_unknown" {
            let mut changes = Row::new();
            for field in [
                "state",
                "last_error",
                "submitted_at",
                "last_claim_at",
                "attempt_count",
                "gate_eval",
                "gate_eval_at",
            ] {
                changes.insert(field.into(), crate::py::get(before, field).clone());
            }
            self.update(key, &changes, Some(now), None, 0)?;
            return Ok(true);
        }
        self.release_claim(key, target, reason, now, Some(next))
    }
    fn release_claim(
        &self,
        interruption_id: &str,
        target: &str,
        reason: &str,
        now: f64,
        next_retry_at: Option<f64>,
    ) -> Py<bool>;
    fn default_owner(&self, _row: &Row) -> Py<Option<String>> {
        Ok(None)
    }
    fn claimed_on_thread(&self, thread_id: &str) -> Py<Vec<Row>>;
    fn chain_parent(
        &self,
        thread_id: &str,
        turn_id: &str,
        owner_id: Option<&str>,
    ) -> Py<Option<Row>>;
    fn register(&self, detection: &Row, now: f64, options: &Register) -> Py<bool>;
    fn thread_tier(&self, thread_id: &str) -> Py<Value>;
    fn enrol_conversation(&self, thread_id: &str, tier: &str, now: f64) -> Py<bool>;
    fn hold_changed(&self, interruption_id: &str, task_print: &Value, now: f64) -> Py<bool>;
    fn hold_waiting(&self, interruption_ids: &[String], hold: &str, now: f64) -> Py<i64>;
    fn cancel_waiting(&self, interruption_ids: &[String], now: f64, reason: &str)
    -> Py<Vec<Value>>;
    fn open_objection_window(&self, interruption_id: &str, until: f64, now: f64) -> Py<bool>;
    fn raise_notice(&self, notice_key: &str, thread_id: &str, kind: &str, now: f64) -> Py<bool>;
    fn watcher_status(&self) -> Py<Option<Row>>;
    fn usage_checks_asked(&self, now: f64) -> Py<Row>;
    fn usage_snapshot(&self, now: f64) -> Row {
        self.usage_checks_asked(now).unwrap_or_default()
    }
    fn usage_left(
        &self,
        key: &str,
        _token: &Value,
        now: f64,
        why: Option<&str>,
    ) -> Result<(), Fault> {
        match why {
            Some(why) => self.usage_not_checked(key, now, why),
            None => self.usage_check_taken(key).map(|_| ()),
        }
        .map_err(Fault::from_class)
    }
    fn usage_not_checked(&self, interruption_id: &str, now: f64, why: &str) -> Py<()>;
    fn usage_check_taken(&self, interruption_id: &str) -> Py<Value>;
    /// What a reading said, written of the record, and the request of `asked` it answers taken once it is: the
    /// product's store keeps the request while the answer cannot be written, and one made since.
    fn usage_answered(
        &self,
        interruption_id: &str,
        asked: f64,
        now: f64,
        read: &str,
    ) -> Py<Option<Row>>;
    /// Whether the request of `asked` was answered before, its file left behind: it is taken, and nothing is read.
    fn usage_check_done(&self, _interruption_id: &str, _asked: f64, _now: f64) -> bool {
        false
    }
    /// An unreadable click time defers the wake decision.
    fn retried_at(&self, _interruption_id: &str, _at: f64) -> Result<bool, Fault> {
        Ok(false)
    }
    fn early_check_asked(&self, now: f64) -> Py<bool>;
    fn early_check_taken(&self) -> Py<()>;
    crate::caught::store_scalars!(scalar_defaults);

    fn try_session(&self) -> Result<SessionSettings, Fault> {
        self.session().map(Into::into).map_err(Fault::from_class)
    }

    fn try_record_facts(
        &self,
        id: &str,
        thread: &str,
    ) -> Option<Result<RecordFacts<Record>, Fault>> {
        self.record_facts(id, thread).map(|answer| {
            answer
                .map(|facts| facts.map(Record::from_row))
                .map_err(Fault::from_class)
        })
    }

    fn try_recent_claims(&self, thread: &str, since: f64) -> Result<Vec<Lax<Number>>, Fault> {
        self.recent_claims(thread, since)
            .map(|claims| claims.into_iter().map(Lax::decode).collect())
            .map_err(Fault::from_class)
    }

    fn try_default_owner(&self, row: RecordRef<'_>) -> Result<Option<String>, Fault> {
        self.default_owner(row.to_row()).map_err(Fault::from_class)
    }

    fn try_claimed_on_thread(&self, thread: &str) -> Result<Vec<Record>, Fault> {
        self.claimed_on_thread(thread)
            .map(|rows| rows.into_iter().map(Record::from_row).collect())
            .map_err(Fault::from_class)
    }

    fn try_chain_parent(
        &self,
        thread: &str,
        turn: &str,
        owner: Option<&str>,
    ) -> Result<Option<Record>, Fault> {
        self.chain_parent(thread, turn, owner)
            .map(|row| row.map(Record::from_row))
            .map_err(Fault::from_class)
    }

    fn try_register(
        &self,
        detection: &Detection,
        now: f64,
        options: &Register,
    ) -> Result<bool, Fault> {
        self.register(detection.as_ref().to_row(), now, options)
            .map_err(Fault::from_class)
    }

    fn try_usage_checks_asked(&self, now: f64) -> Result<UsageRequests, Fault> {
        self.usage_checks_asked(now)
            .map(UsageRequests)
            .map_err(Fault::from_class)
    }

    fn try_usage_snapshot(&self, now: f64) -> UsageRequests {
        UsageRequests(self.usage_snapshot(now))
    }

    fn try_usage_answered(
        &self,
        id: &str,
        asked: f64,
        now: f64,
        read: &str,
    ) -> Result<Option<Record>, Fault> {
        self.usage_answered(id, asked, now, read)
            .map(|row| row.map(Record::from_row))
            .map_err(Fault::from_class)
    }

    fn try_usage_check_done(&self, id: &str, asked: f64, now: f64) -> bool {
        self.usage_check_done(id, asked, now)
    }

    /// `with store.errand_guard(held=held) as permitted:` (P8's errand, store/plugclaims.py): `body` runs inside the
    /// write lock; `held` is asked there only where the store permits. A store that has none raises AttributeError,
    /// which the errand meets as the reference's raise.
    fn errand_guard(
        &self,
        _held: &mut dyn FnMut() -> Py<bool>,
        _body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        Err("AttributeError")
    }
    /// `reserve_detailed(..., ledger=plug)`: the claim with the plug's ledger asked last (P11). A store that cannot
    /// ask it claims as with a ledger that defers.
    fn reserve_ledgered(
        &self,
        interruption_id: &str,
        now: f64,
        claim: &Claim,
        _ledger: &Guarded,
    ) -> Py<Claimed> {
        self.reserve_detailed(interruption_id, now, claim)
    }
    /// `reserve_record(record, now, ledger=plug, quiet_until=...)` (P2, store/plugclaims.py). AttributeError where the
    /// store has none: the record costs itself (`plug_record_check_failed`).
    fn reserve_record(
        &self,
        _record: &Map,
        _now: f64,
        _ledger: &Guarded,
        _quiet_until: Option<f64>,
    ) -> Py<Claimed> {
        Err("AttributeError")
    }
    /// `with store.record_guard(record, plug, now) as permitted:` - `body` runs inside the write lock.
    fn record_guard(
        &self,
        _record: &Map,
        _ledger: &Guarded,
        _now: f64,
        _body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        Err("AttributeError")
    }

    fn try_submission_consent(&self, id: &str, body: GuardBody<'_, Consent>) -> GuardReply {
        self.submission_consent(id, &mut |permission| body(permission.into()))
            .map_err(Fault::from_class)
    }
    fn try_submission_guard(&self, id: &str, body: GuardBody<'_, bool>) -> GuardReply {
        self.try_submission_consent(id, &mut |permission| body(permission == Consent::Granted))
    }
    fn try_reserve_detailed(
        &self,
        id: &str,
        now: f64,
        claim: &Claim,
    ) -> Result<ClaimDecision, Fault> {
        self.reserve_detailed(id, now, claim)
            .map(Into::into)
            .map_err(Fault::from_class)
    }
    fn try_reserve_ledgered(
        &self,
        id: &str,
        now: f64,
        claim: &Claim,
        ledger: &Guarded,
    ) -> Result<ClaimDecision, Fault> {
        self.reserve_ledgered(id, now, claim, ledger)
            .map(Into::into)
            .map_err(Fault::from_class)
    }
    fn try_reserve_record(
        &self,
        row: RecordRef<'_>,
        now: f64,
        ledger: &Guarded,
        quiet: Option<f64>,
    ) -> Result<ClaimDecision, Fault> {
        self.reserve_record(row.to_row(), now, ledger, quiet)
            .map(Into::into)
            .map_err(Fault::from_class)
    }
    fn try_record_guard(
        &self,
        row: RecordRef<'_>,
        ledger: &Guarded,
        now: f64,
        body: GuardBody<'_, bool>,
    ) -> GuardReply {
        self.record_guard(row.to_row(), ledger, now, body)
            .map_err(Fault::from_class)
    }
    fn try_errand_guard(
        &self,
        held: &mut dyn FnMut() -> Result<bool, Fault>,
        body: GuardBody<'_, bool>,
    ) -> GuardReply {
        crate::caught::with_check(held, |check| {
            self.errand_guard(check, body).map_err(Fault::from_class)
        })
    }
    fn try_refund_launch(
        &self,
        before: RecordRef<'_>,
        submitted: &Value,
        target: &str,
        reason: &str,
        now: f64,
        next: f64,
    ) -> Result<bool, Fault> {
        self.refund_launch(before.to_row(), submitted, target, reason, now, next)
            .map_err(Fault::from_class)
    }
    fn try_release_claim(
        &self,
        id: &str,
        target: &str,
        reason: &str,
        now: f64,
        next: Option<f64>,
    ) -> Result<bool, Fault> {
        self.release_claim(id, target, reason, now, next)
            .map_err(Fault::from_class)
    }
}

/// The first look borrows the source and its list until the readings are dropped.
pub type Projections<'a> = Box<dyn Iterator<Item = Py<Map>> + 'a>;

/// The engine's reader of Codex: `LocalSource`'s methods the engine calls, beyond the watch's.
pub trait Source: car_scheduler::Source {
    /// One reading per conversation, in order, for the tick's first look.
    /// A final check before a send always uses a new scalar reading.
    fn projections<'a>(&'a self, thread_ids: &'a [String]) -> Projections<'a> {
        Box::new(thread_ids.iter().map(move |id| self.projection(id)))
    }

    fn latest(&self, thread_id: &str) -> Py<Option<Map>>;
    /// Whether the conversation is archived, deleted or otherwise none this product recovers, so that no history of it
    /// will come; None where that cannot be read now. A reader that cannot tell says so of each: a failure its history
    /// does not show has then ended (v0.6.26).
    fn gone(&self, _thread_id: &str) -> Option<bool> {
        Some(true)
    }
    fn progress(&self, thread_id: &str, after_ordinal: &Value) -> Py<Map>;
    /// `latest_failures(since, needs_you=..., admissible=..., shapes=...)`.
    fn latest_failures(
        &self,
        since: f64,
        needs_you: &[&str],
        admissible: bool,
        shapes: bool,
    ) -> Py<Vec<Map>>;
    fn passed_over(&self, since: f64, before: f64, known: &BTreeSet<String>) -> Py<Map>;
    /// b2fix (beta.2 review): `passed_over` for a look that comes back every minute (NU5's unknown labels): Codex's
    /// reader remembers each failed turn's owner for the watcher's run (`LocalSource::passed_over_remembered`); a
    /// source that keeps nothing answers `passed_over`'s.
    fn passed_over_remembered(&self, since: f64, before: f64, known: &BTreeSet<String>) -> Py<Map> {
        self.passed_over(since, before, known)
    }
    fn reset_hint(&self, thread_id: &str, turn_id: &str) -> Py<Map>;
    /// v0.6.27 beta (seat nu-a, NU6): `LocalSource::failure_snapshot` - the rate-limit snapshot before a failed turn
    /// whose error tag this version does not know. A source that keeps no rollouts (the proxy's, the reference's
    /// stand-ins) answers the unknown hint (car-codex's `payload::unknown_reset()`), so nothing is ever corroborated
    /// there and its traces stay v0.6.26's. No default: the hint is car-codex's value, which the engine does not name
    /// (B17), so each source answers it (seat intodev).
    fn failure_snapshot(&self, thread_id: &str, turn_id: &str) -> Py<Map>;
    /// Seat b2red: whether this source can say what the usage was at a failure's time (`failure_snapshot`), and so
    /// whether NU6 may corroborate a failure it brings. Only the product's reader can (`Codex`); a source that answers
    /// the unknown hint is never asked for `unknown` failures or their shapes, so at the defaults it is asked v0.6.26's
    /// read exactly (`latest_failures(since)`, the tag's test_needs_you, test_plug_points and test_engine test_06).
    fn corroborates(&self) -> bool {
        false
    }
    fn turn_markers(&self, thread_id: &str, turn_id: &str, markers: &[String]) -> Py<Vec<String>>;
    fn turn_progress(&self, thread_id: &str, turn_id: &str) -> Py<Option<bool>>;
    fn turn_observation(&self, thread_id: &str, turn_id: &str, marker: &str) -> Py<Map>;
    fn marker_presence(&self, thread_id: &str, marker: &str) -> Py<Map>;
    fn projection(&self, thread_id: &str) -> Py<Map>;
    fn project_key(&self, thread_id: &str) -> Py<Option<String>>;
    fn task_facts(&self, thread_id: &str, fingerprint: bool, tokens: bool) -> Py<Map>;
    fn stalled_turns(&self, since: f64, quiet_seconds: f64, now: f64) -> Py<Vec<Map>>;
    fn activity(&self, threads: &[String], now: f64, booted: &Value) -> Py<Map>;
    fn newer_than_engine(
        &self,
        thread_id: &str,
        kinds: &BTreeSet<String>,
        engine_version: &Value,
    ) -> Py<bool>;
    fn taken(
        &self,
        thread_id: &str,
        kinds: &BTreeSet<String>,
        widened: &BTreeSet<String>,
    ) -> Py<bool>;
    /// `source.session_kinds = kinds; source.widened = widened` (engine/kinds.py).
    fn set_kinds(&mut self, kinds: &BTreeSet<String>, widened: &BTreeSet<String>);
    /// `codex.payload.detect(row)`: the failure a row of `latest`/`latest_failures` records, or None. Pure: it reads
    /// the row it is handed and nothing of Codex.
    fn detect(&self, row: &Value) -> Py<Option<Map>>;
    /// `codex.payload.admissible(row)`: the failure of a row that P17's admission may take up, or None. Pure.
    fn admissible(&self, row: &Value) -> Py<Option<Map>>;
    /// `codex.payload.needing(row, kinds)`: the failure of a row whose category is one of `kinds`, or None (NU6 reads
    /// a corroborated failure's turn, which Codex's history still calls unknown, with it). Pure.
    fn needing(&self, row: &Value, kinds: &[&str]) -> Py<Option<Map>>;
}

/// The launch guard a send is handed (`store.submission_guard(key)`): entered once, `body` run with whether the
/// launch is permitted, inside the store's write lock. The launch itself is the body: a backend starts `codex queue`
/// inside it, as codex/transport.py does inside `with launch_guard as permitted:`, so a Cancel, a Pause or a
/// conversation switched off that commits a moment before cannot be launched past. A backend that reads the permission
/// and launches after `enter` returns sends under a doubt the reference holds.
pub trait LaunchGuard {
    /// Recheck external state after slow transport preparation, before taking the write lock.
    fn prepared(&self) -> bool {
        true
    }
    fn enter(&self, body: &mut dyn FnMut(bool) -> Value) -> Py<Value>;
    /// The record whose `store.submission_guard(key)` this is, where there is one: what a backend that is handed the
    /// reference's own guard object (the scenario proxy's, asked back over a pipe) builds it from.
    fn key(&self) -> Option<&str> {
        None
    }
}

/// The Codex processes: `codex queue`, the App Server's queue delete, the loaded-thread inventory and the usage probe
/// (`codex/transport.py` `Backend`, S3.3's). The defaults are what `getattr(backend, name, default)` reads of a backend
/// without that attribute.
pub trait Backend {
    /// `app_identity()`: the app's process identity, or `None` (`Value::Null`).
    fn app_identity(&self) -> Py<Value>;
    /// A home may need its own writer lock to establish which app serves it.
    fn app_for_thread(&self, _thread_id: &str) -> Py<Value> {
        self.app_identity()
    }
    /// `loaded(thread_id, app_identity)`: "loaded", "notLoaded", "elsewhere" or "unknown".
    fn loaded(&self, thread_id: &str, app_identity: &Value) -> Py<Value>;
    /// `usage()`: `{"available", "reset_at", "limit_type", "reason"}`.
    fn usage(&self) -> Py<Value>;
    /// A known routing refusal should not spend a daily claim. Recheck at launch.
    fn queue_ready(&self) -> bool {
        true
    }
    /// `send(thread_id, prompt, launch_guard=...)`: `{"outcome", ...}` (anything else is unknown).
    fn send(&self, thread_id: &str, prompt: &Str, launch_guard: &dyn LaunchGuard) -> Py<Value>;
    /// `delete_queue(thread_id, queue_id)`: only `True` is a delete.
    fn delete_queue(&self, thread_id: &str, queue_id: &str) -> Py<Value>;
    /// `app_look` (#58's follow-up): "unmatched" where the last look found the app's process and no server.
    fn app_look(&self) -> Value {
        Null
    }
    /// `app_unmatched_reason` (v0.6.26).
    fn app_unmatched_reason(&self) -> Value {
        Null
    }
    /// `protocol_results` (v0.6.26): method -> (result, time) of the helper's last answers.
    fn protocol_results(&self) -> Value {
        Null
    }
    /// `session_holder` (v0.6.16-beta.4): the pid and creation time of the session `loaded` found holding a
    /// conversation elsewhere.
    fn session_holder(&self) -> Value {
        Null
    }
    /// `engine_version`: the engine's `codex --version`.
    fn engine_version(&self) -> Value {
        Null
    }
    /// `holder(thread_id)`, or `None` for a backend with no such call (then "unknown").
    fn holder(&self, _thread_id: &str) -> Option<Py<Value>> {
        None
    }
    /// `send` as a worker may call it beside others (P12, engine/launches.rs): the backend's send bound so that it can
    /// run on another thread. None where this backend's send cannot leave the tick thread: its sends go inline.
    fn worker_send(&self) -> Option<WorkerSend> {
        None
    }
}

/// The backend's send as a worker calls it: `send(thread_id, prompt, launch_guard=...)`.
pub type WorkerSend =
    std::sync::Arc<dyn Fn(&str, &Str, &dyn LaunchGuard) -> Py<Value> + Send + Sync>;

/// One backend held by the engine and by whoever built it (the watcher's App keeps `self._backend` beside the engine
/// that drives it: the evaluator, the layout watch and `engine_moved` read the same object).
impl<T: Backend + ?Sized> Backend for std::sync::Arc<T> {
    fn app_identity(&self) -> Py<Value> {
        (**self).app_identity()
    }
    fn app_for_thread(&self, thread_id: &str) -> Py<Value> {
        (**self).app_for_thread(thread_id)
    }
    fn loaded(&self, thread_id: &str, app_identity: &Value) -> Py<Value> {
        (**self).loaded(thread_id, app_identity)
    }
    fn usage(&self) -> Py<Value> {
        (**self).usage()
    }
    fn send(&self, thread_id: &str, prompt: &Str, launch_guard: &dyn LaunchGuard) -> Py<Value> {
        (**self).send(thread_id, prompt, launch_guard)
    }
    fn delete_queue(&self, thread_id: &str, queue_id: &str) -> Py<Value> {
        (**self).delete_queue(thread_id, queue_id)
    }
    fn app_look(&self) -> Value {
        (**self).app_look()
    }
    fn app_unmatched_reason(&self) -> Value {
        (**self).app_unmatched_reason()
    }
    fn protocol_results(&self) -> Value {
        (**self).protocol_results()
    }
    fn session_holder(&self) -> Value {
        (**self).session_holder()
    }
    fn engine_version(&self) -> Value {
        (**self).engine_version()
    }
    fn holder(&self, thread_id: &str) -> Option<Py<Value>> {
        (**self).holder(thread_id)
    }
    fn worker_send(&self) -> Option<WorkerSend> {
        (**self).worker_send()
    }
}

/// A person's words for this time (`control/oncewords.py`'s `OnceWords`).
pub trait OnceWords {
    fn words(&self, interruption_id: &str) -> Py<Value>;
    fn preparing(
        &self,
        key: &str,
        folder: &str,
        proven: &dyn Fn() -> Py<bool>,
    ) -> Py<Option<Value>> {
        let words = self.words(key)?;
        Ok((words == Null || folder.is_empty() || proven()?).then_some(words))
    }
    /// True, False, or None for a file that cannot be had.
    fn unchanged(&self, interruption_id: &str, seen: &Value) -> Py<Value>;
    /// A file-backed sender also checks the revocable spending ticket.
    fn ready(&self, _key: &str, _spent: bool) -> Py<bool> {
        Ok(true)
    }
    /// Consume only if the entry under the writer lock still matches the words being sent.
    fn remove(&self, interruption_id: &str, seen: &Value) -> Py<Value>;
    fn forget(&self, _interruption_id: &str) -> Py<()> {
        Ok(())
    }
    fn restore(&self, interruption_id: &str, words: &Value) -> Py<()>;
    /// `prune(keep)`: every entry `keep` refuses is deleted; an error of `keep` ends the prune with it.
    fn prune(&self, keep: &mut dyn FnMut(&str) -> Py<bool>) -> Py<()>;
}
