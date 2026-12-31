//! A stored record that does not hold up is left out of the looks that come back, and said once: the others go on. It is
//! never sent, and what may be in flight for it still holds its conversation, for a claim counts that in the store.

use car_machine::domain::newtypes::HomeKey;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::json::Value;
use car_machine::lax::Fault;
use car_scheduler::Sweep;

use crate::detect::SKIPS_KEPT;
use crate::{Engine, RecordState, UNSENT};

/// What was left out since the last tick ended: the event to say, the record's id and its conversation.
pub(crate) type LeftOut =
    std::cell::RefCell<std::collections::BTreeSet<(&'static str, String, String)>>;

impl Engine {
    pub(crate) fn swept(
        &self,
        states: &[RecordState],
        home: Option<&HomeKey>,
        time: Option<&dyn Fn() -> (f64, f64)>,
        wanted: &mut dyn FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Vec<Record>, Fault> {
        // Only what waits is known not to have been sent.
        let event = if states.iter().all(|state| UNSENT.contains(state)) {
            "eligibility_check_failed_no_submission"
        } else {
            "reconciliation_unavailable"
        };
        self.store.swept_records(&mut Sweep {
            states,
            home,
            time,
            wanted,
            left_out: &mut |id, thread| {
                let named = (event, id.to_owned(), thread.to_owned());
                self.left_out.borrow_mut().insert(named);
            },
        })
    }

    /// Whether a conversation keeps a stored record that does not hold up, while the store itself still answers: what
    /// could not be looked at for that conversation then says nothing of the others.
    pub(crate) fn damaged(&self, thread: &str) -> bool {
        let mut found = false;
        let swept = self.store.swept_records(&mut Sweep {
            states: RecordState::ALL,
            home: None,
            time: None,
            wanted: &mut |_| false,
            left_out: &mut |_, at| found |= at == thread,
        });
        swept.is_ok() && found
    }

    pub(crate) fn say_left_out(&mut self) {
        for (event, id, thread) in std::mem::take(self.left_out.get_mut()) {
            if self.skips_told.keep_pair(&id, event, SKIPS_KEPT) {
                self.log((!thread.is_empty()).then_some(&*thread), event, Value::Null);
            }
        }
    }
}
