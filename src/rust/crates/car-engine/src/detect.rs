//! Turning what Codex recorded into records this product owns (`engine/detect.py`).
//!
//! Detection registers a failure once, under an id derived from the failure itself, so the same interruption seen
//! twice is the same record - and a record whose turn is no longer the thread's latest is superseded rather than
//! recovered. v0.6.14: the edition's plug is asked at P17 about a failure core never recovers alone (engine/relaxed.rs).

use std::collections::BTreeSet;

use crate::RecordState;
use car_machine::domain::record::{RecordRef, Timestamp};
use car_machine::domain::{ids, skips, states};
use car_machine::json::{Map, Str, Value};
use car_machine::pytext::py_str;
use car_machine::pyval::{self, Py};
use car_machine::vocab_gen::domain_skips::{CATEGORY_OFF, CONVERSATION_OFF, NOT_RECOVERED};
use car_policy::classify::failures::{self, ADMISSIBLE, UNKNOWN, USAGE_LIMIT};
use car_policy::classify::{guards, ladder, needsyou};
use car_policy::plug::{Alternative, Answer, Point, ReadFailed, paced_as};
use car_scheduler::TurnRow;

use crate::compaction::COMPACTED;
use crate::freshness::available;
use crate::options::limits_of;
use crate::py::{self, get, row, text};
use crate::rec::{columns, state_of};
use crate::relaxed::UNADMITTED_SECONDS;
use crate::seam::{Register, ResetHint};
use crate::{Detection, Engine, Rec, Row};

/// v0.6.16-beta.3 (issue #27): how far before the look-back window failed turns are still read, to say once that each
/// came before it (A16) - the longest look-back Settings allow.
pub const PASSED_OVER_SECONDS: f64 = 7.0 * 86400.0;
/// The most (turn, reason) pairs and explained turns kept, the oldest let go first; and the most skip lines one check
/// writes - the rest are counted in one line.
pub const SKIPS_KEPT: usize = 20000;
pub const SKIPS_AT_ONCE: usize = 20;

/// `(reason, kind word)` of domain/skips.py.
pub type Why = (String, Value);

/// A turn id as a key of what was said.
fn turn_key(value: &Value) -> String {
    text(value).map_or_else(|| py_str(value), str::to_owned)
}

impl Engine {
    /// `waiting_state(row)`: the wait a record returns to when it goes back to waiting now.
    pub fn waiting_state(&self, row: &Row) -> Py<String> {
        states::waiting_state(&Value::Object(row.clone()), &Value::Float(self.now()))
            .map(str::to_owned)
    }

    /// `_keyed(found)`: a failure as this engine's home knows it (v0.6.15-beta).
    pub fn keyed(&self, found: Option<Map>) -> Py<Option<Map>> {
        let found = self.known_here(found.map(Detection::from_row))?;
        Ok(found.map(Detection::into_row))
    }

    pub(crate) fn known_here(&self, found: Option<Detection>) -> Py<Option<Detection>> {
        Self::in_home(found, &self.home_key).map_err(|error| error.0)
    }

    pub(crate) fn in_home(
        found: Option<Detection>,
        home: &str,
    ) -> Result<Option<Detection>, ReadFailed> {
        let Some(found) = found else {
            return Ok(None);
        };
        if home.is_empty() {
            return Ok(Some(found));
        }
        // The id is made of the four columns as they are: a missing one counts as null, and a wrong kind is refused.
        let row = found.as_ref().to_row();
        let key = ids::interruption_id(
            get(row, "thread_id"),
            get(row, "turn_id"),
            get(row, "completed_at"),
            get(row, "ordinal"),
            &Value::from(home),
        )
        .map_err(ReadFailed)?;
        Ok(Some(found.known_as(&key)))
    }

    /// `supersede_reason(row)`: why this interruption is no longer the one to recover.
    pub fn supersede_reason(&mut self, row: &Row) -> (String, String) {
        let record = columns(row);
        let progress = self
            .source
            .try_progress(
                record.thread_id().or_empty(),
                get(row, "ordinal"),
                record.turn_id().as_str(),
            )
            .is_ok_and(|answer| answer.later_turn());
        if progress && !self.only_wrap_ups_after(row) {
            return ("superseded_by_user".into(), "later_turn_exists".into());
        }
        ("superseded".into(), "latest_turn_changed".into())
    }

