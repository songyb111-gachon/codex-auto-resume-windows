//! Every question put to the plug, once, inside the guard: what it answers is checked here before core takes it.
use super::*;
use car_machine::lax::Fault;

impl Guarded {
    pub fn record_candidates(&self, q: RecordQuery<'_>) -> Result<Vec<PlugRecord>, Fault> {
        let (answer, _) = self.ask(|plug| plug.record_candidates(q));
        match answer {
            Answer::Is(rows) => rows.finish(),
            Answer::Defer => Ok(Vec::new()),
        }
    }

    pub fn gate_question(&self, q: GateQuestion<'_>) -> Answer<GateDecision> {
        self.ask(|plug| plug.gate_question(q)).0
    }
    pub fn outcome_question(&self, q: OutcomeQuestion<'_>) -> Answer<OutcomeDecision> {
        self.ask(|plug| plug.outcome_question(q)).0
    }
    pub fn schedule_question(&self, q: ScheduleQuestion<'_>) -> Answer<ScheduleDecision> {
        self.ask(|plug| plug.schedule_question(q)).0
    }
    pub fn text_question(&self, q: TextQuestion<'_>) -> Answer<Str> {
        self.ask(|plug| plug.text_question(q)).0
    }
    /// P5: core's backend, or the channel the plug named.
    pub fn sender_question(&self, q: SenderQuestion<'_>) -> Sender {
        match self.ask(|plug| plug.sender_question(q)).0 {
            Answer::Defer => Sender::Backend,
            Answer::Is(channel) => {
                let concurrent = catch_unwind(AssertUnwindSafe(|| channel.pools()))
                    .is_ok_and(|pools| pools == Ok(true));
                Sender::Channel {
                    channel,
                    concurrent,
                }
            }
        }
    }
    pub fn delivery_question(&self, q: DeliveryQuestion<'_>) -> Answer<DeliveryDecision> {
        self.ask(|plug| plug.delivery_question(q)).0
    }
    /// P16: the route the plug names, a queued answer, or DEFER (core's own wait).
    pub fn unloaded_question(&self, q: UnloadedQuestion<'_>) -> UnloadedAnswer {
        match self.ask(|plug| plug.unloaded_question(q)).0 {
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
    /// P23 (v0.6.27 beta): asked only while the plug wants it, so NULL is never asked and answers DEFER.
    pub fn verify_question(&self, q: VerifyQuestion<'_>) -> Answer<VerifyDecision> {
        if !self.wants(Point::Verify) {
            return Answer::Defer;
        }
        self.ask(|plug| plug.verify_question(q)).0
    }

    /// P11: the answer, and whether this very call raised.
    pub fn claim_question_checked(&self, q: ClaimQuestion<'_>) -> (Answer<ClaimDecision>, bool) {
        self.ask(|plug| plug.claim_question(q))
    }
    pub fn claim_question(&self, q: ClaimQuestion<'_>) -> Answer<ClaimDecision> {
        self.claim_question_checked(q).0
    }
    pub fn partition_question(&self, q: PartitionQuestion<'_>) -> i64 {
        match self.ask(|plug| plug.partition_question(q)).0 {
            Answer::Is(workers) => workers.into(),
            Answer::Defer => 1,
        }
    }

    pub fn start_request(&self, q: StartRequest<'_>) -> Answer<Box<dyn StartRoute>> {
        self.ask(|plug| plug.start_request(q)).0
    }
    pub fn supervision_question(&self, q: SupervisionFacts<'_>) -> Answer<SupervisionDecision> {
        self.ask(|plug| plug.supervision_question(q)).0
    }
    pub fn admission_question(&self, q: FailureFacts<'_>) -> Answer<AdmissionDecision> {
        self.ask(|plug| plug.admission_question(q)).0
    }
    pub fn surface_question(&self, q: SurfaceFacts<'_>) -> Answer<SurfaceFields> {
        self.ask(|plug| plug.surface_question(q)).0
    }
    /// P20: told only while the plug wants it; `facts` made only then. Its answer is not read.
    pub fn notice(&self, facts: &dyn Fn() -> Option<Value>) {
        if self.wants(Point::Notice)
            && let Ok(Some(made)) = catch_unwind(AssertUnwindSafe(facts))
        {
            let facts = NoticeFacts::from(&made);
            let _ = self.ask(|plug| plug.notice_question(facts));
        }
    }

    pub fn power_question(&self, q: PowerFacts<'_>) -> Option<PowerAnswer> {
        if !self.wants(Point::Power) {
            return None;
        }
        match self.ask(|plug| plug.power_question(q)).0 {
            Answer::Is(value) => value.finish(),
            Answer::Defer => None,
        }
    }

    pub fn movement(&self, q: Movement<'_>) {
        let _ = self.ask(|plug| plug.movement(q));
    }
    pub fn tick_question(&self, q: TickQuestion<'_>) -> Answer<Box<dyn Errand>> {
        self.ask(|plug| plug.tick_question(q)).0
    }
    pub fn resident_question(&self, q: ResidentQuestion<'_>) -> Answer<Box<dyn Errand>> {
        self.ask(|plug| plug.resident_question(q)).0
    }
    pub fn session_kinds(&self) -> Vec<SessionKind> {
        let Answer::Is(mut words) = self.ask(|plug| plug.session_kinds()).0 else {
            return Vec::new();
        };
        words.sort_unstable_by_key(|word| word.as_str());
        words.dedup();
        words
    }
    pub fn widenings(&self) -> Vec<Widening> {
        let Answer::Is(mut words) = self.ask(|plug| plug.widenings()).0 else {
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
