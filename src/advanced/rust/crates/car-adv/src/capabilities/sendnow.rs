//! The code of `send_now` (`control/sendnow.py`'s `SendNow`): its hook at P7. The request a person makes is
//! `control::sendnow`'s.

use car_config::Paths;
use car_machine::domain::ids;
use car_machine::json::Value;
use car_policy::plug::{Answer, ScheduleDecision, ScheduleQuestion};

use super::{Binding, Code, Raised, Reply};
use crate::control::kit::{among, field};
use crate::state::freshness::fresh;

/// `SendNow(paths)`: the capability's code, its hook at P7.
pub struct SendNow {
    pub paths: Paths,
    binding: Option<Binding>,
}

impl Code for SendNow {
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.binding = Some(binding);
        Some(Ok(()))
    }

    /// P7: SEND_NOW for a record core holds as waiting that a person asked to send now, with a request still fresh.
    fn schedule(&mut self, q: ScheduleQuestion<'_>) -> Reply<ScheduleDecision> {
        let Some(binding) = &self.binding else {
            return Ok(Answer::Defer);
        };
        let record = q.record.as_value();
        let key = field(record, "interruption_id");
        if !among(
            &field(record, "state"),
            car_machine::vocab_gen::domain_states::WAITING,
        ) || !ids::is_interruption_id(&key, false)
        {
            return Ok(Answer::Defer);
        }
        let answer = binding.with(|scoped| {
            let asked = scoped.request(&key).ok()?;
            let since = scoped.since().ok()?;
            let now = scoped.now();
            let asked = asked.map_or(Value::Null, Value::Object);
            Some(fresh(&asked, &since, now))
        });
        Ok(if answer.flatten() == Some(true) {
            Answer::Is(ScheduleDecision::SendNow)
        } else {
            Answer::Defer
        })
    }
}

/// `make(paths)`: the capability's factory.
pub fn make(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(SendNow {
        paths: paths.clone(),
        binding: None,
    }))
}
