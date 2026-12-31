//! The plug has already identified the point. Retain the old capability
//! dispatch only here, under the same turn and with one arbitration per call.
use crate::runtime::{HookResult, Runtime};
use car_machine::json::Str;
use car_policy::plug::*;

impl Runtime {
    pub(crate) fn notice_question(&self, q: NoticeFacts<'_>) -> HookResult<Answer<()>> {
        self.asked(&q)?;
        Ok(Answer::Defer)
    }

    pub(crate) fn power_answer(&self, q: PowerFacts<'_>) -> HookResult<Answer<PowerAnswer>> {
        self.asked(&q)
    }

    pub(crate) fn admission_question(
        &self,
        q: FailureFacts<'_>,
    ) -> HookResult<Answer<AdmissionDecision>> {
        self.asked(&q)
    }

    pub(crate) fn unloaded_question(
        &self,
        q: UnloadedQuestion<'_>,
    ) -> HookResult<Answer<answers::Unloaded>> {
        self.asked(&q)
    }

    pub(crate) fn verify_question(
        &self,
        q: VerifyQuestion<'_>,
    ) -> HookResult<Answer<VerifyDecision>> {
        self.asked(&q)
    }

    pub(crate) fn delivery_question(
        &self,
        q: DeliveryQuestion<'_>,
    ) -> HookResult<Answer<DeliveryDecision>> {
        self.asked(&q)
    }

    pub(crate) fn sender_question(
        &self,
        q: SenderQuestion<'_>,
    ) -> HookResult<Answer<Box<dyn Channel>>> {
        self.asked(&q)
    }

    pub(crate) fn text_question(&self, q: TextQuestion<'_>) -> HookResult<Answer<Str>> {
        self.asked(&q)
    }

    pub(crate) fn schedule_question(
        &self,
        q: ScheduleQuestion<'_>,
    ) -> HookResult<Answer<ScheduleDecision>> {
        self.asked(&q)
    }

    pub(crate) fn outcome_question(
        &self,
        q: OutcomeQuestion<'_>,
    ) -> HookResult<Answer<OutcomeDecision>> {
        self.asked(&q)
    }

    pub(crate) fn gate_question(&self, q: GateQuestion<'_>) -> HookResult<Answer<GateDecision>> {
        self.asked(&q)
    }
}
