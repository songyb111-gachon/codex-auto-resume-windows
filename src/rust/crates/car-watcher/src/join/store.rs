//! car-store's `Store` as car-engine and car-scheduler hold it (moved here from car-harness: the product's
//! engine is built over it now, and the harness re-exports it).

use std::rc::Rc;

use car_engine::seam::{
    ClaimDecision, Claimed, Consent, Correlate, GuardBody, GuardReply, Withdrawn,
};
use car_engine::{Claim, Detection, RecordFacts, Register, Session};
use car_machine::domain::usage::UsageRequests;
use car_machine::domain::{
    ids,
    newtypes::{HomeKey, InterruptionId, ThreadId},
    record::{Record, RecordRef},
    states::RecordState,
};
use car_machine::json::{
    Map,
    Value::{self, Float, Null},
};
use car_machine::lax::{Fault, Lax, Number};
use car_machine::pyval::Py;
use car_policy::classify::gates::Vector;
use car_policy::plug::Guarded;
use car_scheduler::{RecordChanges, Row, SessionSettings, Sweep};
use car_store::Store;
use car_store::records::Update;

fn py<T>(found: car_store::Result<T>) -> Py<T> {
    found.map_err(|error| error.class())
}

/// car-store's `Store` as the engine holds it, shared with the loop (the reference hands the engine the loop's own
/// `Store`). The second field is a test's hook: every claim told to it first (the harness's scripted plug says what
/// it was told of the plug's answers, `note.claim`, which nothing else of a trace shows); the product passes None.
pub struct EngineStore(pub Rc<Store>, pub Option<fn(&Claim)>);

// Plain scalar reads differ only in the store method and its successful answer.
macro_rules! reads {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $out:ty;)+) => {
        $(fn $name(&self, $($arg: $ty),*) -> Py<$out> {
            py(self.0.$name($($arg),*))
        })+
    };
}

fn engine_update(at: Option<f64>, event: Option<&str>, flags: i64) -> Update {
    Update {
        at,
        actor: "engine".into(),
        event: event.map(str::to_owned),
        flags,
    }
}

impl car_scheduler::Store for EngineStore {
    fn record(&self, id: &InterruptionId) -> Result<Option<Record>, Fault> {
        self.0.record(id).map_err(car_store::Error::into_fault)
    }

    fn records_with(
        &self,
        states: &[RecordState],
        home: Option<&HomeKey>,
    ) -> Result<Vec<Record>, Fault> {
        self.0
            .records_with(states, home)
            .map_err(car_store::Error::into_fault)
    }

    fn followed_records(
        &self,
        states: &[RecordState],
        home: Option<&HomeKey>,
        time: &dyn Fn() -> (f64, f64),
    ) -> Result<Vec<Record>, Fault> {
        self.0
            .records_at(states, home, Some(time()))
            .map_err(car_store::Error::into_fault)
    }

    fn swept_records(&self, sweep: &mut Sweep<'_>) -> Result<Vec<Record>, Fault> {
        let follow = sweep.time.map(|time| time());
        let found = self
            .0
            .swept(sweep.states, sweep.home, follow, sweep.wanted)
            .map_err(car_store::Error::into_fault)?;
        for lost in &found.left_out {
            (sweep.left_out)(&lost.id, &lost.thread);
        }
        Ok(found.records)
    }

