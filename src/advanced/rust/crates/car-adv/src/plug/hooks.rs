use super::*;
use car_policy::plug::{
    AdmissionDecision, ClaimDecision, ClaimQuestion, DeliveryDecision, DeliveryQuestion,
    FailureFacts, GateDecision, GateQuestion, KeptRecovery, Movement, NoticeFacts, OutcomeDecision,
    OutcomeQuestion, PartitionQuestion, PowerAnswer, PowerFacts, RecordCandidates, RecordQuery,
    ResidentQuestion, ScheduleDecision, ScheduleQuestion, SenderQuestion, SessionKind,
    StartRequest, SupervisionDecision, SupervisionFacts, SurfaceFacts, SurfaceFields, TextQuestion,
    TickQuestion, UnloadedQuestion, VerifyDecision, VerifyQuestion, Widening, WorkerCount,
};

impl Plug for AdvancedPlug {
    fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        failed(self.runtime().enter(|runtime| runtime.claim_question(q)))
    }

    fn record_candidates(&self, q: RecordQuery<'_>) -> Hook<RecordCandidates> {
        let found = failed(
            self.runtime()
                .enter(|runtime| runtime.record_candidates(q.view)),
        )?;
        Ok(if found.is_empty() {
            Answer::Defer
        } else {
            Answer::Is(found)
        })
    }

    fn partition_question(&self, q: PartitionQuestion<'_>) -> Hook<WorkerCount> {
        let answer = failed(
            self.runtime()
                .enter(|runtime| runtime.partition_question(q)),
        )?;
        Ok(answer.map_or(Answer::Defer, Answer::Is))
    }

    fn widenings(&self) -> Hook<Vec<Widening>> {
        let found = failed(self.runtime().enter(|runtime| runtime.widenings()))?;
        Ok(found.map_or(Answer::Defer, Answer::Is))
    }

    fn session_kinds(&self) -> Hook<Vec<SessionKind>> {
        let found = failed(self.runtime().enter(|runtime| runtime.session_kinds()))?;
        Ok(found.map_or(Answer::Defer, Answer::Is))
    }

    fn movement(&self, q: Movement<'_>) -> Hook<()> {
        failed(self.runtime().enter(|runtime| runtime.movement(q)))?;
        Ok(Answer::Defer)
    }

    fn resident_question(&self, q: ResidentQuestion<'_>) -> Hook<Box<dyn Errand>> {
        let errands = failed(self.runtime().enter(|runtime| runtime.resident(q.view)))?;
        Ok(match errands {
            Some(errands) => Answer::Is(Box::new(errands)),
            None => Answer::Defer,
        })
    }

    fn tick_question(&self, q: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        let errands = failed(self.runtime().enter(|runtime| runtime.tick(q.view)))?;
        Ok(match errands {
            Some(errands) => Answer::Is(Box::new(errands)),
            None => Answer::Defer,
        })
    }

    fn notice_question(&self, q: NoticeFacts<'_>) -> Hook<()> {
        failed(self.runtime().enter(|runtime| runtime.notice_question(q)))
    }

    fn surface_question(&self, q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
        let fields = self
            .runtime()
            .enter(|runtime| {
                // Shown as over, and over before the next choice of the person's: a state still busy is asked again.
                let _ = runtime.end_owed();
                crate::surfaces::answer(runtime, q.name, q.fields)
            })
            .map_err(|_| HookFailed)?;
        Ok(fields
            .as_ref()
            .and_then(SurfaceFields::checked)
            .map_or(Answer::Defer, Answer::Is))
    }
    fn power_question(&self, q: PowerFacts<'_>) -> Hook<PowerAnswer> {
        failed(self.runtime().enter(|runtime| runtime.power_answer(q)))
    }

    fn start_request(&self, q: StartRequest<'_>) -> Hook<Box<dyn StartRoute>> {
        failed(self.runtime().enter(|runtime| runtime.start_request(q)))
    }

    fn supervision_question(&self, q: SupervisionFacts<'_>) -> Hook<SupervisionDecision> {
        // Retired phases defer before opening the runtime or clearing any previous reason.
        if matches!(q.phase(), car_machine::domain::record::Field::Present(phase)
            if matches!(phase.as_str(), Some("runtime" | "runtime_failed")))
        {
            return Ok(Answer::Defer);
        }
        failed(
            self.runtime()
                .enter(|runtime| runtime.supervision_question(q)),
        )
    }

    fn read_supervise_held(&self) -> Result<Option<Str>, HookFailed> {
        Ok(self
            .runtime()
            .enter(|runtime| runtime.read_supervise_held()))
    }

    fn read_start_held(&self) -> Result<Option<Str>, HookFailed> {
        Ok(self.runtime().enter(|runtime| runtime.read_start_held()))
    }

    fn admission_question(&self, q: FailureFacts<'_>) -> Hook<AdmissionDecision> {
        failed(
            self.runtime()
                .enter(|runtime| runtime.admission_question(q)),
        )
    }

    fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> Hook<Unloaded> {
        failed(self.runtime().enter(|runtime| runtime.unloaded_question(q)))
    }

    // P23 (v0.6.27 beta): core asks it only while this plug wants it (goal_continuation on or watched). The window, the
    // goal's digest and the engine are the code's to judge.
    fn verify_question(&self, q: VerifyQuestion<'_>) -> Hook<VerifyDecision> {
        failed(self.runtime().enter(|runtime| runtime.verify_question(q)))
    }

    fn delivery_question(&self, q: DeliveryQuestion<'_>) -> Hook<DeliveryDecision> {
        failed(self.runtime().enter(|runtime| runtime.delivery_question(q)))
    }

    fn sender_question(&self, q: SenderQuestion<'_>) -> Hook<Box<dyn Channel>> {
        failed(self.runtime().enter(|runtime| runtime.sender_question(q)))
    }

    fn text_question(&self, q: TextQuestion<'_>) -> Hook<Str> {
        failed(self.runtime().enter(|runtime| runtime.text_question(q)))
    }

    fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Hook<ScheduleDecision> {
        failed(self.runtime().enter(|runtime| runtime.schedule_question(q)))
    }

    fn outcome_question(&self, q: OutcomeQuestion<'_>) -> Hook<OutcomeDecision> {
        failed(self.runtime().enter(|runtime| runtime.outcome_question(q)))
    }

    fn gate_question(&self, q: GateQuestion<'_>) -> Hook<GateDecision> {
        failed(self.runtime().enter(|runtime| runtime.gate_question(q)))
    }

    fn edition(&self) -> Edition {
        Edition::Advanced
    }

    fn badge(&self) -> &'static str {
        "Advanced"
    }

    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        self.runtime()
            .enter(|runtime| runtime.wants(point))
            .map_err(|_| HookFailed)
    }

    fn before_handover(&self) -> Result<(), HookFailed> {
        self.runtime()
            .enter(|runtime| runtime.state.recover_cloud(runtime.now() as i64))
            .map(|_| ())
            .map_err(|_| HookFailed)
    }

    fn recoveries(&self) -> Result<Vec<KeptRecovery>, HookFailed> {
        failed(self.runtime().enter(|runtime| runtime.recoveries()))
    }

    fn edition_changed(&self, _previous: Edition) -> Result<(), HookFailed> {
        // Entering from the standard edition turns every capability off; where no advanced state was ever written,
        // nothing can be on, and nothing is written now.
        self.runtime()
            .enter(|runtime| runtime.arming().edition_entered())
            .map(|_| ())
            .map_err(|_| HookFailed)
    }

    fn codex(&self, codex_exe: &str, codex_home: &str) -> Result<(), HookFailed> {
        // The Codex this installation's watcher drives, kept for the capabilities' own sessions (codex/inuse.py).
        let os = (self.os)();
        crate::codex::inuse::tell(&self.paths.home, codex_exe, codex_home, &os)
            .map_err(|_| HookFailed)
    }

    fn conversation_off(&self, thread_id: &str) -> Result<(), HookFailed> {
        failed(
            self.runtime()
                .enter(|runtime| runtime.conversation_off(&Value::Str(thread_id.into()))),
        )
    }

    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        // v0.6.26 final (S5): what a capability's own look last found the app main running instead (codex/inuse.py
        // `elsewhere`); nothing is opened or read here, and anything that goes wrong is the empty set.
        Ok(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::codex::inuse::elsewhere(Some(&self.paths.home))
        }))
        .map(|found| found.into_iter().collect())
        .unwrap_or_default())
    }
}
