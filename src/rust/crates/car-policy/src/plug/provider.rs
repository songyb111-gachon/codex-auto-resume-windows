//! The typed defaults call older providers once during the transition.
//! Each provider can override a question without replacing unrelated hooks.
use super::*;

/// Every hook core calls, each answering as core would with no plug at all.
///
/// [`NullPlug`] is this trait's defaults and nothing more. An edition's plug overrides only the hooks its
/// capabilities use. Each hook is given what core holds at its point, and NULL reads none of it.
pub trait Plug: Send + Sync {
    fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        Ok(self
            .claim_ledger(q.connection, q.record.as_value(), q.now, q.carried)?
            .decision())
    }

    fn record_candidates(&self, q: RecordQuery<'_>) -> Hook<RecordCandidates> {
        Ok(self.records(q.view)?.map(RecordCandidates::new))
    }
    fn partition_question(&self, q: PartitionQuestion<'_>) -> Hook<WorkerCount> {
        Ok(self
            .partition(&q.into_values())?
            .checked(|n| WorkerCount::checked(&n)))
    }

    fn widenings(&self) -> Hook<Vec<Widening>> {
        Ok(self.eligibility()?.map(|words| answers::widenings(&words)))
    }

    fn session_kinds(&self) -> Hook<Vec<SessionKind>> {
        Ok(self.sessions()?.map(|words| answers::session_kinds(&words)))
    }

    fn movement(&self, q: Movement<'_>) -> Hook<()> {
        self.moved(q.record.as_value(), q.state.as_str())
    }

    fn resident_question(&self, q: ResidentQuestion<'_>) -> Hook<Box<dyn Errand>> {
        self.resident(q.view)
    }

    fn tick_question(&self, q: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        self.tick(q.view)
    }

    fn notice_question(&self, q: NoticeFacts<'_>) -> Hook<()> {
        self.notice(q.fields)
    }

    fn surface_question(&self, q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
        Ok(self
            .surface(q.name, q.fields)?
            .checked(|value| SurfaceFields::checked(&value)))
    }
    fn power_question(&self, q: PowerFacts<'_>) -> Hook<PowerAnswer> {
        Ok(self
            .power(q.fields)?
            .checked(|value| PowerAnswer::candidate(&value)))
    }

    fn start_request(&self, q: StartRequest<'_>) -> Hook<Box<dyn StartRoute>> {
        self.start_route(q.fields)
    }
    fn supervision_question(&self, q: SupervisionFacts<'_>) -> Hook<SupervisionDecision> {
        Ok(self.supervise(q.fields)?.decision())
    }
    fn read_start_held(&self) -> Result<Option<Str>, HookFailed> {
        self.start_held().map(held_reason)
    }
    fn read_supervise_held(&self) -> Result<Option<Str>, HookFailed> {
        self.supervise_held().map(held_reason)
    }

    fn admission_question(&self, q: FailureFacts<'_>) -> Hook<AdmissionDecision> {
        Ok(self.admission(q.record.as_value())?.decision())
    }

    fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> Hook<answers::Unloaded> {
        Ok(self
            .unloaded(q.record.as_value())?
            .checked(|answer| answer.try_into().ok()))
    }

    fn verify_question(&self, q: VerifyQuestion<'_>) -> Hook<VerifyDecision> {
        Ok(self.verify(&q.with_clock())?.decision())
    }

    fn delivery_question(&self, q: DeliveryQuestion<'_>) -> Hook<DeliveryDecision> {
        Ok(self.delivery(q.record.as_value())?.decision())
    }

    fn sender_question(&self, q: SenderQuestion<'_>) -> Hook<Box<dyn Channel>> {
        Self::sender(self, q.record.as_value())
    }

    fn text_question(&self, q: TextQuestion<'_>) -> Hook<Str> {
        self.text(q.record.as_value(), q.text)
    }

    fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Hook<ScheduleDecision> {
        Ok(self
            .schedule(q.record.as_value(), &q.due_value())?
            .decision())
    }

    fn outcome_question(&self, q: OutcomeQuestion<'_>) -> Hook<OutcomeDecision> {
        Ok(self.outcome(q.record.as_value(), q.outcome)?.decision())
    }

    fn gate_question(&self, q: GateQuestion<'_>) -> Hook<GateDecision> {
        Ok(self
            .gate(q.name, q.record.as_value(), &q.gate_values())?
            .decision())
    }

    fn edition(&self) -> Edition {
        Edition::Standard
    }

    fn badge(&self) -> &'static str {
        "Standard"
    }

    /// Why an advanced installation's plug could not be made, for a [`DamagedPlug`] alone.
    fn damaged(&self) -> Option<PlugFailure> {
        None
    }

    /// P2: records of the advanced store due now, and those in flight (`hands::records_of` holds them).
    fn records(&self, _view: &dyn View) -> Hook<Vec<Value>> {
        Ok(Answer::Defer)
    }

    /// Can P14 return this record to P2 automatically after a verified withdrawal for replacement?
    /// Stores which discard the submitted words must let Codex finish the queued item.
    fn resumes_after_pause(&self, _id: &str) -> Result<bool, HookFailed> {
        Ok(false)
    }

    /// P3: a gate's answer for one record, once core's own evaluation of that gate passed.
    fn gate(&self, _name: &str, _record: &Value, _facts: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P4: what the continuation says; `text` is core's own.
    fn text(&self, _record: &Value, _text: &Str) -> Hook<Str> {
        Ok(Answer::Defer)
    }

    /// P5: what the one send is handed to - core's own backend (DEFER) unless a channel says otherwise.
    fn sender(&self, _record: &Value) -> Hook<Box<dyn Channel>> {
        Ok(Answer::Defer)
    }

    /// P6: what follows a turn that has ended.
    fn outcome(&self, _record: &Value, _outcome: &str) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P7: when a record is looked at next.
    fn schedule(&self, _record: &Value, _due: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P8: once a tick, after everything has been observed: an errand, or DEFER.
    fn tick(&self, _view: &dyn View) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Defer)
    }

    /// P9: how the watcher is started for Codex.
    fn start_route(&self, _request: &Value) -> Hook<Box<dyn StartRoute>> {
        Ok(Answer::Defer)
    }

    /// P10: what one surface shows beyond core's own fields (`hands::fields` holds them).
    fn surface(&self, _name: Surface, _facts: &Value) -> Hook<Value> {
        Ok(Answer::Defer)
    }

    /// P11: what the one claim counts beside core's own rows, inside the claim's own transaction.
    fn claim_ledger(
        &self,
        _connection: &mut dyn Ledger,
        _record: &Value,
        _now: f64,
        _carried: &[Point],
    ) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P12: how many sends may wait for their receipts at once (`hands::workers`).
    fn partition(&self, _records: &[Value]) -> Hook<Value> {
        Ok(Answer::Defer)
    }

    /// P13: what the launcher does about the watcher.
    fn supervise(&self, _facts: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P14: a record core holds has just moved to `state`. Its answer is not read.
    fn moved(&self, _record: &Value, _state: &str) -> Hook<()> {
        Ok(Answer::Defer)
    }

    /// P15: how a continuation is carried and how its arrival is proven.
    fn delivery(&self, _record: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P16: what continues a record while the app does not hold its conversation.
    fn unloaded(&self, _record: &Value) -> Hook<Unloaded> {
        Ok(Answer::Defer)
    }

    /// P17: whether core takes up a failure it would not recover alone.
    fn admission(&self, _failure: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// P18: which conversations besides the Codex app's core watches - a set of SessionKind words.
    fn sessions(&self) -> Hook<Vec<Value>> {
        Ok(Answer::Defer)
    }

    /// P19: which conversations besides a person's own core takes up - a set of Widening words.
    fn eligibility(&self) -> Hook<Vec<Value>> {
        Ok(Answer::Defer)
    }

    /// P20: a notice core raised. Its answer is not read.
    fn notice(&self, _facts: &Value) -> Hook<()> {
        Ok(Answer::Defer)
    }

    /// P21: how the tasks a person armed the power action for stand.
    fn power(&self, _facts: &Value) -> Hook<Value> {
        Ok(Answer::Defer)
    }

    /// P22: while recovery is paused, an errand that keeps a resident running which sends nothing.
    fn resident(&self, _view: &dyn View) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Defer)
    }

    /// P23 (v0.6.27 beta): a continuation this plug's channel queued is still in Codex's queue - `record` is core's row,
    /// `now` added on core's clock. NOT_CONFIRMED: Codex did not take it in time, so core takes it back
    /// (`channel_not_taken`, stored as `not_delivered_on_open`) and, once nothing ran, sends the ordinary continuation.
    /// Asked only while the plug wants P23, of a row neither for_open nor to_session, once a watch pass looks at it.
    fn verify(&self, _record: &Value) -> Hook<Alternative> {
        Ok(Answer::Defer)
    }

    /// Not a point: whether a capability may answer at `point` now. NULL wants nothing.
    fn wants(&self, _point: Point) -> Result<bool, HookFailed> {
        Ok(false)
    }

    /// Under the watcher mutex, settle interrupted reservations: at every start before the first look, and before handover.
    fn before_handover(&self) -> Result<(), HookFailed> {
        Ok(())
    }

    /// Not a point: the recoveries this plug keeps in a place of its own, each as a row of core's as far as the power
    /// settings read one. Keeping this PC awake and the power action count them with core's. NULL keeps none.
    fn recoveries(&self) -> Result<Vec<Value>, HookFailed> {
        Ok(Vec::new())
    }

    /// Not a point: the installer has just replaced an installation of edition `previous` with this one.
    fn edition_changed(&self, _previous: Edition) -> Result<(), HookFailed> {
        Ok(())
    }

    /// Not a point: the Codex this process drives. Its answer is not read.
    fn codex(&self, _codex_exe: &str, _codex_home: &str) -> Result<(), HookFailed> {
        Ok(())
    }

    /// Not a point: a person has just switched a conversation off.
    fn conversation_off(&self, _thread_id: &str) -> Result<(), HookFailed> {
        Ok(())
    }

    /// Not a point: why P9 just named no route, from a plug that says.
    fn start_held(&self) -> Result<Value, HookFailed> {
        Ok(Value::Null)
    }

    /// Not a point: why P13 named no supervisor, from a plug that says.
    fn supervise_held(&self) -> Result<Value, HookFailed> {
        Ok(Value::Null)
    }

    /// Not a point (v0.6.26 final, S5): the codex.exe paths the plug's own looks last found the app main running
    /// instead of the engine this process drives, which core reads where its own pairing found none. NULL none.
    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        Ok(Vec::new())
    }
}