    /// `_only_wrap_ups_after(row)`: whether every turn after this record's is one a wrap-up of this product's started.
    fn only_wrap_ups_after(&mut self, row: &Row) -> bool {
        let thread = columns(row).thread_id().or_empty();
        if self.wrap_up_markers().get(thread).is_none_or(Vec::is_empty) {
            return false;
        }
        let proof = self.proof(row);
        let Ok(later) = self.source.try_later_turns(
            thread,
            get(row, "ordinal"),
            columns(row).turn_id().as_str(),
            &proof,
        ) else {
            return false;
        };
        !later.is_empty()
            && self
                .persons_turns(
                    thread,
                    later
                        .into_iter()
                        .map(car_scheduler::TurnRow::into_row)
                        .collect(),
                )
                .is_empty()
    }

    /// `detection_since(settings)`: where the look-back window opens (A16).
    pub fn detection_since(&self, settings: &Row) -> Py<f64> {
        self.since_armed(py::arithmetic(get(settings, "armed_at")))
    }

    /// Only a number, a boolean among them, says when recovery was armed. Without one nothing is detected.
    fn since_armed(&self, at: Option<f64>) -> Py<f64> {
        let armed = at.ok_or("TypeError")?;
        Ok(0.0_f64.max(armed - self.options.detection_lookback_seconds))
    }

    /// `not_taken_up(record)`: why a failure the history brought is still not taken up, or None.
    pub fn not_taken_up(&self, record: &Map) -> Py<Option<Why>> {
        let enabled = self
            .store
            .thread_enabled(columns(record).thread_id().or_empty())?;
        Ok(self.refusal(record, enabled))
    }

    fn refusal(&self, record: &Map, enabled: bool) -> Option<Why> {
        if !enabled {
            return Some((CONVERSATION_OFF.into(), Value::Null));
        }
        if !self.recovers(columns(record).category_text().or_empty()) {
            let kind = skips::kind(get(record, "category"));
            return Some((CATEGORY_OFF.into(), Value::from(kind)));
        }
        None
    }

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