    fn select_records(
        &self,
        states: &[RecordState],
        home: Option<&HomeKey>,
        wanted: &mut dyn FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Vec<Record>, Fault> {
        self.0
            .select_records(states, home, wanted)
            .map_err(car_store::Error::into_fault)
    }

    fn session_settings(&self) -> Result<SessionSettings, Fault> {
        self.0
            .settings()
            .map(SessionSettings::from_row)
            .map_err(car_store::Error::into_fault)
    }

    fn try_thread_enabled(&self, thread: &str) -> Result<bool, Fault> {
        self.0
            .thread_enabled(thread)
            .map_err(car_store::Error::into_fault)
    }

    fn update_record(
        &self,
        id: &InterruptionId,
        changes: &RecordChanges,
        at: Option<f64>,
        event: Option<&str>,
        flags: i64,
    ) -> Result<(), Fault> {
        let id = id
            .as_text()
            .as_str()
            .ok_or_else(|| Fault::new(car_machine::lax::FaultKind::Encoding, ""))?;
        self.0
            .update(id, changes.as_columns(), &engine_update(at, event, flags))
            .map_err(car_store::Error::into_fault)
    }

    reads! {
        fn get(interruption_id: &str) -> Option<Map>;
        fn thread_enabled(thread_id: &str) -> bool;
        fn settings() -> Map;
    }

    fn update(
        &self,
        interruption_id: &str,
        changes: &Map,
        at: Option<f64>,
        event: Option<&str>,
        flags: i64,
    ) -> Py<()> {
        py(self
            .0
            .update(interruption_id, changes, &engine_update(at, event, flags)))
    }
    fn correlate(
        &self,
        interruption_id: &str,
        recovery_turn_id: &str,
        now: f64,
        options: &Correlate,
    ) -> Py<bool> {
        self.try_correlate(interruption_id, recovery_turn_id, now, options)
            .map_err(|fault| fault.class())
    }

    fn try_correlate(
        &self,
        interruption_id: &str,
        recovery_turn_id: &str,
        now: f64,
        options: &Correlate,
    ) -> Result<bool, Fault> {
        let options = car_store::claims::Correlate {
            client_id: options.client_id.clone(),
            status: options.status.clone(),
            state: options.state.clone(),
            reason: options.reason.clone(),
            after_user_work: options.after_user_work,
            user_joined: options.user_joined,
            extra_event: options.extra_event.clone(),
        };
        self.0
            .correlate(interruption_id, recovery_turn_id, now, &options)
            .map_err(car_store::Error::into_fault)
    }
    fn release_withdrawn(&self, interruption_id: &str, now: f64, proofs: &Withdrawn) -> Py<bool> {
        self.try_release_withdrawn(interruption_id, now, proofs)
            .map_err(|fault| fault.class())
    }

    fn try_release_withdrawn(
        &self,
        interruption_id: &str,
        now: f64,
        proofs: &Withdrawn,
    ) -> Result<bool, Fault> {
        let proofs = car_store::claims::Withdrawn {
            window: proofs.window,
            later_turn: proofs.later_turn,
            marker_rows: proofs.marker_rows,
            row_present: proofs.row_present,
            fresh: proofs.fresh,
            target: proofs.target.clone(),
            next_retry_at: proofs.next_retry_at,
        };
        self.0
            .release_withdrawn(interruption_id, now, &proofs)
            .map_err(car_store::Error::into_fault)
    }
    fn records_where(
        &self,
        states: &[&str],
        home_key: Option<&str>,
        wanted: &mut dyn FnMut(&Map) -> bool,
    ) -> Py<Vec<Map>> {
        py(self.0.records_where(states, home_key, wanted))
    }
}

impl EngineStore {
    fn record_decision(
        &self,
        row: &Map,
        now: f64,
        ledger: &Guarded,
        quiet: Option<f64>,
    ) -> Result<ClaimDecision, Fault> {
        self.0
            .reserve_record(row, now, ledger, quiet)
            .map(Into::into)
            .map_err(car_store::Error::into_fault)
    }

    /// `reserve_detailed(...)`, told to the test's hook first, with the plug's ledger where the engine hands it.
    fn claim_with(
        &self,
        interruption_id: &str,
        now: f64,
        claim: &Claim,
        ledger: Option<&Guarded>,
    ) -> car_store::Result<Claimed> {
        if let Some(note) = self.1 {
            note(claim);
        }
        let options = car_store::claims::Claim {
            plugged: claim.plugged,
            carried: claim.carried.clone(),
            limits: Some(claim.limits.clone()),
            gates: Some(claim.gates.clone()),
            quiet_until: claim.quiet_until,
            relaxed: claim.relaxed.clone(),
            resend: claim.resend,
            forced: claim.forced,
            caps: Some(claim.caps),
        };
        self.0
            .reserve_ledgered(interruption_id, now, &options, ledger)
    }
}

fn registration(options: &Register) -> car_store::records::Register {
    car_store::records::Register {
        state: options.state.as_str().into(),
        next_retry_at: Some(options.next_retry_at),
        owner_id: options.owner_id.clone(),
        failed_turn_progress: options.failed_turn_progress.clone(),
        legacy_carry: options.legacy_carry.clone(),
        limits: Some(options.limits.clone()),
        hold: options.hold.clone(),
        task_print: options.task_print.clone(),
        context_tokens: options.context_tokens.clone(),
        home_key: Value::from(options.home_key.as_str()),
        folder: options.folder.clone(),
    }
}

// Scalar calls have a single store operation. Only the old surface discards its diagnostic.
macro_rules! store_calls {
    ($(fn $old:ident, $typed:ident($($arg:ident: $ty:ty),*) -> $out:ty = |$db:ident| $call:expr;)+) => {$(
        fn $old(&self, $($arg:$ty),*) -> Py<$out> {
            self.$typed($($arg),*).map_err(|fault| fault.class())
        }
        fn $typed(&self, $($arg:$ty),*) -> Result<$out, Fault> {
            let $db = self.0.as_ref();
            $call.map_err(car_store::Error::into_fault)
        }
    )+};
}

impl car_engine::Store for EngineStore {
    fn bind_home(&self, home: &str, default: &str) -> Result<(), Fault> {
        self.0
            .bind_home(home, default)
            .map_err(car_store::Error::into_fault)
    }

