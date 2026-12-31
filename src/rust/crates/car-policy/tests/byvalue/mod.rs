//! A plug asked, and answering, with plain values (test seam): what a script writes, and what compares core with a
//! reference that has no types. [`Values`] is such a script's hooks, [`Loose`] makes a plug of it, and [`ByValue`] asks
//! any guarded plug. A value core has no question for is not put to the plug, and an answer outside its point is DEFER.
#![allow(dead_code)]

use car_machine::domain::record::RecordRef;
use car_machine::json::{Str, Value};
use car_policy::plug::*;

/// Every hook, over plain values.
pub trait Values: Send + Sync {
    fn edition(&self) -> Edition {
        Edition::Standard
    }
    fn badge(&self) -> &'static str {
        "Standard"
    }
    fn damaged(&self) -> Option<PlugFailure> {
        None
    }
    fn wants(&self, _point: Point) -> Result<bool, HookFailed> {
        Ok(false)
    }
    fn resumes_after_pause(&self, _id: &str) -> Result<bool, HookFailed> {
        Ok(false)
    }
    fn edition_changed(&self, _previous: Edition) -> Result<(), HookFailed> {
        Ok(())
    }
    fn codex(&self, _codex_exe: &str, _codex_home: &str) -> Result<(), HookFailed> {
        Ok(())
    }
    fn conversation_off(&self, _thread_id: &str) -> Result<(), HookFailed> {
        Ok(())
    }
    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        Ok(Vec::new())
    }
    fn start_held(&self) -> Result<Value, HookFailed> {
        Ok(Value::Null)
    }
    fn supervise_held(&self) -> Result<Value, HookFailed> {
        Ok(Value::Null)
    }
    fn records(&self, _view: &dyn View) -> Hook<Vec<Value>> {
        Ok(Answer::Defer)
    }
    fn gate(&self, _name: &str, _record: &Value, _gates: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn text(&self, _record: &Value, _text: &Str) -> Hook<Str> {
        Ok(Answer::Defer)
    }
    fn sender(&self, _record: &Value) -> Hook<Box<dyn Channel>> {
        Ok(Answer::Defer)
    }
    fn outcome(&self, _record: &Value, _outcome: &str) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn schedule(&self, _record: &Value, _due: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn tick(&self, _view: &dyn View) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Defer)
    }
    fn resident(&self, _view: &dyn View) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Defer)
    }
    fn start_route(&self, _request: &Value) -> Hook<Box<dyn StartRoute>> {
        Ok(Answer::Defer)
    }
    fn surface(&self, _name: Surface, _facts: &Value) -> Hook<Value> {
        Ok(Answer::Defer)
    }
    fn claim_ledger(
        &self,
        _connection: &mut dyn Ledger,
        _record: &Value,
        _now: f64,
        _carried: &[Point],
    ) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn partition(&self, _records: &[Value]) -> Hook<Value> {
        Ok(Answer::Defer)
    }
    fn supervise(&self, _facts: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn moved(&self, _record: &Value, _state: &str) -> Hook<()> {
        Ok(Answer::Defer)
    }
    fn delivery(&self, _record: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn unloaded(&self, _record: &Value) -> Hook<Unloaded> {
        Ok(Answer::Defer)
    }
    fn admission(&self, _failure: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
    fn sessions(&self) -> Hook<Vec<Value>> {
        Ok(Answer::Defer)
    }
    fn eligibility(&self) -> Hook<Vec<Value>> {
        Ok(Answer::Defer)
    }
    fn notice(&self, _facts: &Value) -> Hook<()> {
        Ok(Answer::Defer)
    }
    fn power(&self, _facts: &Value) -> Hook<Value> {
        Ok(Answer::Defer)
    }
    /// The record carries core's clock as `now`.
    fn verify(&self, _record: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }
}

/// P16's answer of a script that says a word.
pub fn queued(word: Alternative) -> Answer<Unloaded> {
    QueuedRoute::try_from(word).map_or(Answer::Defer, |word| Answer::Is(Unloaded::Queued(word)))
}

/// The plug a script is.
pub struct Loose<T>(pub T);

impl<T: Values> Plug for Loose<T> {
    fn edition(&self) -> Edition {
        self.0.edition()
    }
    fn badge(&self) -> &'static str {
        self.0.badge()
    }
    fn damaged(&self) -> Option<PlugFailure> {
        self.0.damaged()
    }
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        self.0.wants(point)
    }
    fn resumes_after_pause(&self, id: &str) -> Result<bool, HookFailed> {
        self.0.resumes_after_pause(id)
    }
    fn edition_changed(&self, previous: Edition) -> Result<(), HookFailed> {
        self.0.edition_changed(previous)
    }
    fn codex(&self, codex_exe: &str, codex_home: &str) -> Result<(), HookFailed> {
        self.0.codex(codex_exe, codex_home)
    }
    fn conversation_off(&self, thread_id: &str) -> Result<(), HookFailed> {
        self.0.conversation_off(thread_id)
    }
    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        self.0.served_elsewhere()
    }
    fn read_start_held(&self) -> Result<Option<Str>, HookFailed> {
        Ok(self.0.start_held()?.into_text().ok())
    }
    fn read_supervise_held(&self) -> Result<Option<Str>, HookFailed> {
        Ok(self.0.supervise_held()?.into_text().ok())
    }
    fn record_candidates(&self, q: RecordQuery<'_>) -> Hook<RecordCandidates> {
        Ok(self.0.records(q.view)?.map(RecordCandidates::new))
    }
    fn gate_question(&self, q: GateQuestion<'_>) -> Hook<GateDecision> {
        let gates = q.gate_values();
        Ok(self.0.gate(q.name, q.record.as_value(), &gates)?.decision())
    }
    fn text_question(&self, q: TextQuestion<'_>) -> Hook<Str> {
        self.0.text(q.record.as_value(), q.text)
    }
    fn sender_question(&self, q: SenderQuestion<'_>) -> Hook<Box<dyn Channel>> {
        self.0.sender(q.record.as_value())
    }
    fn outcome_question(&self, q: OutcomeQuestion<'_>) -> Hook<OutcomeDecision> {
        Ok(self.0.outcome(q.record.as_value(), q.outcome)?.decision())
    }
    fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Hook<ScheduleDecision> {
        let due = q.due_value();
        Ok(self.0.schedule(q.record.as_value(), &due)?.decision())
    }
    fn tick_question(&self, q: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        self.0.tick(q.view)
    }
    fn resident_question(&self, q: ResidentQuestion<'_>) -> Hook<Box<dyn Errand>> {
        self.0.resident(q.view)
    }
    fn start_request(&self, q: StartRequest<'_>) -> Hook<Box<dyn StartRoute>> {
        self.0.start_route(q.fields)
    }
    fn surface_question(&self, q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
        let said = self.0.surface(q.name, q.fields)?;
        Ok(said.checked(|said| SurfaceFields::checked(&said)))
    }
    fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        let record = q.record.as_value();
        let said = self
            .0
            .claim_ledger(q.connection, record, q.now, q.carried)?;
        Ok(said.decision())
    }
    fn partition_question(&self, q: PartitionQuestion<'_>) -> Hook<WorkerCount> {
        let rows: Vec<Value> = q.records.iter().map(|row| row.as_value().clone()).collect();
        let said = self.0.partition(&rows)?;
        Ok(said.checked(|said| WorkerCount::checked(&said)))
    }
    fn supervision_question(&self, q: SupervisionFacts<'_>) -> Hook<SupervisionDecision> {
        Ok(self.0.supervise(q.fields)?.decision())
    }
    fn movement(&self, q: Movement<'_>) -> Hook<()> {
        self.0.moved(q.record.as_value(), q.state.as_str())
    }
    fn delivery_question(&self, q: DeliveryQuestion<'_>) -> Hook<DeliveryDecision> {
        Ok(self.0.delivery(q.record.as_value())?.decision())
    }
    fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> Hook<Unloaded> {
        self.0.unloaded(q.record.as_value())
    }
    fn admission_question(&self, q: FailureFacts<'_>) -> Hook<AdmissionDecision> {
        Ok(self.0.admission(q.record.as_value())?.decision())
    }
    fn session_kinds(&self) -> Hook<Vec<SessionKind>> {
        Ok(self.0.sessions()?.map(|words| session_kinds(&words)))
    }
    fn widenings(&self) -> Hook<Vec<Widening>> {
        Ok(self.0.eligibility()?.map(|words| widenings(&words)))
    }
    fn notice_question(&self, q: NoticeFacts<'_>) -> Hook<()> {
        self.0.notice(q.fields)
    }
    fn power_question(&self, q: PowerFacts<'_>) -> Hook<PowerAnswer> {
        let said = self.0.power(q.fields)?;
        Ok(said.checked(|said| PowerAnswer::candidate(&said)))
    }
    fn verify_question(&self, q: VerifyQuestion<'_>) -> Hook<VerifyDecision> {
        Ok(self.0.verify(&q.with_clock())?.decision())
    }
}

