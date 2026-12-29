//! Typed callers enter the same guards as existing callers. No provider retries.
use super::*;
use car_machine::lax::Fault;

impl Guarded {
    pub fn record_candidates(&self, q: RecordQuery<'_>) -> Result<Vec<PlugRecord>, Fault> {
        let (answer, _) = self.ask(|plug| plug.records(q.view), || NULL.records(q.view));
        match answer {
            Answer::Is(rows) => RecordCandidates::new(rows).finish(),
            Answer::Defer => Ok(Vec::new()),
        }
    }

    pub fn gate_question(&self, q: GateQuestion<'_>) -> Answer<GateDecision> {
        self.gate(q.name, q.record.as_value(), &q.gate_values())
            .decision()
    }
    pub fn outcome_question(&self, q: OutcomeQuestion<'_>) -> Answer<OutcomeDecision> {
        self.outcome(q.record.as_value(), q.outcome).decision()
    }
    pub fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Answer<ScheduleDecision> {
        self.schedule(q.record.as_value(), &q.due_value())
            .decision()
    }
    pub fn text_question(&self, q: TextQuestion<'_>) -> Answer<Str> {
        self.text(q.record.as_value(), q.text)
    }
    pub fn sender_question(&self, q: SenderQuestion<'_>) -> Sender {
        Self::sender(self, q.record.as_value())
    }
    pub fn delivery_question(&self, q: DeliveryQuestion<'_>) -> Answer<DeliveryDecision> {
        self.delivery(q.record.as_value()).decision()
    }
    pub fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> answers::UnloadedAnswer {
        self.unloaded(q.record.as_value()).into()
    }
    pub fn verify_question(&self, q: VerifyQuestion<'_>) -> Answer<VerifyDecision> {
        self.verify(&q.with_clock()).decision()
    }

    pub fn claim_question_checked(&self, q: ClaimQuestion<'_>) -> (Answer<ClaimDecision>, bool) {
        let (answer, broke) =
            self.claim_ledger_checked(q.connection, q.record.as_value(), q.now, q.carried);
        (answer.decision(), broke)
    }
    pub fn claim_question(&self, q: ClaimQuestion<'_>) -> Answer<ClaimDecision> {
        self.claim_question_checked(q).0
    }
    pub fn partition_question(&self, q: PartitionQuestion<'_>) -> i64 {
        self.partition(&q.into_values())
    }

    pub fn start_request(&self, q: StartRequest<'_>) -> Answer<Box<dyn StartRoute>> {
        self.start_route(q.fields)
    }
    pub fn supervision_question(&self, q: SupervisionFacts<'_>) -> Answer<SupervisionDecision> {
        self.supervise(q.fields).decision()
    }
    pub fn admission_question(&self, q: FailureFacts<'_>) -> Answer<AdmissionDecision> {
        self.admission(q.record.as_value()).decision()
    }
    pub fn surface_question(&self, q: SurfaceFacts<'_>) -> Answer<SurfaceFields> {
        self.surface(q.name, q.fields)
            .checked(SurfaceFields::from_checked)
    }
    /// P20: told only while the plug wants it; `facts` made only then. Its answer is not read.
    pub fn notice(&self, facts: &dyn Fn() -> Option<Value>) {
        if self.wants(Point::Notice)
            && let Ok(Some(made)) = catch_unwind(AssertUnwindSafe(facts))
        {
            let facts = NoticeFacts::from(&made);
            let _ = self.ask(
                |plug| plug.notice(facts.fields),
                || NULL.notice(facts.fields),
            );
        }
    }

    pub fn notice_question(&self, make: &dyn Fn() -> Option<Value>) {
        self.notice(make)
    }
    pub fn power_question(&self, q: PowerFacts<'_>) -> Option<PowerAnswer> {
        self.power(q.fields).and_then(PowerAnswer::from_checked)
    }

    pub fn movement(&self, q: Movement<'_>) {
        self.moved(q.record.as_value(), q.state.as_str())
    }
    pub fn tick_question(&self, q: TickQuestion<'_>) -> Answer<Box<dyn Errand>> {
        self.tick(q.view)
    }
    pub fn resident_question(&self, q: ResidentQuestion<'_>) -> Answer<Box<dyn Errand>> {
        self.resident(q.view)
    }
    pub fn session_kinds(&self) -> Vec<SessionKind> {
        self.sessions()
            .iter()
            .filter_map(|s| SessionKind::parse(s))
            .collect()
    }
    pub fn widenings(&self) -> Vec<Widening> {
        self.eligibility()
            .iter()
            .filter_map(|s| Widening::parse(s))
            .collect()
    }
    pub fn read_start_held(&self) -> Option<Str> {
        held_reason(self.start_held())
    }
    pub fn read_supervise_held(&self) -> Option<Str> {
        held_reason(self.supervise_held())
    }
}