    fn owns_record(&self, id: &str, folder: &str) -> Result<bool, Fault> {
        self.0
            .owns_record(id, folder)
            .map_err(car_store::Error::into_fault)
    }

    fn record_facts(&self, id: &str, thread: &str) -> Option<Py<RecordFacts>> {
        self.try_record_facts(id, thread).map(|answer| {
            answer
                .map(|facts| facts.map(Record::into_row))
                .map_err(|fault| fault.class())
        })
    }

    fn try_record_facts(
        &self,
        id: &str,
        thread: &str,
    ) -> Option<Result<RecordFacts<Record>, Fault>> {
        let key = InterruptionId::new(id.into());
        let conversation = ThreadId::new(thread.into());
        if !ids::is_digest(&key.to_value()) || !ids::is_uuid(&conversation.to_value()) {
            return None;
        }
        match self.0.read_facts(&[key], &[conversation]) {
            Ok(mut facts) => Some(Ok(RecordFacts {
                record: facts.records.pop()?,
                thread_enabled: facts.thread_enabled.pop()?,
            })),
            Err(error) => Some(Err(error.into_fault())),
        }
    }

    fn try_session(&self) -> Result<SessionSettings, Fault> {
        self.0
            .settings_facts()
            .map(|facts| SessionSettings::from_row(facts.into_row()))
            .map_err(car_store::Error::into_fault)
    }

    fn session(&self) -> Py<Session> {
        let facts = py(self.0.settings_facts())?;
        Ok(Session {
            enabled: facts.enabled,
            observe_only: facts.observe_only,
            armed_at: facts.armed_at,
            poll_seconds: Value::from(facts.poll_seconds),
        })
    }

    fn usage_check_asked(&self, id: &str, now: f64) -> Py<Value> {
        self.try_get_usage_request(id, now)
            .map_err(|fault| fault.class())
    }

    fn try_get_usage_request(&self, id: &str, _now: f64) -> Result<Value, Fault> {
        Ok(self.0.usage_check_asked(id).map_or(Null, Float))
    }

    fn default_owner(&self, row: &Map) -> Py<Option<String>> {
        py(self.0.checked_owner(row))
    }

    fn try_default_owner(&self, row: RecordRef<'_>) -> Result<Option<String>, Fault> {
        self.0
            .checked_owner(row.to_row())
            .map_err(car_store::Error::into_fault)
    }

    reads! {
        fn claimed_on_thread(thread_id: &str) -> Vec<Map>;
        fn usage_checks_asked(now: f64) -> Map;
        fn recent_claims(thread: &str, since: f64) -> Vec<Value>;
        fn chain_parent(thread: &str, turn: &str, owner: Option<&str>) -> Option<Row>;
        fn usage_answered(id: &str, asked: f64, now: f64, read: &str) -> Option<Row>;
    }

    fn try_claimed_on_thread(&self, thread: &str) -> Result<Vec<Record>, Fault> {
        self.0
            .claimed_on_thread(thread)
            .map(|rows| rows.into_iter().map(Record::from_row).collect())
            .map_err(car_store::Error::into_fault)
    }
    fn try_chain_parent(
        &self,
        thread: &str,
        turn: &str,
        owner: Option<&str>,
    ) -> Result<Option<Record>, Fault> {
        self.0
            .chain_parent(thread, turn, owner)
            .map(|row| row.map(Record::from_row))
            .map_err(car_store::Error::into_fault)
    }
    fn try_usage_answered(
        &self,
        id: &str,
        asked: f64,
        now: f64,
        read: &str,
    ) -> Result<Option<Record>, Fault> {
        self.0
            .usage_answered(id, asked, now, read)
            .map(|row| row.map(Record::from_row))
            .map_err(car_store::Error::into_fault)
    }
    fn try_usage_checks_asked(&self, now: f64) -> Result<UsageRequests, Fault> {
        self.0
            .usage_checks_asked(now)
            .map(UsageRequests)
            .map_err(car_store::Error::into_fault)
    }
    fn try_recent_claims(&self, thread: &str, since: f64) -> Result<Vec<Lax<Number>>, Fault> {
        self.0
            .recent_claims(thread, since)
            .map(|claims| claims.into_iter().map(Lax::decode).collect())
            .map_err(car_store::Error::into_fault)
    }

