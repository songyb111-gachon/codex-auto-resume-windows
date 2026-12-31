//! The plug has already identified the point. Retain the old capability
//! dispatch only here, under the same turn and with one arbitration per call.
use crate::capabilities::Said;
use crate::runtime::{HookResult, Runtime};
use car_machine::json::{Str, Value};
use car_policy::plug::*;

impl Runtime {
    pub(crate) fn notice_question(&self, q: NoticeFacts<'_>) -> HookResult<Answer<()>> {
        self.ask(Point::Notice, &[q.fields])?;
        Ok(Answer::Defer)
    }

    pub(crate) fn power_answer(&self, q: PowerFacts<'_>) -> HookResult<Answer<Value>> {
        Ok(match self.ask(Point::Power, &[q.fields])? {
            Said::Defer => Answer::Defer,
            said => said.to_value().map_or(Answer::Defer, Answer::Is),
        })
    }

    pub(crate) fn admission_question(
        &self,
        q: FailureFacts<'_>,
    ) -> HookResult<Answer<AdmissionDecision>> {
        self.decision(Point::Admission, &[q.record.as_value()])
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

    fn decision<D: TryFrom<Alternative>>(
        &self,
        point: Point,
        args: &[&Value],
    ) -> HookResult<Answer<D>> {
        Ok(crate::plug::decided(self.ask(point, args)?).decision())
    }
}
