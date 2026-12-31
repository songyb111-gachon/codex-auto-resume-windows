//! Typed callers enter the same guards as existing callers. No provider retries.
use super::*;
use car_machine::lax::Fault;

impl Guarded {
    pub fn record_candidates(&self, q: RecordQuery<'_>) -> Result<Vec<PlugRecord>, Fault> {
        let (answer, _) = self.ask(|plug| plug.record_candidates(q), || Ok(Answer::Defer));
        match answer {
            Answer::Is(rows) => rows.finish(),
            Answer::Defer => Ok(Vec::new()),
        }
    }

    pub fn gate_question(&self, q: GateQuestion<'_>) -> Answer<GateDecision> {
        self.ask(|plug| plug.gate_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn outcome_question(&self, q: OutcomeQuestion<'_>) -> Answer<OutcomeDecision> {
        self.ask(|plug| plug.outcome_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Answer<ScheduleDecision> {
        self.ask(|plug| plug.schedule_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn text_question(&self, q: TextQuestion<'_>) -> Answer<Str> {
        self.ask(|plug| plug.text_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn sender_question(&self, q: SenderQuestion<'_>) -> Sender {
        Self::sender(self, q.record.as_value())
    }
    pub fn delivery_question(&self, q: DeliveryQuestion<'_>) -> Answer<DeliveryDecision> {
        self.ask(|plug| plug.delivery_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> answers::UnloadedAnswer {
        let answer = self
            .ask(|plug| plug.unloaded_question(q), || Ok(Answer::Defer))
            .0;
        Self::route_answer(answer)
    }

    pub(super) fn route_answer(answer: Answer<answers::Unloaded>) -> answers::UnloadedAnswer {
        use answers::{Unloaded, UnloadedAnswer};
        match answer {
            Answer::Defer => UnloadedAnswer::Defer,
            Answer::Is(Unloaded::Queued(word)) => UnloadedAnswer::Queued(word),
            Answer::Is(Unloaded::Route(route)) => {
                match catch_unwind(AssertUnwindSafe(|| route.takes_words())) {
                    Ok(Ok(words)) => UnloadedAnswer::Route { route, words },
                    _ => UnloadedAnswer::Defer,
                }
            }
        }
    }
    pub fn verify_question(&self, q: VerifyQuestion<'_>) -> Answer<VerifyDecision> {
        if self.wants(Point::Verify) {
            self.verify_wanted(q)
        } else {
            Answer::Defer
        }
    }
    pub(super) fn verify_wanted(&self, q: VerifyQuestion<'_>) -> Answer<VerifyDecision> {
        self.ask(|plug| plug.verify_question(q), || Ok(Answer::Defer))
            .0
    }

    pub fn claim_question_checked(&self, q: ClaimQuestion<'_>) -> (Answer<ClaimDecision>, bool) {
        self.ask(|plug| plug.claim_question(q), || Ok(Answer::Defer))
    }
    pub fn claim_question(&self, q: ClaimQuestion<'_>) -> Answer<ClaimDecision> {
        self.claim_question_checked(q).0
    }
    pub fn partition_question(&self, q: PartitionQuestion<'_>) -> i64 {
        match self
            .ask(|plug| plug.partition_question(q), || Ok(Answer::Defer))
            .0
        {
            Answer::Is(workers) => workers.into(),
            Answer::Defer => 1,
        }
    }

    pub fn start_request(&self, q: StartRequest<'_>) -> Answer<Box<dyn StartRoute>> {
        self.ask(|plug| plug.start_request(q), || Ok(Answer::Defer))
            .0
    }
    pub fn supervision_question(&self, q: SupervisionFacts<'_>) -> Answer<SupervisionDecision> {
        self.ask(|plug| plug.supervision_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn admission_question(&self, q: FailureFacts<'_>) -> Answer<AdmissionDecision> {
        self.ask(|plug| plug.admission_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn surface_question(&self, q: SurfaceFacts<'_>) -> Answer<SurfaceFields> {
        self.ask(|plug| plug.surface_question(q), || Ok(Answer::Defer))
            .0
    }
    /// P20: told only while the plug wants it; `facts` made only then. Its answer is not read.
    pub fn notice(&self, facts: &dyn Fn() -> Option<Value>) {
        if self.wants(Point::Notice)
            && let Ok(Some(made)) = catch_unwind(AssertUnwindSafe(facts))
        {
            let facts = NoticeFacts::from(&made);
            let _ = self.ask(|plug| plug.notice_question(facts), || Ok(Answer::Defer));
        }
    }

    pub fn notice_question(&self, make: &dyn Fn() -> Option<Value>) {
        self.notice(make)
    }
    pub fn power_question(&self, q: PowerFacts<'_>) -> Option<PowerAnswer> {
        if !self.wants(Point::Power) {
            return None;
        }
        match self
            .ask(|plug| plug.power_question(q), || Ok(Answer::Defer))
            .0
        {
            Answer::Is(value) => value.finish(),
            Answer::Defer => None,
        }
    }

    pub fn movement(&self, q: Movement<'_>) {
        let _ = self.ask(|plug| plug.movement(q), || Ok(Answer::Defer));
    }
    pub fn tick_question(&self, q: TickQuestion<'_>) -> Answer<Box<dyn Errand>> {
        self.ask(|plug| plug.tick_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn resident_question(&self, q: ResidentQuestion<'_>) -> Answer<Box<dyn Errand>> {
        self.ask(|plug| plug.resident_question(q), || Ok(Answer::Defer))
            .0
    }
    pub fn session_kinds(&self) -> Vec<SessionKind> {
        let Answer::Is(mut words) = self
            .ask(|plug| plug.session_kinds(), || Ok(Answer::Defer))
            .0
        else {
            return Vec::new();
        };
        words.sort_unstable_by_key(|word| word.as_str());
        words.dedup();
        words
    }
    pub fn widenings(&self) -> Vec<Widening> {
        let Answer::Is(mut words) = self.ask(|plug| plug.widenings(), || Ok(Answer::Defer)).0
        else {
            return Vec::new();
        };
        words.sort_unstable_by_key(|word| word.as_str());
        words.dedup();
        words
    }
    pub fn read_start_held(&self) -> Option<Str> {
        self.quietly(|plug| plug.read_start_held(), None)
    }
    pub fn read_supervise_held(&self) -> Option<Str> {
        self.quietly(|plug| plug.read_supervise_held(), None)
    }
}
