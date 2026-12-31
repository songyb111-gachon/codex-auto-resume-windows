use super::*;
use car_machine::domain::record::RecordRef;
use car_policy::plug::{
    AdmissionDecision, ClaimDecision, ClaimQuestion, DeliveryDecision, DeliveryQuestion,
    FailureFacts, GateDecision, GateQuestion, Movement, NoticeFacts, OutcomeDecision,
    OutcomeQuestion, PartitionQuestion, PowerAnswer, PowerFacts, RecordCandidates, RecordQuery,
    ResidentQuestion, ScheduleDecision, ScheduleQuestion, SenderQuestion, SessionKind,
    StartRequest, SupervisionDecision, SupervisionFacts, SurfaceFacts, SurfaceFields, TextQuestion,
    TickQuestion, UnloadedQuestion, VerifyDecision, VerifyQuestion, Widening, WorkerCount, answers,
    held_value, session_values, widening_values,
};

impl Plug for AdvancedPlug {
    fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        failed(self.runtime().enter(|runtime| runtime.claim_question(q)))
    }

    fn record_candidates(&self, q: RecordQuery<'_>) -> Hook<RecordCandidates> {
        let found = failed(self.runtime().enter(|runtime| runtime.record_candidates(q)))?;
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
        let errands = failed(self.runtime().enter(|runtime| runtime.resident_question(q)))?;
        Ok(match errands {
            Some(errands) => Answer::Is(Box::new(errands)),
            None => Answer::Defer,
        })
    }

    fn tick_question(&self, q: TickQuestion<'_>) -> Hook<Box<dyn Errand>> {
        let errands = failed(self.runtime().enter(|runtime| runtime.tick_question(q)))?;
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

    fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> Hook<answers::Unloaded> {
        failed(self.runtime().enter(|runtime| runtime.unloaded_question(q)))
    }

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

    fn records(&self, view: &dyn View) -> Hook<Vec<Value>> {
        Ok(self
            .record_candidates(view.into())?
            .map(RecordCandidates::into_values))
    }

    fn gate(&self, name: &str, record: &Value, facts: &Value) -> Hook<Alternative> {
        let (Some(row), Some(gates)) = (
            RecordRef::from_value(record),
            GateQuestion::read_gates(facts),
        ) else {
            return Ok(Answer::Defer);
        };
        let q = GateQuestion::new(name, row, &gates);
        Ok(self.gate_question(q)?.map(Into::into))
    }

    fn text(&self, record: &Value, text: &Str) -> Hook<Str> {
        match RecordRef::from_value(record) {
            Some(row) => self.text_question(TextQuestion::new(row, text)),
            None => Ok(Answer::Defer),
        }
    }

    fn sender(&self, record: &Value) -> Hook<Box<dyn Channel>> {
        match RecordRef::from_value(record) {
            Some(row) => self.sender_question(row.into()),
            None => Ok(Answer::Defer),
        }
    }

    fn outcome(&self, record: &Value, outcome: &str) -> Hook<Alternative> {
        let Some(row) = RecordRef::from_value(record) else {
            return Ok(Answer::Defer);
        };
        let q = OutcomeQuestion::new(row, outcome);
        Ok(self.outcome_question(q)?.map(Into::into))
    }

    fn schedule(&self, record: &Value, due: &Value) -> Hook<Alternative> {
        let Some(row) = RecordRef::from_value(record) else {
            return Ok(Answer::Defer);
        };
        let q = ScheduleQuestion::from_due(row, due);
        Ok(self.schedule_question(q)?.map(Into::into))
    }

    fn tick(&self, view: &dyn View) -> Hook<Box<dyn Errand>> {
        self.tick_question(view.into())
    }

    fn resident(&self, view: &dyn View) -> Hook<Box<dyn Errand>> {
        self.resident_question(view.into())
    }

    fn start_route(&self, request: &Value) -> Hook<Box<dyn StartRoute>> {
        self.start_request(request.into())
    }

    fn surface(&self, name: Surface, facts: &Value) -> Hook<Value> {
        // `surfaces.answer(self.runtime, name, facts)` (seat S7.3a); what it lets out is a hook that raised.
        match self.runtime().enter(|runtime| {
            // Shown as over, and over before the next choice of the person's: a state still busy is asked again.
            let _ = runtime.end_owed();
            crate::surfaces::answer(runtime, name, facts)
        }) {
            Ok(Some(found)) => Ok(Answer::Is(found)),
            Ok(None) => Ok(Answer::Defer),
            Err(_) => Err(HookFailed),
        }
    }

    fn claim_ledger(
        &self,
        connection: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> Hook<Alternative> {
        let answer = failed(
            self.runtime()
                .enter(|runtime| runtime.claim(connection, record, now, carried)),
        )?;
        Ok(answer.map_or(Answer::Defer, Answer::Is))
    }

    fn partition(&self, records: &[Value]) -> Hook<Value> {
        let records: Vec<RecordRef<'_>> =
            records.iter().filter_map(RecordRef::from_value).collect();
        Ok(self
            .partition_question(PartitionQuestion::new(&records))?
            .map(Into::into))
    }

    fn supervise(&self, facts: &Value) -> Hook<Alternative> {
        Ok(self.supervision_question(facts.into())?.map(Into::into))
    }

    fn moved(&self, record: &Value, state: &str) -> Hook<()> {
        failed(self.runtime().enter(|runtime| runtime.moved(record, state)))?;
        Ok(Answer::Defer)
    }

    fn delivery(&self, record: &Value) -> Hook<Alternative> {
        match RecordRef::from_value(record) {
            Some(row) => Ok(self.delivery_question(row.into())?.map(Into::into)),
            None => Ok(Answer::Defer),
        }
    }

    fn unloaded(&self, record: &Value) -> Hook<Unloaded> {
        match RecordRef::from_value(record) {
            Some(row) => Ok(self.unloaded_question(row.into())?.map(Into::into)),
            None => Ok(Answer::Defer),
        }
    }

    fn admission(&self, failure: &Value) -> Hook<Alternative> {
        match RecordRef::from_value(failure) {
            Some(facts) => Ok(self.admission_question(facts.into())?.map(Into::into)),
            None => Ok(Answer::Defer),
        }
    }

    fn sessions(&self) -> Hook<Vec<Value>> {
        Ok(self.session_kinds()?.map(|words| session_values(&words)))
    }

    fn eligibility(&self) -> Hook<Vec<Value>> {
        Ok(self.widenings()?.map(|words| widening_values(&words)))
    }

    fn notice(&self, facts: &Value) -> Hook<()> {
        self.notice_question(facts.into())
    }

    fn power(&self, facts: &Value) -> Hook<Value> {
        Ok(self
            .power_question(facts.into())?
            .map(PowerAnswer::into_value))
    }

    fn verify(&self, record: &Value) -> Hook<Alternative> {
        // P23 (v0.6.27 beta, seat GF2): core asks it only while this plug wants it (goal_continuation on or watched).
        // The record carries core's clock as `now`; the window, the goal's digest and the engine are the code's to judge.
        match VerifyQuestion::from_told(record) {
            Some(q) => Ok(self.verify_question(q)?.map(Into::into)),
            None => Ok(Answer::Defer),
        }
    }

    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        Ok(self.runtime().enter(|runtime| runtime.wants(point)))
    }

    fn before_handover(&self) -> Result<(), HookFailed> {
        self.runtime()
            .enter(|runtime| runtime.state.recover_cloud(runtime.now() as i64))
            .map(|_| ())
            .map_err(|_| HookFailed)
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

    fn start_held(&self) -> Result<Value, HookFailed> {
        self.read_start_held().map(held_value)
    }

    fn supervise_held(&self) -> Result<Value, HookFailed> {
        self.read_supervise_held().map(held_value)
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
