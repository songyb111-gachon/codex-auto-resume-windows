//! What the look says about the failed turns it did not take up, once for each.

use std::collections::BTreeSet;

use car_machine::domain::record::{RecordRef, Timestamp};
use car_machine::json::Value;
use car_machine::pytext::py_str;
use car_machine::vocab_gen::domain_skips::NOT_RECOVERED;
use car_policy::classify::failures::ADMISSIBLE;

use crate::Engine;
use crate::compaction::COMPACTED;
use crate::py::{self, get, text};

/// v0.6.16-beta.3 (issue #27): how far before the look-back window failed turns are still read, to say once that each
/// came before it (A16) - the longest look-back Settings allow.
pub const PASSED_OVER_SECONDS: f64 = 7.0 * 86400.0;
/// The most (turn, reason) pairs and explained turns kept, the oldest let go first; and the most skip lines one check
/// writes - the rest are counted in one line.
pub const SKIPS_KEPT: usize = 20000;
pub const SKIPS_AT_ONCE: usize = 20;

/// Said once for a failed turn that was seen and cannot be judged: nothing is registered or sent for it.
pub(super) const UNJUDGED: &str = "detection_unavailable_no_submission";

/// A turn id as a key of what was said.
pub(super) fn turn_key(value: &Value) -> String {
    text(value).map_or_else(|| py_str(value), str::to_owned)
}

impl Engine {
    /// `_skip(thread_id, turn_id, reason, kind)`: one line for a failed turn not taken up, once per turn and reason.
    pub(crate) fn skip(&mut self, thread_id: &str, turn_id: &Value, reason: &str, kind: &Value) {
        if self
            .skips_told
            .keep_pair(&turn_key(turn_id), reason, SKIPS_KEPT)
        {
            let detail = Value::Array(vec![turn_id.clone(), Value::from(reason), kind.clone()]);
            self.log(Some(thread_id), "not_taken_up", detail);
        }
    }

    /// A failed turn that cannot be judged as it reads now: the event is said once for it, and a later look may do more.
    pub(crate) fn unjudged(&mut self, thread_id: &str, turn_id: &Value, event: &str) {
        self.say_once(thread_id, &turn_key(turn_id), event, event);
    }

    /// One line about what `id` names, once for each `why`.
    pub(crate) fn say_once(&mut self, thread: &str, id: &str, why: &str, event: &str) {
        if self.skips_told.keep_pair(id, why, SKIPS_KEPT) {
            self.log((!thread.is_empty()).then_some(thread), event, Value::Null);
        }
    }

    /// The same for a turn as the history lists it.
    pub(super) fn unjudged_turn(&mut self, turn: RecordRef<'_>) {
        let row = turn.to_row();
        self.unjudged(turn.thread_id().or_empty(), get(row, "turn_id"), UNJUDGED);
    }

    /// `_say_passed_over(since, asking)`: why each failed turn the history did not bring was passed over, once per
    /// turn; and how many failed turns the check saw, when that number changes. Never costs the tick.
    pub(super) fn say_passed_over(&mut self, since: f64, asking: bool) {
        let before = if self.passed_since != Some(since) {
            0.0_f64.max(since - PASSED_OVER_SECONDS)
        } else {
            since
        };
        self.passed_since = Some(since);
        let known: BTreeSet<String> = self.passed_known.keys().map(str::to_owned).collect();
        let Ok(read) = self.source.try_passed_over(since, before, &known) else {
            return;
        };
        let mut said: Vec<RecordRef<'_>> = Vec::new();
        for entry in read.passed() {
            if entry.reason().as_str() == Some(NOT_RECOVERED)
                && asking
                && entry
                    .category_text()
                    .as_str()
                    .is_some_and(|c| ADMISSIBLE.contains(&c) && c != COMPACTED)
            {
                continue;
            }
            // Explained once, and only where a reason is given: an empty one still is.
            let turn = turn_key(get(entry.to_row(), "turn_id"));
            if self.passed_known.keep(&turn, SKIPS_KEPT) && !entry.reason().absent() {
                said.push(entry);
            }
        }
        // The newest first, SKIPS_AT_ONCE of them, and how many more in one line. No time, or none that is a number,
        // is the oldest.
        let at =
            |entry: &RecordRef<'_>| entry.timestamp(Timestamp::Completed).or(0.0).unwrap_or(0.0);
        car_machine::pyval::sort_by(&mut said, &mut |a, b| {
            at(b)
                .partial_cmp(&at(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (index, entry) in said.iter().enumerate() {
            // The history's own words, printed as they are where they are no text.
            let row = entry.to_row();
            let (turn, reason) = (get(row, "turn_id"), py_str(get(row, "reason")));
            if index < SKIPS_AT_ONCE {
                let thread = entry.thread_id().or_empty();
                self.skip(thread, turn, &reason, get(row, "kind"));
            } else {
                self.skips_told
                    .keep_pair(&turn_key(turn), &reason, SKIPS_KEPT);
            }
        }
        if said.len() > SKIPS_AT_ONCE {
            let more = (said.len() - SKIPS_AT_ONCE).to_string();
            self.log(None, "not_taken_up_more", more.into());
        }
        let seen = read.seen();
        if self
            .seen_failed
            .as_ref()
            .is_none_or(|old| !py::eq(old, seen))
        {
            self.seen_failed = Some(seen.clone());
            self.log(None, "failed_turns_seen", py_str(seen).into());
        }
    }
}
