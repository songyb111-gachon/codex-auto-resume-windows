//! What an edition's plug may answer: one method a point, in the point's own types, and the few that are no point.
use super::*;

/// Every hook core calls, each answering as core would with no plug at all.
///
/// [`NullPlug`] is this trait's defaults and nothing more. An edition's plug overrides only the hooks its
/// capabilities use. Each hook is given what core holds at its point, and NULL reads none of it.
pub trait Plug: Send + Sync {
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

    /// P2: records of the advanced store due now, and those in flight, each checked before core takes it.
    fn record_candidates(&self, _q: RecordQuery<'_>) -> Hook<RecordCandidates> {
        Ok(Answer::Defer)
    }

    /// Can P14 return this record to P2 automatically after a verified withdrawal for replacement?
    /// Stores which discard the submitted words must let Codex finish the queued item.
    fn resumes_after_pause(&self, _id: &str) -> Result<bool, HookFailed> {
        Ok(false)
    }

    /// P3: a gate's answer for one record, once core's own evaluation of that gate passed.
    fn gate_question(&self, _q: GateQuestion<'_>) -> Hook<GateDecision> {
        Ok(Answer::Defer)
    }

    /// P4: what the continuation says; `text` is core's own.
    fn text_question(&self, _q: TextQuestion<'_>) -> Hook<Str> {
        Ok(Answer::Defer)
    }

    /// P5: what the one send is handed to - core's own backend (DEFER) unless a channel says otherwise.
    fn sender_question(&self, _q: SenderQuestion<'_>) -> Hook<Box<dyn Channel>> {
        Ok(Answer::Defer)
    }

    /// P6: what follows a turn that has ended.
    fn outcome_question(&self, _q: OutcomeQuestion<'_>) -> Hook<OutcomeDecision> {
        Ok(Answer::Defer)
    }

    /// P7: when a record is looked at next.
    fn schedule_question(&self, _q: ScheduleQuestion<'_>) -> Hook<ScheduleDecision> {
        Ok(Answer::Defer)
    }

    /// P8: once a tick, after everything has been observed: an errand, or DEFER.
    fn tick_question(&self, _q: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Defer)
    }

    /// P9: how the watcher is started for Codex.
    fn start_request(&self, _q: StartRequest<'_>) -> Hook<Box<dyn StartRoute>> {
        Ok(Answer::Defer)
    }

    /// P10: what one surface shows beyond core's own fields.
    fn surface_question(&self, _q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
        Ok(Answer::Defer)
    }

    /// P11: what the one claim counts beside core's own rows, inside the claim's own transaction.
    fn claim_question(&self, _q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        Ok(Answer::Defer)
    }

    /// P12: how many sends may wait for their receipts at once.
    fn partition_question(&self, _q: PartitionQuestion<'_>) -> Hook<WorkerCount> {
        Ok(Answer::Defer)
    }

    /// P13: what the launcher does about the watcher.
    fn supervision_question(&self, _q: SupervisionFacts<'_>) -> Hook<SupervisionDecision> {
        Ok(Answer::Defer)
    }

    /// P14: a record core holds has just moved. Its answer is not read.
    fn movement(&self, _q: Movement<'_>) -> Hook<()> {
        Ok(Answer::Defer)
    }

    /// P15: how a continuation is carried and how its arrival is proven.
    fn delivery_question(&self, _q: DeliveryQuestion<'_>) -> Hook<DeliveryDecision> {
        Ok(Answer::Defer)
    }

    /// P16: what continues a record while the app does not hold its conversation.
    fn unloaded_question(&self, _q: UnloadedQuestion<'_>) -> Hook<Unloaded> {
        Ok(Answer::Defer)
    }

    /// P17: whether core takes up a failure it would not recover alone.
    fn admission_question(&self, _q: FailureFacts<'_>) -> Hook<AdmissionDecision> {
        Ok(Answer::Defer)
    }

    /// P18: which conversations besides the Codex app's core watches.
    fn session_kinds(&self) -> Hook<Vec<SessionKind>> {
        Ok(Answer::Defer)
    }

    /// P19: which conversations besides a person's own core takes up.
    fn widenings(&self) -> Hook<Vec<Widening>> {
        Ok(Answer::Defer)
    }

    /// P20: a notice core raised. Its answer is not read.
    fn notice_question(&self, _q: NoticeFacts<'_>) -> Hook<()> {
        Ok(Answer::Defer)
    }

    /// P21: how the tasks a person armed the power action for stand.
    fn power_question(&self, _q: PowerFacts<'_>) -> Hook<PowerAnswer> {
        Ok(Answer::Defer)
    }

    /// P22: while recovery is paused, an errand that keeps a resident running which sends nothing.
    fn resident_question(&self, _q: ResidentQuestion<'_>) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Defer)
    }

    /// P23 (v0.6.27 beta): a continuation this plug's channel queued is still in Codex's queue - asked with core's
    /// clock. NOT_CONFIRMED: Codex did not take it in time, so core takes it back
    /// (`channel_not_taken`, stored as `not_delivered_on_open`) and, once nothing ran, sends the ordinary continuation.
    /// Asked only while the plug wants P23, of a row neither for_open nor to_session, once a watch pass looks at it.
    fn verify_question(&self, _q: VerifyQuestion<'_>) -> Hook<VerifyDecision> {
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

    /// Not a point: the recoveries this plug keeps in a place of its own. Keeping this PC awake and the power action count them with core's. NULL keeps none.
    fn recoveries(&self) -> Result<Vec<KeptRecovery>, HookFailed> {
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
    fn read_start_held(&self) -> Result<Option<Str>, HookFailed> {
        Ok(None)
    }

    /// Not a point: why P13 named no supervisor, from a plug that says.
    fn read_supervise_held(&self) -> Result<Option<Str>, HookFailed> {
        Ok(None)
    }

    /// Not a point (v0.6.26 final, S5): the codex.exe paths the plug's own looks last found the app main running
    /// instead of the engine this process drives, which core reads where its own pairing found none. NULL none.
    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        Ok(Vec::new())
    }
}
