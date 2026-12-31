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

    pub(crate) fn unloaded_for(&self, record: &Value) -> HookResult<Answer<Unloaded>> {
        Ok(match self.ask(Point::Unloaded, &[record])? {
            Said::Route(route) => Answer::Is(Unloaded::Route(route)),
            said => match said.text().and_then(Alternative::parse) {
                Some(word) => Answer::Is(Unloaded::Queued(word)),
                None => Answer::Defer,
            },
        })
    }

    pub(crate) fn unloaded_question(
        &self,
        q: UnloadedQuestion<'_>,
    ) -> HookResult<Answer<answers::Unloaded>> {
        Ok(self
            .unloaded_for(q.record.as_value())?
            .checked(|answer| answer.try_into().ok()))
    }

    pub(crate) fn verify_question(
        &self,
        q: VerifyQuestion<'_>,
    ) -> HookResult<Answer<VerifyDecision>> {
        self.decision(Point::Verify, &[&q.with_clock()])
    }

    pub(crate) fn delivery_question(
        &self,
        q: DeliveryQuestion<'_>,
    ) -> HookResult<Answer<DeliveryDecision>> {
        self.decision(Point::Delivery, &[q.record.as_value()])
    }

    pub(crate) fn text_for(&self, record: &Value, text: &Str) -> HookResult<Answer<Str>> {
        Ok(
            match self.ask(Point::Text, &[record, &Value::Str(text.clone())])? {
                Said::Word(word) => Answer::Is(word.as_str().into()),
                Said::Value(value) => value.into_text().map_or(Answer::Defer, Answer::Is),
                _ => Answer::Defer,
            },
        )
    }

    pub(crate) fn sender_for(&self, record: &Value) -> HookResult<Answer<Box<dyn Channel>>> {
        Ok(match self.ask(Point::Sender, &[record])? {
            Said::Channel(channel) => Answer::Is(channel),
            _ => Answer::Defer,
        })
    }

    pub(crate) fn sender_question(
        &self,
        q: SenderQuestion<'_>,
    ) -> HookResult<Answer<Box<dyn Channel>>> {
        self.sender_for(q.record.as_value())
    }

    pub(crate) fn text_question(&self, q: TextQuestion<'_>) -> HookResult<Answer<Str>> {
        self.text_for(q.record.as_value(), q.text)
    }

    pub(crate) fn schedule_question(
        &self,
        q: ScheduleQuestion<'_>,
    ) -> HookResult<Answer<ScheduleDecision>> {
        self.decision(Point::Schedule, &[q.record.as_value(), &q.due_value()])
    }

    pub(crate) fn outcome_question(
        &self,
        q: OutcomeQuestion<'_>,
    ) -> HookResult<Answer<OutcomeDecision>> {
        self.decision(Point::Outcome, &[q.record.as_value(), &q.outcome.into()])
    }

    pub(crate) fn gate_question(&self, q: GateQuestion<'_>) -> HookResult<Answer<GateDecision>> {
        self.decision(
            Point::Gates,
            &[&q.name.into(), q.record.as_value(), &q.gate_values()],
        )
    }

    fn decision<D: TryFrom<Alternative>>(
        &self,
        point: Point,
        args: &[&Value],
    ) -> HookResult<Answer<D>> {
        Ok(crate::plug::decided(self.ask(point, args)?).decision())
    }
}
