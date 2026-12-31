//! A record whose schedule does not pass: what is written down for its wait, and how a damaged time is told.

use car_machine::domain::record::Timestamp;
use car_machine::pyval::Py;
use car_policy::classify::gates::{POSTPONED, QUIET_HOURS, Vector};

use crate::detect::SKIPS_KEPT;
use crate::py::WRONG_KIND;
use crate::{Engine, Rec};

const NOT_DUE: &str = "not_due";
const RESET: &str = "waiting_reset";

impl Engine {
    pub(crate) fn scheduled(
        &mut self,
        rec: &Rec,
        vector: &mut Vector,
        now: f64,
        quiet_until: Option<f64>,
    ) -> Py<()> {
        let row = rec.row();
        let due = rec.as_ref().timestamp(Timestamp::NextRetry).or_zero() <= now;
        let said = vector.or_unknown("schedule").1;
        let which = match said.as_str() {
            NOT_DUE => Some(Timestamp::NextRetry),
            RESET => Some(Timestamp::Reset),
            POSTPONED => Some(Timestamp::NotBefore),
            _ => None,
        };
        if let Some(which) = which
            && !rec
                .as_ref()
                .timestamp(which)
                .arithmetic()
                .is_some_and(f64::is_finite)
        {
            // Nobody knows until when: it waits for a person, and is said once.
            const EVENT: &str = "eligibility_check_failed_no_submission";
            if self
                .skips_told
                .keep_pair(rec.key(), &format!("{EVENT} {said}"), SKIPS_KEPT)
            {
                self.log(Some(rec.thread()), EVENT, car_machine::json::Value::Null);
            }
            return Ok(());
        }
        if said == RESET && due {
            // A usage reset still ahead is a wait with a reason, never a record that is due every poll.
            let reset = rec.as_ref().timestamp(Timestamp::Reset).arithmetic();
            let wait = reset.ok_or(WRONG_KIND)? + self.options.reset_grace_seconds - now;
            self.wait(row, RESET, Some(RESET), wait, vector)
        } else if said == POSTPONED && due {
            self.postponed(rec, vector, now)
        } else if said == QUIET_HOURS {
            let wait = quiet_until.ok_or(WRONG_KIND)? - now;
            self.quiet(row, vector, wait)
        } else {
            Ok(())
        }
    }
}
