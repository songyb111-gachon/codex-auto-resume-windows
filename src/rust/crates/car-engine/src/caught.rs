//! D15 inside the engine (review 6, S1): every seam wrapped so that a panic inside it - S3.3's transport, car-codex,
//! car-store, a person's words file - is the exception the reference meets at that call (`Err("Exception")`), and the
//! engine handles it exactly where the reference's `try`/`except` does: a read that fails is unknown, a send that fails
//! is `{"outcome": "unknown"}`, a record's look that fails costs that record alone. The wrapped seam traits live in
//! `seam.rs` and car-scheduler. `Engine::new` wraps what it is handed.

use std::collections::BTreeSet;

use car_machine::caught::catch;
use car_machine::domain::{
    newtypes::{HomeKey, InterruptionId},
    record::{Record, RecordRef},
    states::RecordState,
    usage::UsageRequests,
};
use car_machine::json::{
    Map, Str,
    Value::{self, Null},
};
use car_machine::lax::{Fault, Lax, Number};
use car_machine::pyval::Py;
use car_policy::classify::gates::Vector;
use car_policy::plug::Guarded;
use car_scheduler::{MarkerRow, QueueRow, RecordChanges, SessionSettings, TurnRow};

use crate::seam::{
    Backend, Claim, ClaimDecision, Claimed, Consent, Correlate, Detection, GuardBody, GuardReply,
    LaunchGuard, OnceWords, Projections, RecordFacts, Register, Row, Session, Source, Store,
    Withdrawn,
};

/// A seam whose panics are its exceptions.
pub struct Caught<T: ?Sized>(pub Box<T>);

fn held<T>(call: impl FnOnce() -> Py<T>) -> Py<T> {
    car_scheduler::caught(call)
}

// One boundary per fallible call. The signatures list only the successful type.
macro_rules! held_each {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> $out:ty;)+) => {
        $(fn $name(&self, $($arg: $ty),*) -> Py<$out> {
            held(|| self.0.$name($($arg),*))
        })+
    };
}

// Call the typed provider itself. Only an unwind substitutes a new fault.
macro_rules! typed_each {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> $out:ty;)+) => {
        $(fn $name(&self, $($arg: $ty),*) -> Result<$out, Fault> {
            catch(|| self.0.$name($($arg),*))
                .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
        })+
    };
}

