//! Every seam of the engine wrapped so that a panic inside it - the transport, car-codex,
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
    usage::{UsageReply, UsageRequests},
};
use car_machine::json::{
    Map, Str,
    Value::{self, Null},
};
use car_machine::lax::{Fault, Lax, Number};
use car_machine::pyval::Py;
use car_policy::classify::gates::Vector;
use car_policy::plug::Guarded;
use car_scheduler::{MarkerRow, QueueRow, RecordChanges, SessionSettings, Sweep, TurnRow};

use crate::Res;
use crate::lags::{
    Activity, FailureHistory, FailureSnapshot, MarkerPresence, PassedOver, Progress, Projection,
    Readings, ResetHint, TaskFacts, TurnObservation,
};
use crate::seam::{
    Backend, Claim, ClaimDecision, Claimed, Consent, Correlate, Detection, GuardBody, GuardReply,
    LaunchGuard, OnceWords, Projections, RecordFacts, Register, Row, Session, Source, Store,
    Withdrawn,
};
pub type WorkerSend<R = Py<Value>> =
    std::sync::Arc<dyn Fn(&str, &Str, &dyn LaunchGuard) -> R + Send + Sync>;
pub type TryWorkerSend = WorkerSend<GuardReply>;

/// A scripted file can return a non-text value. Keep it until the continuation
/// checks it. Absence and a declined preparation are separate outcomes.
pub type WordRead = Option<Lax<Str>>;
pub type Preparation = Option<WordRead>;

/// A seam whose panics are its exceptions.
pub struct Caught<T: ?Sized>(pub Box<T>);

fn held<T>(call: impl FnOnce() -> Py<T>) -> Py<T> {
    car_scheduler::caught(call)
}