    /// `_say_passed_over(since, asking)`: why each failed turn the history did not bring was passed over, once per
    /// turn; and how many failed turns the check saw, when that number changes. Never costs the tick.
    fn say_passed_over(&mut self, since: f64, asking: bool) {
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
            self.log(None, "not_taken_up_more", Value::from(more));
        }
        let seen = read.seen();
        if self
            .seen_failed
            .as_ref()
            .is_none_or(|old| !py::eq(old, seen))
        {
            self.seen_failed = Some(seen.clone());
            self.log(None, "failed_turns_seen", Value::from(py_str(seen)));
        }
    }

    // --------------------------------------------------------------- collect
    /// `_owner(thread_id, turn_id)`: which of our records put its continuation into this turn, if any.
    pub fn owner(&mut self, thread_id: &str, turn_id: &str) -> Py<Option<String>> {
        self.lineage(thread_id, turn_id)
            .map(|(id, confirmed)| id.filter(|_| confirmed))
            .map_err(|err| err.0)
    }

    /// `_legacy_carry(detection)`: the v0.5 no-progress carry, for a predecessor recorded before chains existed.
    fn legacy_carry(&mut self, detection: RecordRef<'_>) -> Py<Value> {
        let thread = detection.thread_id().or_empty();
        let previous: Vec<Row> = self
            .claimed(thread)?
            .into_iter()
            .filter(|row| {
                state_of(row) == Some(RecordState::Resumed)
                    && !columns(row).id().same(detection.id())
            })
            .collect();
        let Some(mut last) = previous.first() else {
            return Ok(Value::Null);
        };
        for row in &previous[1..] {
            // An ordinal that is missing or null has no order: the failure is left for the next look.
            if pyval::greater(get(row, "ordinal"), get(last, "ordinal"))? {
                last = row;
            }
        }
        let turn = columns(last).turn_id().as_str();
        let Ok(progress) = self.source.try_progress(thread, get(last, "ordinal"), turn) else {
            return Ok(Value::Null); // unreadable progress is not evidence of failure
        };
        if progress.answered() {
            return Ok(Value::Null); // something happened; the chain starts over
        }
        py::plus_one(get(last, "no_progress_count"))
    }

    pub(crate) fn collect_for_tick(&mut self, recorded_only: &mut bool) -> Py<()> {
        let settings = self.settings_now()?;
        if !settings.enabled().coerced() {
            return Ok(());
        }
        let since = self.since_armed(settings.armed_at().arithmetic())?;
        let values = self.policy();
        // v0.6.11: the same read also brings the failures a needs-you notice is raised for, only while one is on.
        let kinds = needsyou::kinds(&values);
        // Ask for unknown failures only where the reader can corroborate them.
        let corroborates = self.source.corroborates();
        let wanted = wanted_kinds(&kinds, corroborates);
        // v0.6.14: and, while the edition's plug wants P17, the failures it may take up and every error's shape.
        let asking = self.plug.wants(Point::Admission)
            && !self.observing_now(&settings)
            && !self.managed.disable_auto_resume;
        // Seat nufix (REVIEW-nu NUR-2): no live usage reading - in the product an app-server start - where v0.6.26 reads
        // none: Observe only, the usage-limit category switched off, the administrator's disable.
        let quiet = self.observing_now(&settings)
            || !self.recovers(USAGE_LIMIT)
            || self.managed.disable_auto_resume;
        // Shapes as v0.6.26 asks them (while the plug wants P17), and for NU6's corroboration where it can be made.
        let shapes = asking || corroborates;
        use crate::seam::History;
        let mut found = match self
            .source
            .try_latest_failures(since, &wanted, asking, shapes)
        {
            Ok(History::Present(rows)) => rows,
            Ok(History::NotYetCreated) => return Ok(()),
            Err(error) => {
                if error.class() == "SourceError" && self.source.history_fallback() {
                    *recorded_only = true;
                }
                return Err(error.class());
            }
        };
        for turn in &mut found {
            // A turn is offered to the plug only by a flag that reads as true.
            let admissible = turn.as_ref().admissible().coerced();
            let mut row = std::mem::replace(turn, TurnRow::from_row(Row::new())).into_row();
            let shape = row.shift_remove("shape").unwrap_or(Value::Null);
            row.shift_remove("admissible");
            *turn = TurnRow::from_row(row); // tell_needs_you still reads the stripped rows
            let failure = &*turn;
            let detected = self.source.try_detect(failure);
            let mut record = self.known_here(detected.map_err(|error| error.class())?)?;
            let mut hint = None;
            if record.is_none()
                && let Some((found, corroborated)) =
                    self.corroborated(failure.as_ref(), &shape, quiet)?
            {
                // Seat nufix (REVIEW-nu NUR-6): a failure registered here is never also told as passed over - the
                // history still calls its turn unknown (`say_passed_over`), as a usage limit Codex named is not.
                let turn = turn_key(get(found.as_ref().to_row(), "turn_id"));
                self.passed_known.keep(&turn, SKIPS_KEPT);
                (record, hint) = (Some(found), Some(corroborated));
            }
            let admissible = record.is_none() && admissible;
            if admissible {
                let offered = self.source.try_admissible(failure);
                record = self.known_here(offered.map_err(|error| error.class())?)?;
            }
            let Some(record) = record else { continue };
            // Seat nufix (REVIEW-nu NUR-3): a corroborated failure the store will not register is left as v0.6.26
            // leaves it (looked at, not recovered) and never stops the read for the other conversations.
            if let Some(hint) = hint {
                if self
                    .collect_one(&record, &shape, admissible, asking, Some(hint))
                    .is_err()
                {
                    if self.uncorroborated.len() > 512 {
                        self.uncorroborated.clear();
                    }
                    let key = record.as_ref().id().or_empty().to_owned();
                    self.uncorroborated.insert(key);
                }
                continue;
            }
            self.collect_one(&record, &shape, admissible, asking, None)?;
        }
        // v0.6.16-beta.3: and why every other failed turn of the read was passed over (issue #27).
        self.say_passed_over(since, asking);
        // A failure being recovered needs no "needs you" notice (engine/notices.rs).
        self.tell_needs_you(&found, since);
        Ok(())
    }

    /// v0.6.27 beta (seat nu-a; NO-UPKEEP-PLAN NU6, DECISIONS.md "The no-upkeep plan's questions" Q6): a failure with
    /// an error tag this version does not know (`failures::corroborable`), as the usage-limit record it is registered
    /// as and its reset hint - where the usage at the failure's time shows a window spent: the rate-limit snapshot
    /// Codex wrote before it (`snapshot_spent`), or - where that snapshot shows the codex window at 90 % or more and the
    /// failure is under CORROBORATION_SECONDS old - the live usage reading (`reading_spent`, the 30 s reading
    /// `usage()` keeps). None for everything else, which goes on exactly as in v0.6.26: a classified failure, an
    /// untagged one, a conversation switched off, one already recorded, and one looked at before and not corroborated
    /// (`uncorroborated`: each is looked at once). No message is read; the tag itself is never logged. Where `quiet`
    /// (nothing would be sent: Observe only, the usage-limit category off, the administrator's disable - seat nufix,
    /// REVIEW-nu NUR-2) the live usage is never read: the snapshot alone may still speak, as it starts nothing.
    fn corroborated(
        &mut self,
        failure: RecordRef<'_>,
        shape: &Value,
        quiet: bool,
    ) -> Py<Option<(Detection, ResetHint)>> {
        let mut entry = failure.to_row().clone();
        entry.insert(Str::from("shape"), shape.clone());
        let entry = Value::Object(entry);
        if failures::corroborable(&entry).is_none() {
            return Ok(None);
        }
        let mut record = failure.to_row().clone();
        record.insert(Str::from("category"), Value::from(USAGE_LIMIT));
        let Some(record) = self.known_here(Some(Detection::from_row(record)))? else {
            return Ok(None);
        };
        let known = record.as_ref();
        let key = known.id().or_empty().to_owned();
        let thread = known.thread_id().or_empty();
        if self.uncorroborated.contains(&key)
            || self.known_otherwise.contains(&key)
            || !self.store.thread_enabled(thread)?
            || self.store.get(&key)?.is_some()
        {
            return Ok(None);
        }
        let completed = known
            .timestamp(Timestamp::Completed)
            .arithmetic()
            .ok_or("TypeError")?;
        let snapshot = self
            .source
            .try_failure_snapshot(thread, known.turn_id().or_empty())
            .map_err(|error| error.class())?;
        let seen = snapshot.as_ref();
        if failures::snapshot_spent(seen.to_row()) {
            let limit = seen.limit_type().or_empty();
            let hint = failures::corroborated_hint(snapshot.reset_at(), limit);
            return Ok(Some((record, ResetHint::from_row(hint))));
        }
        let now = self.now();
        if completed > now {
            return Ok(None); // A clock correction can bring it into the window on a later look.
        }
        if failures::snapshot_high(seen.to_row())
            && now - completed <= failures::CORROBORATION_SECONDS
        {
            // No reading is started while the wait for a connection holds (`usage_later`'s), and an unreadable one is no
            // evidence either way: looked at again at the next check, while still fresh.
            if quiet || self.offline() {
                return Ok(None);
            }
            self.usage_after(completed, 0.0);
            let Ok(reading) = self.usage() else {
                return Ok(None);
            };
            if let Some(reset) = failures::reading_spent(&reading, completed) {
                let reset = if matches!(reset, Value::Null) {
                    snapshot.reset_at()
                } else {
                    &reset
                };
                let limit = RecordRef::from_value(&reading)
                    .and_then(|read| read.limit_type().as_str())
                    .unwrap_or(UNKNOWN);
                let hint = failures::corroborated_hint(reset, limit);
                return Ok(Some((record, ResetHint::from_row(hint))));
            }
            // A reading that does not say either way is no evidence.
            if !matches!(available(&reading), Ok(Some(_))) {
                return Ok(None);
            }
        }
        if self.uncorroborated.len() > 512 {
            self.uncorroborated.clear();
        }
        self.uncorroborated.insert(key);
        Ok(None)
    }

    fn collect_one(
        &mut self,
        record: &Detection,
        shape: &Value,
        admissible: bool,
        asking: bool,
        corroborated: Option<ResetHint>,
    ) -> Py<()> {
        let found = record.as_ref();
        let whole = found.to_row();
        let turn_id = get(whole, "turn_id");
        let thread = found.thread_id().or_empty();
        let key = found.id().or_empty().to_owned();
        let facts = crate::storeview::admission(self.store.as_ref(), &key, thread)
            .map_err(|error| error.class())?;
        let why = self.refusal(whole, facts.thread_enabled);
        if let Some((reason, kind)) = &why
            && reason == CONVERSATION_OFF
        {
            self.skip(thread, turn_id, reason, kind);
            return Ok(());
        }
        if facts.record.is_some() || self.known_otherwise.contains(&key) {
            return Ok(());
        }
        let category = found.category_text().or_empty();
        if let Some((reason, kind)) = why {
            // Logged once per interruption: the user switched this off deliberately.
            if !self.declined.contains(&key) {
                if self.declined.len() > 512 {
                    self.declined.clear();
                }
                self.declined.insert(key.clone());
                self.log(
                    Some(thread),
                    "category_recovery_disabled",
                    Value::from(category),
                );
            }
            self.skip(thread, turn_id, &reason, &kind);
            return Ok(());
        }
        let now = self.now();
        if admissible {
            let completed = found.timestamp(Timestamp::Completed).arithmetic();
            let completed = completed.ok_or("TypeError")?;
            let asked = self.unadmitted.get(&key).copied().unwrap_or(-1e18);
            if completed < now - ladder::ADMISSION_MAX_AGE as f64
                || now - asked < UNADMITTED_SECONDS
            {
                return Ok(()); // too old to take up, or put to the plug a moment ago
            }
        }
        let usage = category == USAGE_LIMIT;
        let turn = found.turn_id().or_empty();
        let hint = if corroborated.is_none() && usage {
            let read = self.source.try_reset_hint(thread, turn);
            Some(read.map_err(|error| error.class())?)
        } else {
            corroborated
        };
        // Only a usage limit has a hint. Any other failure waits for no reset, and nothing about it is uncertain.
        let (reset_at, limit_type, uncertain) =
            hint.map_or((Value::Null, category.into(), false), |hint| {
                (
                    hint.reset_at().clone(),
                    hint.limit_type().clone(),
                    hint.as_ref().uncertain().coerced(),
                )
            });
        // store.register accepts only these exact detection fields.
        let kept = |name| (name, get(whole, name).clone());
        let detection = Detection::from_row(row(vec![
            kept("thread_id"),
            kept("turn_id"),
            kept("completed_at"),
            kept("started_at"),
            kept("ordinal"),
            kept("interruption_id"),
            ("reset_at", reset_at.clone()),
            ("limit_type", limit_type),
            ("uncertain", Value::Bool(uncertain)),
            ("category", Value::from(category)),
        ]));
        // Zero and "" are no reset, as null is.
        let reset = detection.as_ref().timestamp(Timestamp::Reset);
        // Defer just this turn. A local read failure must not poison corroboration either.
        let Ok((owner, _)) = self.lineage(thread, turn) else {
            return Ok(());
        };
        let Ok(progress) = self.source.try_turn_progress(thread, turn) else {
            return Ok(());
        };
        if !matches!(
            self.child_ready(thread, turn, owner.as_deref(), progress),
            Ok(true)
        ) {
            return Ok(());
        }
        let carry = if owner.is_some() {
            Value::Null
        } else {
            self.legacy_carry(detection.as_ref())?
        };
        let (mut answer, mut parent) = (Answer::Defer, None);
        if asking {
            let Some(decided) = self.taken_up(
                whole,
                shape,
                owner.as_deref(),
                progress,
                &carry,
                admissible,
                now,
            )?
            else {
                return Ok(());
            };
            (answer, parent) = decided;
        }
        let poll = self.options.conservative_poll_seconds;
        let (state, when) = if usage {
            if reset.is_set() {
                let reset_at = reset.arithmetic().ok_or("TypeError")?;
                (
                    RecordState::WaitingReset,
                    (now + 30.0).max(reset_at + self.options.reset_grace_seconds),
                )
            } else {
                (RecordState::WaitingPoll, now + poll)
            }
        } else if answer == Answer::Is(Alternative::Capacity) {
            (
                RecordState::WaitingBackoff,
                now + self.capacity_wait(parent.as_ref())?,
            )
        } else if let Some(paced) = match &answer {
            Answer::Is(word) => paced_as(*word),
            Answer::Defer => None,
        } {
            // Taken up as a temporary kind (P17): waited, counted and switched off as that kind.
            let wait = self.detection_wait(paced, thread, turn, owner.as_deref(), &Value::Null)?;
            (RecordState::WaitingBackoff, now + wait)
        } else if admissible {
            let wait = self.admitted_wait(
                parent.as_ref(),
                detection.as_ref().to_row(),
                owner.as_deref(),
            )?;
            (RecordState::WaitingBackoff, now + wait)
        } else {
            // The preset's first wait, as in v0.6.10; from v0.6.11 the Custom ladder's step for this attempt at the
            // task, a Retry-After Codex named, and jitter, each only if set.
            let wait = self.detection_wait(
                category,
                thread,
                turn,
                owner.as_deref(),
                get(whole, "retry_after"),
            )?;
            (RecordState::WaitingBackoff, now + wait)
        };
        // v0.6.11: a conversation that asks first, or only notifies, has what it detects held for a person.
        let mut hold = self.admission(thread, now)?;
        // And what the two guards keep of it, each only while it is on (engine/guard.rs).
        let facts = self.detected_facts(thread);
        if matches!(hold, Value::Null)
            && guards::over(&self.policy(), get(&facts, "context_tokens"))
        {
            hold = Value::from(guards::CONTEXT_HOLD);
        }
        // One transaction: the record can never exist without its real schedule and the counters of its task.
        let limits = if answer == Answer::Is(Alternative::Capacity) {
            self.capacity_limits()
        } else {
            self.limits()
        };
        let options = Register {
            state,
            next_retry_at: when,
            owner_id: owner.clone(),
            failed_turn_progress: progress.map_or(Value::Null, Value::Bool),
            legacy_carry: carry,
            limits: limits_of(&limits),
            hold,
            home_key: self.home_key.clone(),
            folder: if self.home_key.is_empty() {
                self.default_home_key.clone()
            } else {
                String::new()
            },
            task_print: get(&facts, "task_print").clone(),
            context_tokens: get(&facts, "context_tokens").clone(),
        };
        let registered = self.store.try_register(&detection, now, &options);
        if !registered.map_err(|error| error.class())? {
            if self.known_otherwise.len() > 512 {
                self.known_otherwise.clear();
            }
            self.known_otherwise.insert(key);
            return Ok(());
        }
        let registered = Rec::from_row(self.store.get(&key)?.ok_or("TypeError")?);
        if admissible {
            self.log(Some(thread), "failure_taken_up", Value::from(key.as_str()));
            self.passed_known.keep(turn, SKIPS_KEPT);
        } else if usage {
            self.log(
                Some(thread),
                "usageLimitExceeded_detected",
                Value::from(key.as_str()),
            );
        } else {
            self.log(
                Some(thread),
                "transient_failure_detected",
                Value::from(category),
            );
        }
        if let Some(state) = registered.state().filter(|s| s.is_terminal()) {
            let registered_state = state.as_str();
            // Created already stopped: said once, and never as "will resume".
            let last = registered.field("last_error").clone();
            self.log(Some(thread), registered_state, last.clone());
            let detail = row(vec![
                ("state", Value::from(registered_state)),
                ("reason", last),
            ]);
            self.announce("stopped", registered.row(), detail);
            return Ok(());
        }
        if usage && reset.is_set() {
            let at = py::int_of(&reset_at)?;
            self.log(Some(thread), "reset_expected", Value::from(at.to_string()));
        } else if usage {
            let poll = (self.options.conservative_poll_seconds as i64).to_string();
            self.log(
                Some(thread),
                "reset_unknown_conservative_poll",
                Value::from(poll),
            );
        }
        if uncertain {
            self.log(Some(thread), "blocking_limit_uncertain", Value::Null);
        }
        // A held one says it waits for a person, never that it will resume. Only null and no column are no hold.
        let held = match registered.field("hold") {
            Value::Null => Map::new(),
            hold => row(vec![("hold", hold.clone())]),
        };
        self.announce("interruption", registered.row(), held);
        Ok(())
    }
}

/// Seat b2red: the kinds `collect` asks `latest_failures` for - the needs-you kinds that are on (v0.6.11), and `unknown`
/// (NU6) only where the source can corroborate one; v0.6.26's `kinds` alone otherwise.
fn wanted_kinds(kinds: &[&'static str], corroborates: bool) -> Vec<&'static str> {
    let mut wanted = kinds.to_vec();
    if corroborates && !wanted.contains(&UNKNOWN) {
        wanted.push(UNKNOWN);
    }
    wanted
}

#[cfg(test)]
mod tests;