/// A guarded plug asked with plain values.
pub trait ByValue {
    fn guarded(&self) -> &Guarded;

    /// The class of what a record that cannot be checked raises.
    fn records(&self, view: &dyn View) -> Result<Vec<Value>, &'static str> {
        self.guarded()
            .record_candidates(view.into())
            .map(|rows| rows.into_iter().map(Into::into).collect())
            .map_err(|fault| fault.class())
    }
    fn gate(&self, name: &str, record: &Value, gates: &Value) -> Answer<Alternative> {
        let (Some(record), Some(gates)) = (
            RecordRef::from_value(record),
            GateQuestion::read_gates(gates),
        ) else {
            return Answer::Defer;
        };
        let q = GateQuestion::new(name, record, &gates);
        self.guarded().gate_question(q).map(Into::into)
    }
    fn text(&self, record: &Value, text: &Str) -> Answer<Str> {
        RecordRef::from_value(record).map_or(Answer::Defer, |record| {
            self.guarded()
                .text_question(TextQuestion::new(record, text))
        })
    }
    fn sender(&self, record: &Value) -> Sender {
        RecordRef::from_value(record).map_or(Sender::Backend, |record| {
            self.guarded().sender_question(record.into())
        })
    }
    fn outcome(&self, record: &Value, outcome: &str) -> Answer<Alternative> {
        RecordRef::from_value(record).map_or(Answer::Defer, |record| {
            let q = OutcomeQuestion::new(record, outcome);
            self.guarded().outcome_question(q).map(Into::into)
        })
    }
    fn schedule(&self, record: &Value, due: &Value) -> Answer<Alternative> {
        RecordRef::from_value(record).map_or(Answer::Defer, |record| {
            let q = ScheduleQuestion::from_due(record, due);
            self.guarded().schedule_question(q).map(Into::into)
        })
    }
    fn tick(&self, view: &dyn View) -> Answer<Box<dyn Errand>> {
        self.guarded().tick_question(view.into())
    }
    fn resident(&self, view: &dyn View) -> Answer<Box<dyn Errand>> {
        self.guarded().resident_question(view.into())
    }
    fn start_route(&self, request: &Value) -> Answer<Box<dyn StartRoute>> {
        self.guarded().start_request(request.into())
    }
    fn surface(&self, name: Surface, facts: &Value) -> Answer<Value> {
        let q = SurfaceFacts::new(name, facts);
        self.guarded().surface_question(q).map(Into::into)
    }
    fn claim_ledger_checked(
        &self,
        connection: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> (Answer<Alternative>, bool) {
        let Some(record) = RecordRef::from_value(record) else {
            return (Answer::Defer, false);
        };
        let q = ClaimQuestion::new(connection, record, now, carried);
        let (answer, broke) = self.guarded().claim_question_checked(q);
        (answer.map(Into::into), broke)
    }
    fn claim_ledger(
        &self,
        connection: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> Answer<Alternative> {
        self.claim_ledger_checked(connection, record, now, carried)
            .0
    }
    fn partition(&self, records: &[Value]) -> i64 {
        let rows: Vec<_> = records.iter().filter_map(RecordRef::from_value).collect();
        self.guarded()
            .partition_question(PartitionQuestion::new(&rows))
    }
    fn supervise(&self, facts: &Value) -> Answer<Alternative> {
        self.guarded()
            .supervision_question(facts.into())
            .map(Into::into)
    }
    fn moved(&self, record: &Value, state: &str) {
        if let Some(record) = RecordRef::from_value(record) {
            self.guarded().movement(Movement::new(record, state));
        }
    }
    fn delivery(&self, record: &Value) -> Answer<Alternative> {
        RecordRef::from_value(record).map_or(Answer::Defer, |record| {
            self.guarded()
                .delivery_question(record.into())
                .map(Into::into)
        })
    }
    fn unloaded(&self, record: &Value) -> UnloadedAnswer {
        RecordRef::from_value(record).map_or(UnloadedAnswer::Defer, |record| {
            self.guarded().unloaded_question(record.into())
        })
    }
    fn admission(&self, failure: &Value) -> Answer<Alternative> {
        RecordRef::from_value(failure).map_or(Answer::Defer, |failure| {
            self.guarded()
                .admission_question(failure.into())
                .map(Into::into)
        })
    }
    fn sessions(&self) -> Vec<String> {
        let words = self.guarded().session_kinds();
        words.iter().map(|word| word.as_str().to_owned()).collect()
    }
    fn eligibility(&self) -> Vec<String> {
        let words = self.guarded().widenings();
        words.iter().map(|word| word.as_str().to_owned()).collect()
    }
    fn power(&self, facts: &Value) -> Option<Value> {
        self.guarded()
            .power_question(facts.into())
            .map(PowerAnswer::into_value)
    }
    /// The record carries core's clock as `now`.
    fn verify(&self, told: &Value) -> Answer<Alternative> {
        VerifyQuestion::from_told(told).map_or(Answer::Defer, |q| {
            self.guarded().verify_question(q).map(Into::into)
        })
    }
    fn start_held(&self) -> Value {
        self.guarded()
            .read_start_held()
            .map_or(Value::Null, Value::Str)
    }
    fn supervise_held(&self) -> Value {
        self.guarded()
            .read_supervise_held()
            .map_or(Value::Null, Value::Str)
    }
}

impl ByValue for Guarded {
    fn guarded(&self) -> &Guarded {
        self
    }
}