    store_calls! {
        fn queue_digest, try_queue_digest(id: &str, save: Option<&str>) -> Option<String> = |db| db.queue_digest(id, save);
        fn entered_before, try_entered_before(id: &str, state: &str) -> bool = |db| db.entered_before(id, state);
        fn thread_tier, try_thread_tier(thread: &str) -> Value = |db| db.thread_tier(thread);
        fn watcher_status, try_watcher_status() -> Option<Row> = |db| db.watcher_status();
        fn record_gates, try_record_gates(id: &str, gates: &Vector, now: f64) -> () = |db| db.record_gates(id, gates, now);
        fn record_would_send, try_record_would_send(id: &str, gates: &Vector, now: f64, next: f64) -> bool =
            |db| db.record_would_send(id, gates, now, next);
        fn recent_claim_count, try_recent_claim_count(thread: &str, since: f64) -> i64 = |db| db.recent_claim_count(thread, since);
        fn others_in_flight, try_others_in_flight(thread: &str, exclude: &str) -> i64 = |db| db.others_in_flight(thread, exclude);
        fn enrol_conversation, try_enrol_conversation(thread: &str, tier: &str, now: f64) -> bool =
            |db| db.enrol_conversation(thread, &tier.into(), now);
        fn hold_changed, try_hold_changed(id: &str, print: &Value, now: f64) -> bool =
            |db| db.hold_changed(id, print, now, "engine");
        fn hold_waiting, try_hold_waiting(ids: &[String], hold: &str, now: f64) -> i64 =
            |db| db.hold_waiting(ids, hold, now, "engine");
        fn cancel_waiting, try_cancel_waiting(ids: &[String], now: f64, reason: &str) -> Vec<Value> = |db| {
            let keys: Vec<_> = ids.iter().map(|id| id.as_str().into()).collect();
            db.cancel_waiting(&keys, now, reason)
        };
        fn open_objection_window, try_open_objection_window(id: &str, until: f64, now: f64) -> bool =
            |db| db.open_objection_window(id, until, now);
        fn raise_notice, try_post_notice(key: &str, thread: &str, kind: &str, now: f64) -> bool =
            |db| db.raise_notice(key, thread, kind, now);
        fn release_claim, try_release_claim(id: &str, target: &str, reason: &str, now: f64, next: Option<f64>) -> bool =
            |db| db.release_claim(id, target, reason, now, next, "engine");
        fn usage_not_checked, try_usage_not_checked(id: &str, now: f64, why: &str) -> () =
            |db| db.usage_not_checked(id, now, why);
    }