/// A step of the engine's own whose failure costs that step alone: a panic inside is a fault like any other.
pub(crate) fn guarded<T>(step: impl FnOnce() -> Res<T>) -> Res<T> {
    catch(step).unwrap_or_else(|_| Err(Fault::from_class("Exception")))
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
            guarded(|| self.0.$name($($arg),*))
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
        fn swept_records(sweep: &mut Sweep<'_>) -> Vec<Record>;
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
        fn try_switch_cancel(found:RecordRef<'_>, home:&str, folder:&str) -> Option<i64>;
        fn try_resume_wait(detection:&Detection, now:f64, options:&Register, seen:i64, armed:f64) -> bool;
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
    batch: Option<Readings<'a>>,
}

impl Iterator for HeldProjections<'_> {
    type Item = Result<Projection, Fault>;

    fn next(&mut self) -> Option<Self::Item> {
        let id = self.ids.get(self.at)?;
        if self.at == 0 {
            self.batch = catch(|| self.source.try_projections(self.ids)).ok();
        }
        self.at += 1;
        if let Some(batch) = &mut self.batch {
            if let Ok(Some(reading)) = catch(|| batch.next()) {
                return Some(reading);
            }
            self.close();
        }
        Some(
            catch(|| self.source.try_projection(id))
                .unwrap_or_else(|_| Err(Fault::from_class("Exception"))),
        )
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

macro_rules! source_calls {
    ($($old:ident,$typed:ident($($arg:ident:$ty:ty),*) -> $out:ty = $convert:expr;)+) => {
        typed_each! { $(fn $typed($($arg:$ty),*) -> $out;)+ }
    };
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

    fn try_launch_clear(
        &self,
        id: &str,
        proof: &str,
        marker: &str,
        valid: &mut dyn FnMut(&Row) -> bool,
        queued: &mut bool,
    ) -> Result<bool, Fault> {
        catch(|| self.0.try_launch_clear(id, proof, marker, valid, queued))
            .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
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

    crate::lags::readings!(source_calls);
    typed_each! {
        fn try_latest_failures(since: f64, needs: &[&str], admissible: bool, shapes: bool) -> FailureHistory;
    }
    fn try_detect(&self, row: &TurnRow) -> Result<Option<Detection>, Fault> {
        self.0.try_detect(row)
    }
    fn try_admissible(&self, row: &TurnRow) -> Result<Option<Detection>, Fault> {
        self.0.try_admissible(row)
    }
    fn try_needing(&self, row: &TurnRow, kinds: &[&str]) -> Result<Option<Detection>, Fault> {
        self.0.try_needing(row, kinds)
    }
    fn projections<'a>(&'a self, ids: &'a [String]) -> Projections<'a> {
        Box::new(
            self.try_projections(ids)
                .map(|r| r.map(Projection::into_row).map_err(|e| e.class())),
        )
    }
    fn try_projections<'a>(&'a self, ids: &'a [String]) -> Readings<'a> {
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
    // engine called car-codex's before they moved behind the seam - asked straight through, not caught.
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

macro_rules! backend_methods {
    ($implement:ident) => {
        $implement! {
            app_identity, try_app_identity() -> Value;
            seek_writer, try_seek_writer(thread: &str) -> ();
            app_with_writer, try_app_with_writer(thread: &str) -> (Value, bool);
            app_for_thread, try_app_for_thread(thread: &str) -> Value;
            loaded, try_loaded(thread: &str, app: &Value) -> Value;
            delete_queue, try_delete_queue(thread: &str, queue: &str) -> Value;
        }
    };
}
pub(crate) use backend_methods;

macro_rules! delegate {
    ($(fn $name:ident($($arg:ident:$ty:ty),*) -> $out:ty;)+) => {$(
        fn $name(&self,$($arg:$ty),*) -> $out { (**self).$name($($arg),*) }
    )+};
}

macro_rules! shared_calls {
    ($($old:ident,$typed:ident($($arg:ident:$ty:ty),*) -> $out:ty;)+) => {
        delegate! { $(
            fn $old($($arg:$ty),*) -> Py<$out>;
            fn $typed($($arg:$ty),*) -> Result<$out, Fault>;
        )+ }
    };
}

macro_rules! attributes {
    ($apply:ident) => {
        $apply!(
            app_look,
            app_unmatched_reason,
            protocol_results,
            session_holder,
            engine_version
        );
    };
}
macro_rules! shared_attributes {
    ($($name:ident),+) => {delegate! {$(fn $name() -> Value;)+}};
}
macro_rules! held_attributes {
    ($($name:ident),+) => {$(
        fn $name(&self)->Value {catch(||self.0.$name()).unwrap_or(Null)}
    )+};
}

pub(crate) use {attributes, delegate, shared_attributes, shared_calls};

impl Backend for Caught<dyn Backend> {
    backend_methods!(scalar_calls);
    fn send(&self, thread: &str, prompt: &Str, guard: &dyn LaunchGuard) -> Py<Value> {
        held(|| self.0.send(thread, prompt, guard))
    }
    fn try_send(&self, thread: &str, prompt: &Str, guard: &dyn LaunchGuard) -> GuardReply {
        catch(|| self.0.try_send(thread, prompt, guard))
            .unwrap_or_else(|_| Err(Fault::from_class("Exception")))
    }
    typed_each! {fn try_usage()->UsageReply;}
    fn usage(&self) -> Py<Value> {
        self.try_usage()
            .map(|answer| answer.0)
            .map_err(|e| e.class())
    }
    fn try_holder(&self, thread: &str) -> Option<GuardReply> {
        catch(|| self.0.try_holder(thread))
            .unwrap_or_else(|_| Some(Err(Fault::from_class("Exception"))))
    }
    fn try_worker_send(&self) -> Option<TryWorkerSend> {
        let send = self.0.try_worker_send()?;
        Some(std::sync::Arc::new(move |id, words, guard| {
            catch(|| send(id, words, guard)).unwrap_or_else(|_| Err(Fault::from_class("Exception")))
        }))
    }
    fn usage_image(&self) -> Option<crate::seam::UsageImage> {
        catch(|| self.0.usage_image()).ok().flatten()
    }
    fn queue_ready(&self) -> bool {
        catch(|| self.0.queue_ready()).unwrap_or(false)
    }
    fn worker_send(&self) -> Option<WorkerSend> {
        let send = self.try_worker_send()?;
        Some(std::sync::Arc::new(move |id, text, guard| {
            send(id, text, guard).map_err(|e| e.class())
        }))
    }
    attributes!(held_attributes);
    fn holder(&self, _thread_id: &str) -> Option<Py<Value>> {
        catch(|| self.0.holder(_thread_id)).unwrap_or(Some(Err("Exception")))
    }
}

pub(crate) fn word_read(value: Value) -> WordRead {
    (value != Null).then(|| value.into_text().map_or_else(Lax::Odd, Lax::Typed))
}

fn original(read: WordRead) -> Value {
    match read {
        None => Null,
        Some(Lax::Typed(words)) => Value::Str(words),
        Some(Lax::Odd(other)) => other,
    }
}

// An older file provider passes only the class of a failed proof or keep
// callback. Preserve its diagnostic only if the call propagates that failure.
pub(crate) fn file_call<T>(
    call: impl FnOnce(&dyn Fn(Fault) -> &'static str) -> Py<T>,
) -> Result<T, Fault> {
    let failure = std::cell::Cell::new(None);
    call(&|fault| {
        let class = fault.class();
        failure.set(Some(fault));
        class
    })
    .map_err(|class| {
        failure
            .take()
            .filter(|f| f.class() == class)
            .unwrap_or_else(|| Fault::from_class(class))
    })
}

macro_rules! word_methods {
    () => {
        fn try_words(&self, id: &str) -> Result<WordRead, Fault> {
            self.words(id)
                .map(crate::caught::word_read)
                .map_err(Fault::from_class)
        }
        fn try_preparing(
            &self,
            id: &str,
            folder: &str,
            proven: &dyn Fn() -> Result<bool, Fault>,
        ) -> Result<Preparation, Fault> {
            crate::caught::file_call(|save| self.preparing(id, folder, &|| proven().map_err(save)))
                .map(|reply| reply.map(crate::caught::word_read))
        }
        fn try_unchanged(&self, id: &str, seen: Option<&Str>) -> Result<Option<Lax<bool>>, Fault> {
            self.unchanged(id, &seen.cloned().map_or(Null, Value::Str))
                .map(|v| (v != Null).then(|| Lax::decode(v)))
                .map_err(Fault::from_class)
        }
        fn try_remove(&self, id: &str, words: &Str) -> Result<Lax<bool>, Fault> {
            self.remove(id, &Value::Str(words.clone()))
                .map(Lax::decode)
                .map_err(Fault::from_class)
        }
        fn try_restore(&self, id: &str, words: &Str) -> Result<(), Fault> {
            self.restore(id, &Value::Str(words.clone()))
                .map_err(Fault::from_class)
        }
        fn try_ready(&self, id: &str, spent: bool) -> Result<bool, Fault> {
            self.ready(id, spent).map_err(Fault::from_class)
        }
        fn try_forget(&self, id: &str) -> Result<(), Fault> {
            self.forget(id).map_err(Fault::from_class)
        }
        fn try_prune(
            &self,
            keep: &mut dyn FnMut(&str) -> Result<bool, Fault>,
        ) -> Result<(), Fault> {
            crate::caught::file_call(|save| self.prune(&mut |id| keep(id).map_err(save)))
        }
    };
}
pub(crate) use word_methods;

impl OnceWords for Caught<dyn OnceWords> {
    typed_each! {
        fn try_words(id: &str)->WordRead;
        fn try_preparing(id: &str, folder: &str, proven: &dyn Fn()->Result<bool, Fault>)->Preparation;
        fn try_unchanged(id: &str, seen: Option<&Str>)->Option<Lax<bool>>;
        fn try_ready(id: &str, spent: bool)->bool;
        fn try_remove(id: &str, words: &Str)->Lax<bool>;
        fn try_forget(id: &str)->();
        fn try_restore(id: &str, words: &Str)->();
        fn try_prune(keep: &mut dyn FnMut(&str)->Result<bool, Fault>)->();
    }
    fn preparing(
        &self,
        id: &str,
        folder: &str,
        proven: &dyn Fn() -> Py<bool>,
    ) -> Py<Option<Value>> {
        self.try_preparing(id, folder, &|| proven().map_err(Fault::from_class))
            .map(|r| r.map(original))
            .map_err(|e| e.class())
    }

    held_each! {
        fn words(interruption_id: &str) -> Value;
        fn unchanged(interruption_id: &str, seen: &Value) -> Value;
        fn ready(key: &str, spent: bool) -> bool;
        fn remove(interruption_id: &str, seen: &Value) -> Value;
        fn forget(interruption_id: &str) -> ();
        fn restore(interruption_id: &str, words: &Value) -> ();
        fn prune(keep: &mut dyn FnMut(&str) -> Py<bool>) -> ();
    }
}