impl car_scheduler::Store for Caught<dyn Store> {
    typed_each! {
        fn record(id: &InterruptionId) -> Option<Record>;
        fn records_with(states: &[RecordState], home: Option<&HomeKey>) -> Vec<Record>;
        fn followed_records(
            states: &[RecordState], home: Option<&HomeKey>, time: &dyn Fn() -> (f64, f64),
        ) -> Vec<Record>;
        fn select_records(
            states: &[RecordState], home: Option<&HomeKey>, wanted: &mut dyn FnMut(RecordRef<'_>) -> bool,
        ) -> Vec<Record>;
        fn update_record(
            id: &InterruptionId, changes: &RecordChanges, at: Option<f64>, event: Option<&str>, flags: i64,
        ) -> ();
        fn session_settings() -> SessionSettings;
        fn try_thread_enabled(thread: &str) -> bool;
        fn try_correlate(id: &str, turn: &str, now: f64, options: &Correlate) -> bool;
        fn try_release_withdrawn(id: &str, now: f64, proofs: &Withdrawn) -> bool;
    }

    held_each! {
        fn get(interruption_id: &str) -> Option<Row>;
        fn update(
            interruption_id: &str,
            changes: &Row,
            at: Option<f64>,
            event: Option<&str>,
            flags: i64,
        ) -> ();
        fn thread_enabled(thread_id: &str) -> bool;
        fn settings() -> Row;
        fn correlate(interruption_id: &str, recovery_turn_id: &str, now: f64, options: &Correlate) -> bool;
        fn release_withdrawn(interruption_id: &str, now: f64, proofs: &Withdrawn) -> bool;
        fn records_where(
            states: &[&str],
            home_key: Option<&str>,
            wanted: &mut dyn FnMut(&Row) -> bool,
        ) -> Vec<Row>;
    }
}

/// A legacy check can return only a class. Keep its complete fault if the
/// guard propagates it. A different failure of the guard still takes priority.
pub fn with_check(
    held: &mut dyn FnMut() -> Result<bool, Fault>,
    guard: impl FnOnce(&mut dyn FnMut() -> Result<bool, &'static str>) -> GuardReply,
) -> GuardReply {
    let mut failure = None;
    let answer = guard(&mut || {
        held().map_err(|fault| {
            let class = fault.class();
            failure = Some(fault);
            class
        })
    });
    match (answer, failure) {
        (Err(error), Some(original))
            if error.class() == original.class() && error.message().is_empty() =>
        {
            Err(original)
        }
        (answer, _) => answer,
    }
}

// The signatures shared by the compatibility defaults and the panic boundary.
macro_rules! scalar_defaults {
    ($($old:ident, $typed:ident($($arg:ident: $ty:ty),*) -> $out:ty;)+) => {$(
        fn $typed(&self, $($arg:$ty),*) -> Result<$out, Fault> {
            self.$old($($arg),*).map_err(Fault::from_class)
        }
    )+};
}
pub(crate) use scalar_defaults;

macro_rules! store_scalars {
    ($implement:ident) => {
        $implement! {
            queue_digest, try_queue_digest(id: &str, save: Option<&str>) -> Option<String>;
            entered_before, try_entered_before(id: &str, state: &str) -> bool;
            usage_check_asked, try_get_usage_request(id: &str, now: f64) -> Value;
            record_gates, try_record_gates(id: &str, gates: &Vector, now: f64) -> ();
            record_would_send, try_record_would_send(id: &str, gates: &Vector, now: f64, next: f64) -> bool;
            recent_claim_count, try_recent_claim_count(thread: &str, since: f64) -> i64;
            others_in_flight, try_others_in_flight(thread: &str, exclude: &str) -> i64;
            thread_tier, try_thread_tier(thread: &str) -> Value;
            enrol_conversation, try_enrol_conversation(thread: &str, tier: &str, now: f64) -> bool;
            hold_changed, try_hold_changed(id: &str, print: &Value, now: f64) -> bool;
            hold_waiting, try_hold_waiting(ids: &[String], hold: &str, now: f64) -> i64;
            cancel_waiting, try_cancel_waiting(ids: &[String], now: f64, reason: &str) -> Vec<Value>;
            open_objection_window, try_open_objection_window(id: &str, until: f64, now: f64) -> bool;
            raise_notice, try_post_notice(key: &str, thread: &str, kind: &str, now: f64) -> bool;
            watcher_status, try_watcher_status() -> Option<Row>;
            usage_not_checked, try_usage_not_checked(id: &str, now: f64, why: &str) -> ();
            usage_check_taken, try_usage_check_taken(id: &str) -> Value;
            early_check_asked, try_early_check_asked(now: f64) -> bool;
            early_check_taken, try_early_check_taken() -> ();
        }
    };
}
pub(crate) use store_scalars;

macro_rules! scalar_calls {
    ($($old:ident, $typed:ident($($arg:ident: $ty:ty),*) -> $out:ty;)+) => {
        held_each! { $(fn $old($($arg: $ty),*) -> $out;)+ }
        typed_each! { $(fn $typed($($arg: $ty),*) -> $out;)+ }
    };
}

impl Store for Caught<dyn Store> {
    store_scalars!(scalar_calls);
    typed_each! {
        fn try_submission_consent(id: &str, body: GuardBody<'_, Consent>) -> Value;
        fn try_submission_guard(id: &str, body: GuardBody<'_, bool>) -> Value;
        fn try_reserve_detailed(id: &str, now: f64, claim: &Claim) -> ClaimDecision;
        fn try_reserve_ledgered(id: &str, now: f64, claim: &Claim, ledger: &Guarded) -> ClaimDecision;
        fn try_reserve_record(row: RecordRef<'_>, now: f64, ledger: &Guarded, quiet: Option<f64>) -> ClaimDecision;
        fn try_record_guard(row: RecordRef<'_>, ledger: &Guarded, now: f64, body: GuardBody<'_, bool>) -> Value;
        fn try_errand_guard(held: &mut dyn FnMut() -> Result<bool, Fault>, body: GuardBody<'_, bool>) -> Value;
        fn try_refund_launch(before: RecordRef<'_>, submitted: &Value, target: &str, reason: &str, now: f64, next: f64) -> bool;
        fn try_release_claim(id: &str, target: &str, reason: &str, now: f64, next: Option<f64>) -> bool;
        fn try_session() -> SessionSettings;
        fn try_recent_claims(thread: &str, since: f64) -> Vec<Lax<Number>>;
        fn try_default_owner(row: RecordRef<'_>) -> Option<String>;
        fn try_claimed_on_thread(thread: &str) -> Vec<Record>;
        fn try_chain_parent(thread: &str, turn: &str, owner: Option<&str>) -> Option<Record>;
        fn try_register(detection: &Detection, now: f64, options: &Register) -> bool;
        fn try_usage_checks_asked(now: f64) -> UsageRequests;
        fn try_usage_answered(id: &str, asked: f64, now: f64, read: &str) -> Option<Record>;
    }

    fn try_record_facts(
        &self,
        id: &str,
        thread: &str,
    ) -> Option<Result<RecordFacts<Record>, Fault>> {
        catch(|| self.0.try_record_facts(id, thread))
            .unwrap_or_else(|_| Some(Err(Fault::from_class("Exception"))))
    }
    fn try_usage_snapshot(&self, now: f64) -> UsageRequests {
        catch(|| self.0.try_usage_snapshot(now)).unwrap_or_default()
    }
    fn try_usage_check_done(&self, id: &str, asked: f64, now: f64) -> bool {
        catch(|| self.0.try_usage_check_done(id, asked, now)).unwrap_or(false)
    }

    fn default_owner(&self, row: &Row) -> Py<Option<String>> {
        held(|| self.0.default_owner(row))
    }
    fn usage_snapshot(&self, now: f64) -> Row {
        catch(|| self.0.usage_snapshot(now)).unwrap_or_default()
    }
    fn usage_left(
        &self,
        key: &str,
        token: &Value,
        now: f64,
        why: Option<&str>,
    ) -> Result<(), Fault> {
        catch(|| self.0.usage_left(key, token, now, why))
            .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
    }

    fn bind_home(&self, home: &str, default: &str) -> Result<(), Fault> {
        catch(|| self.0.bind_home(home, default))
            .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
    }

    fn owns_record(&self, id: &str, folder: &str) -> Result<bool, Fault> {
        catch(|| self.0.owns_record(id, folder))
            .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
    }

    fn record_facts(&self, id: &str, thread: &str) -> Option<Py<RecordFacts>> {
        catch(|| self.0.record_facts(id, thread)).unwrap_or(Some(Err("Exception")))
    }

    held_each! {
        fn session() -> Session;
        fn errand_guard(check: &mut dyn FnMut() -> Py<bool>, body: &mut dyn FnMut(bool) -> Value) -> Value;
        fn submission_guard(interruption_id: &str, body: &mut dyn FnMut(bool) -> Value) -> Value;
        fn submission_consent(id: &str, body: &mut dyn FnMut(Option<bool>) -> Value) -> Value;
        fn recent_claims(thread_id: &str, since: f64) -> Vec<Value>;
        fn reserve_detailed(interruption_id: &str, now: f64, claim: &Claim) -> Claimed;
        fn refund_launch(before: &Row, submitted: &Value, target: &str, reason: &str, now: f64, next: f64) -> bool;
        fn reserve_ledgered(interruption_id: &str, now: f64, claim: &Claim, ledger: &Guarded) -> Claimed;
        fn reserve_record(record: &Map, now: f64, ledger: &Guarded, quiet_until: Option<f64>) -> Claimed;
        fn record_guard(
            record: &Map,
            ledger: &Guarded,
            now: f64,
            body: &mut dyn FnMut(bool) -> Value,
        ) -> Value;
        fn release_claim(
            interruption_id: &str,
            target: &str,
            reason: &str,
            now: f64,
            next_retry_at: Option<f64>,
        ) -> bool;
        fn claimed_on_thread(thread_id: &str) -> Vec<Row>;
        fn chain_parent(thread_id: &str, turn_id: &str, owner_id: Option<&str>) -> Option<Row>;
        fn register(detection: &Row, now: f64, options: &Register) -> bool;
        fn usage_checks_asked(now: f64) -> Row;
        fn usage_answered(interruption_id: &str, asked: f64, now: f64, read: &str) -> Option<Row>;
    }

    fn usage_check_done(&self, interruption_id: &str, asked: f64, now: f64) -> bool {
        held(|| Ok(self.0.usage_check_done(interruption_id, asked, now))).unwrap_or(false)
    }
    fn retried_at(&self, interruption_id: &str, at: f64) -> Result<bool, Fault> {
        catch(|| self.0.retried_at(interruption_id, at))
            .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
    }
}

// Both views take exactly the same arguments. Each calls its own provider once.
macro_rules! source_reads {
    ($(fn $old:ident, $typed:ident($($arg:ident: $ty:ty),*) -> $rows:ty, $answer:ty;)+) => {
        held_each! { $(fn $old($($arg: $ty),*) -> $rows;)+ }
        typed_each! { $(fn $typed($($arg: $ty),*) -> $answer;)+ }
    };
}

impl car_scheduler::Source for Caught<dyn Source> {
    fn recorded_turns(&self, rows: &mut dyn Iterator<Item = &Map>) {
        self.0.recorded_turns(rows);
    }

    fn queue_fingerprints(&self) -> bool {
        catch(|| self.0.queue_fingerprints()).unwrap_or(true)
    }
    source_reads! {
        fn marker_rows, try_marker_rows(thread: &str, marker: &str) -> Vec<Map>, Vec<MarkerRow>;
        fn queued_rows, try_queued_rows(thread: &str, marker: &str) -> Vec<Map>, Vec<QueueRow>;
        fn queue_row, try_queue_row(thread: &str, id: &str, marker: &str) -> Map, QueueRow;
        fn later_turns, try_later_turns(thread: &str, after: &Value, after_turn: Option<&str>, marker: &str) -> Vec<Map>, Vec<TurnRow>;
        fn foreign_queued, try_foreign_queued(thread: &str, marker: &str) -> i64, i64;
    }
}

/// Never rewind a partially consumed batch. A failed iterator leaves this
/// item and the rest to individual reads. An item error is itself a reading.
struct HeldProjections<'a> {
    source: &'a dyn Source,
    ids: &'a [String],
    at: usize,
    batch: Option<Projections<'a>>,
}

impl Iterator for HeldProjections<'_> {
    type Item = Py<Map>;

    fn next(&mut self) -> Option<Self::Item> {
        let id = self.ids.get(self.at)?;
        if self.at == 0 {
            self.batch = catch(|| self.source.projections(self.ids)).ok();
        }
        self.at += 1;
        if let Some(batch) = &mut self.batch {
            if let Ok(Some(reading)) = catch(|| batch.next()) {
                return Some(reading);
            }
            self.close();
        }
        Some(held(|| self.source.projection(id)))
    }
}

impl HeldProjections<'_> {
    fn close(&mut self) {
        let _ = catch(|| drop(self.batch.take()));
    }
}

impl Drop for HeldProjections<'_> {
    fn drop(&mut self) {
        self.close();
    }
}

impl Source for Caught<dyn Source> {
    fn launch_clear(
        &self,
        id: &str,
        proof: &str,
        marker: &str,
        valid: &mut dyn FnMut(&Map) -> bool,
        queued: &mut bool,
    ) -> bool {
        catch(|| self.0.launch_clear(id, proof, marker, valid, queued)).unwrap_or(false)
    }

    fn discard_snapshot(&self, thread: &str) {
        self.0.discard_snapshot(thread);
    }

    fn watch_rollout(&self, thread: &str) {
        self.0.watch_rollout(thread);
    }

    fn begin_last_look(&self) {
        self.0.begin_last_look();
    }

    fn begin_next_part(&self) {
        self.0.begin_next_part();
    }

    fn queue_read_only(&self) -> bool {
        catch(|| self.0.queue_read_only()).unwrap_or(true)
    }

    fn deferred_watch(&self) -> Option<bool> {
        catch(|| self.0.deferred_watch()).unwrap_or(Some(false))
    }

    fn documented_service(&self) -> (Option<String>, bool) {
        catch(|| self.0.documented_service()).unwrap_or((None, true))
    }
    fn page_limit(&self, thread: &str) -> Option<&'static str> {
        catch(|| self.0.page_limit(thread)).unwrap_or(None)
    }

    fn history_fallback(&self) -> bool {
        catch(|| self.0.history_fallback()).unwrap_or(false)
    }

    fn projections<'a>(&'a self, ids: &'a [String]) -> Projections<'a> {
        Box::new(HeldProjections {
            source: self.0.as_ref(),
            ids,
            at: 0,
            batch: None,
        })
    }

    held_each! {
        fn latest(thread_id: &str) -> Option<Map>;
        fn progress(thread_id: &str, after_ordinal: &Value, after_turn: Option<&str>) -> Map;
        fn latest_failures(since: f64, needs_you: &[&str], admissible: bool, shapes: bool) -> Vec<Map>;
        fn passed_over(since: f64, before: f64, known: &BTreeSet<String>) -> Map;
        fn passed_over_remembered(since: f64, before: f64, known: &BTreeSet<String>) -> Map;
        fn reset_hint(thread_id: &str, turn_id: &str) -> Map;
        fn failure_snapshot(thread_id: &str, turn_id: &str) -> Map;
        fn turn_markers(thread_id: &str, turn_id: &str, markers: &[String]) -> Vec<String>;
        fn turn_progress(thread_id: &str, turn_id: &str) -> Option<bool>;
        fn turn_observation(thread_id: &str, turn_id: &str, marker: &str) -> Map;
        fn marker_presence(thread_id: &str, marker: &str) -> Map;
        fn projection(thread_id: &str) -> Map;
        fn project_key(thread_id: &str) -> Option<String>;
        fn task_facts(thread_id: &str, fingerprint: bool, tokens: bool) -> Map;
        fn stalled_turns(since: f64, quiet_seconds: f64, now: f64) -> Vec<Map>;
        fn activity(threads: &[String], now: f64, booted: &Value) -> Map;
        fn newer_than_engine(thread_id: &str, kinds: &BTreeSet<String>, engine_version: &Value) -> bool;
        fn taken(thread_id: &str, kinds: &BTreeSet<String>, widened: &BTreeSet<String>) -> bool;
    }

    fn gone(&self, thread_id: &str) -> Option<bool> {
        catch(|| self.0.gone(thread_id)).ok().flatten()
    }
    fn corroborates(&self) -> bool {
        self.0.corroborates()
    }
    fn set_kinds(&mut self, kinds: &BTreeSet<String>, widened: &BTreeSet<String>) {
        let inner = &mut self.0;
        let _ = catch(|| inner.set_kinds(kinds, widened));
    }
    // The three pure readers of a row the engine holds: the reference calls `codex.payload`'s outside any `try`, as the
    // engine called car-codex's before seat a1b17 moved them behind the seam - asked straight through, not caught.
    fn detect(&self, row: &Value) -> Py<Option<Map>> {
        self.0.detect(row)
    }
    fn admissible(&self, row: &Value) -> Py<Option<Map>> {
        self.0.admissible(row)
    }
    fn needing(&self, row: &Value, kinds: &[&str]) -> Py<Option<Map>> {
        self.0.needing(row, kinds)
    }
}

impl Backend for Caught<dyn Backend> {
    held_each! {
        fn app_identity() -> Value;
        fn seek_writer(thread_id: &str) -> ();
        fn app_for_thread(thread_id: &str) -> Value;
        fn app_with_writer(thread_id: &str) -> (Value, bool);
        fn loaded(thread_id: &str, app_identity: &Value) -> Value;
        fn usage() -> Value;
        fn delete_queue(thread_id: &str, queue_id: &str) -> Value;
    }

    fn usage_image(&self) -> Option<crate::seam::UsageImage> {
        catch(|| self.0.usage_image()).ok().flatten()
    }
    fn queue_ready(&self) -> bool {
        catch(|| self.0.queue_ready()).unwrap_or(false)
    }
    fn worker_send(&self) -> Option<crate::seam::WorkerSend> {
        let send = self.0.worker_send()?;
        Some(std::sync::Arc::new(
            move |thread_id: &str, prompt: &Str, guard: &dyn LaunchGuard| {
                held(|| send(thread_id, prompt, guard))
            },
        ))
    }
    fn send(&self, thread_id: &str, prompt: &Str, launch_guard: &dyn LaunchGuard) -> Py<Value> {
        held(|| self.0.send(thread_id, prompt, launch_guard))
    }
    fn app_look(&self) -> Value {
        catch(|| self.0.app_look()).unwrap_or(Null)
    }
    fn app_unmatched_reason(&self) -> Value {
        catch(|| self.0.app_unmatched_reason()).unwrap_or(Null)
    }
    fn protocol_results(&self) -> Value {
        catch(|| self.0.protocol_results()).unwrap_or(Null)
    }
    fn session_holder(&self) -> Value {
        catch(|| self.0.session_holder()).unwrap_or(Null)
    }
    fn engine_version(&self) -> Value {
        catch(|| self.0.engine_version()).unwrap_or(Null)
    }
    fn holder(&self, _thread_id: &str) -> Option<Py<Value>> {
        catch(|| self.0.holder(_thread_id)).unwrap_or(Some(Err("Exception")))
    }
}

impl OnceWords for Caught<dyn OnceWords> {
    held_each! {
        fn words(interruption_id: &str) -> Value;
        fn preparing(key: &str, folder: &str, proven: &dyn Fn() -> Py<bool>) -> Option<Value>;
        fn unchanged(interruption_id: &str, seen: &Value) -> Value;
        fn ready(key: &str, spent: bool) -> bool;
        fn remove(interruption_id: &str, seen: &Value) -> Value;
        fn forget(interruption_id: &str) -> ();
        fn restore(interruption_id: &str, words: &Value) -> ();
        fn prune(keep: &mut dyn FnMut(&str) -> Py<bool>) -> ();
    }
}