    fn submission_guard(
        &self,
        interruption_id: &str,
        body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        self.try_submission_guard(interruption_id, body)
            .map_err(|fault| fault.class())
    }
    fn submission_consent(
        &self,
        id: &str,
        body: &mut dyn FnMut(Option<bool>) -> Value,
    ) -> Py<Value> {
        py(self.0.submission_consent(id, body))
    }
    fn errand_guard(
        &self,
        held: &mut dyn FnMut() -> Py<bool>,
        body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        py(self.0.errand_guard(Some(held), body))
    }
    fn reserve_detailed(&self, interruption_id: &str, now: f64, claim: &Claim) -> Py<Claimed> {
        self.try_reserve_detailed(interruption_id, now, claim)
            .map(Into::into)
            .map_err(|fault| fault.class())
    }
    fn reserve_ledgered(
        &self,
        interruption_id: &str,
        now: f64,
        claim: &Claim,
        ledger: &Guarded,
    ) -> Py<Claimed> {
        self.try_reserve_ledgered(interruption_id, now, claim, ledger)
            .map(Into::into)
            .map_err(|fault| fault.class())
    }
    fn reserve_record(
        &self,
        record: &Map,
        now: f64,
        ledger: &Guarded,
        quiet_until: Option<f64>,
    ) -> Py<Claimed> {
        self.record_decision(record, now, ledger, quiet_until)
            .map(Into::into)
            .map_err(|fault| fault.class())
    }
    fn record_guard(
        &self,
        record: &Map,
        ledger: &Guarded,
        now: f64,
        body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        py(self.0.record_guard(record, ledger, now, body))
    }
    fn refund_launch(
        &self,
        before: &Map,
        submitted: &Value,
        target: &str,
        reason: &str,
        now: f64,
        next: f64,
    ) -> Py<bool> {
        py(self
            .0
            .refund_launch(before, submitted, target, reason, now, next))
    }
    fn try_submission_consent(&self, id: &str, body: GuardBody<'_, Consent>) -> GuardReply {
        self.0
            .submission_consent(id, |permission| body(permission.into()))
            .map_err(car_store::Error::into_fault)
    }
    fn try_errand_guard(
        &self,
        held: &mut dyn FnMut() -> Result<bool, Fault>,
        body: GuardBody<'_, bool>,
    ) -> GuardReply {
        car_engine::caught::with_check(held, |check| {
            self.0
                .errand_guard(Some(check), body)
                .map_err(car_store::Error::into_fault)
        })
    }
    fn try_reserve_detailed(
        &self,
        id: &str,
        now: f64,
        claim: &Claim,
    ) -> Result<ClaimDecision, Fault> {
        self.claim_with(id, now, claim, None)
            .map(Into::into)
            .map_err(car_store::Error::into_fault)
    }
    fn try_reserve_ledgered(
        &self,
        id: &str,
        now: f64,
        claim: &Claim,
        ledger: &Guarded,
    ) -> Result<ClaimDecision, Fault> {
        self.claim_with(id, now, claim, Some(ledger))
            .map(Into::into)
            .map_err(car_store::Error::into_fault)
    }
    fn try_reserve_record(
        &self,
        row: RecordRef<'_>,
        now: f64,
        ledger: &Guarded,
        quiet: Option<f64>,
    ) -> Result<ClaimDecision, Fault> {
        self.record_decision(row.to_row(), now, ledger, quiet)
    }
    fn try_record_guard(
        &self,
        row: RecordRef<'_>,
        ledger: &Guarded,
        now: f64,
        body: GuardBody<'_, bool>,
    ) -> GuardReply {
        self.0
            .record_guard(row.to_row(), ledger, now, body)
            .map_err(car_store::Error::into_fault)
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
        self.0
            .refund_launch(before.to_row(), submitted, target, reason, now, next)
            .map_err(car_store::Error::into_fault)
    }
    fn register(&self, detection: &Map, now: f64, options: &Register) -> Py<bool> {
        py(self.0.register(detection, now, &registration(options)))
    }
    fn try_switch_cancel(
        &self,
        found: RecordRef<'_>,
        home: &str,
        folder: &str,
    ) -> Result<Option<i64>, Fault> {
        self.0
            .switch_cancel(found.to_row(), home, folder)
            .map_err(car_store::Error::into_fault)
    }
    fn try_resume_wait(
        &self,
        detection: &Detection,
        now: f64,
        options: &Register,
        seen: i64,
        armed: f64,
    ) -> Result<bool, Fault> {
        self.0
            .resume_wait(
                detection.as_ref().to_row(),
                now,
                &registration(options),
                seen,
                armed,
            )
            .map_err(car_store::Error::into_fault)
    }
    fn try_register(
        &self,
        detection: &Detection,
        now: f64,
        options: &Register,
    ) -> Result<bool, Fault> {
        self.0
            .register(detection.as_ref().to_row(), now, &registration(options))
            .map_err(car_store::Error::into_fault)
    }
    fn usage_snapshot(&self, _: f64) -> Map {
        self.0.usage_snapshot().unwrap_or_default()
    }
    fn usage_left(
        &self,
        key: &str,
        token: &Value,
        now: f64,
        why: Option<&str>,
    ) -> Result<(), Fault> {
        self.0
            .usage_left(key, token, now, why)
            .map_err(car_store::Error::into_fault)
    }
    fn usage_check_taken(&self, interruption_id: &str) -> Py<Value> {
        Ok(self
            .0
            .usage_check_taken(interruption_id)
            .map_or(Null, |source| source.as_str().into()))
    }
    fn usage_check_done(&self, interruption_id: &str, asked: f64, now: f64) -> bool {
        self.0
            .usage_check_done(interruption_id, asked, now)
            .unwrap_or(false)
    }
    fn retried_at(&self, interruption_id: &str, at: f64) -> Result<bool, Fault> {
        self.0
            .retried_at(interruption_id, at)
            .map_err(car_store::Error::into_fault)
    }
    fn early_check_asked(&self, now: f64) -> Py<bool> {
        Ok(self.0.early_check_asked(now))
    }
    fn early_check_taken(&self) -> Py<()> {
        self.0.early_check_taken();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
