//! Reading how a recovered turn ended, and what that costs the budgets (`engine/outcome.py`).
//!
//! Progress is the measure: a turn that ran and produced nothing is not a success, and a usage limit met again is a
//! wait rather than a failure.

use crate::RecordState;
use car_machine::domain::record::Timestamp;
use car_machine::domain::states::{BOOT_MARGIN, ended_by_boot, still_followed};
use car_machine::json::Value;
use car_machine::pyval;
use car_policy::classify::failures::USAGE_LIMIT;
use car_policy::plug::ReadFailed;

use crate::impossible::usage_reason;
use crate::lags::available;
use crate::py::{self, WRONG_KIND, field, get, text, truthy};
use crate::rec::{columns, state_of};
use crate::seam::TurnObservation;
use crate::{Engine, Rec, Res, Row};

/// A Windows start this many seconds after the turn was seen starting ended it.
pub const CUT_OFF_BOOT_MARGIN: f64 = BOOT_MARGIN;

impl Engine {
    // A sole possible parent still supplies stops and budgets, even when the watch
    // cannot confirm a receipt. Multiple candidates must wait for better evidence.
    pub(crate) fn lineage(
        &mut self,
        thread_id: &str,
        turn_id: &str,
    ) -> Result<(Option<String>, bool), ReadFailed> {
        let candidates: Vec<Row> = self
            .claimed(thread_id)
            .map_err(|fault| ReadFailed(fault.class()))?
            .into_iter()
            .filter(|row| columns(row).recovery_turn_id().absent())
            .collect();
        if candidates.is_empty() {
            return Ok((None, false));
        }
        // During a rebuild the failed turn can precede its user messages.
        // Check before reading markers so a catch-up cannot validate an earlier empty read.
        if self.projection_now(thread_id) != Some(true) {
            return Err(ReadFailed("SourceError"));
        }
        let proofs: Vec<String> = candidates.iter().map(|row| self.proof(row)).collect();
        let present = self
            .source
            .turn_markers(thread_id, turn_id, &proofs)
            .map_err(ReadFailed)?;
        let owners: Vec<_> = candidates
            .iter()
            .filter(|row| present.contains(&self.proof(row)))
            .collect();
        match owners.as_slice() {
            [] => Ok((None, false)),
            [one] => {
                let one = columns(one);
                let confirmed = !matches!(
                    one.last_error().as_str(),
                    Some("ambiguous_receipt" | "duplicate_marker")
                );
                if confirmed && present.len() != 1 {
                    return Err(ReadFailed("SourceError"));
                }
                Ok((Some(one.id().or_empty().to_owned()), confirmed))
            }
            _ => Err(ReadFailed("SourceError")),
        }
    }

    // A copied history can have the same thread and turn in two folders.
    // Only use a correlated parent from this engine's route. A local marker
    // still counts if another folder already claimed the turn id.
    pub(crate) fn local_parent(
        &self,
        thread: &str,
        turn: &str,
        owner: Option<&str>,
    ) -> Result<Option<Row>, ReadFailed> {
        let local = |row: &Row| columns(row).home_key().or_empty() == self.home_key;
        let parent = self
            .store
            .chain_parent(thread, turn, owner)
            .map_err(ReadFailed)?;
        if parent.as_ref().is_none_or(local) {
            return Ok(parent);
        }
        let Some(id) = owner else { return Ok(None) };
        Ok(self
            .store
            .get(id)
            .map_err(ReadFailed)?
            .filter(|row| local(row) && columns(row).thread_id().as_str() == Some(thread)))
    }

    // A failure can arrive between observe and collect. Give observe a chance
    // to record a person's handover before register inherits the counters.
    pub(crate) fn child_ready(
        &self,
        thread: &str,
        turn: &str,
        owner: Option<&str>,
        progress: Option<bool>,
    ) -> Res<bool> {
        let Some(parent) = self
            .local_parent(thread, turn, owner)
            .map_err(|err| err.0)?
            .map(Rec::from_row)
        else {
            return Ok(true);
        };
        let record = parent.as_ref();
        // A turn the watch has not tied to its record yet has not been observed either. The next watch does, or says
        // that it cannot: nothing is waited for then.
        // Nor of one it has let go of: an unknown send is looked for a day, and what turns up later is the failure's own.
        let untied = ["duplicate_marker", "ambiguous_receipt"];
        let followed = || {
            let window = Value::Float(self.options.unknown_reconcile_window_seconds);
            still_followed(parent.whole(), &Value::Float(self.now()), &window).unwrap_or(true)
        };
        let state = parent.state();
        let unobserved = match state {
            Some(RecordState::TurnStarted) => true,
            Some(
                RecordState::Submitting
                | RecordState::Queued
                | RecordState::SubmissionUnknown
                | RecordState::WithdrawnUnconfirmed,
            ) => {
                !untied.contains(&record.last_error().or_empty())
                    && (state != Some(RecordState::SubmissionUnknown) || followed())
            }
            _ => false,
        };
        if progress.is_none() || unobserved {
            return Ok(false);
        }
        // No observe pass will settle these: the receipt stayed unproven, or the look at the turn was given up.
        let unsettled = matches!(
            state,
            Some(
                RecordState::Submitting
                    | RecordState::Queued
                    | RecordState::SubmissionUnknown
                    | RecordState::WithdrawnUnconfirmed
                    | RecordState::OutcomeUnverified
            )
        );
        if unsettled && !record.cancel_requested().coerced() && !record.user_joined().coerced() {
            // Nothing goes on after a turn until a look has shown whether a person took it over. Keep that evidence
            // before registration, without claiming the send was confirmed.
            let seen = self
                .source
                .try_turn_observation(thread, turn, &self.proof(parent.row()))
                .map_err(|error| error.class())?;
            if !seen.found() {
                return Ok(false);
            }
            if seen.joined().ok_or(WRONG_KIND)? && !seen.worked_before() {
                self.store.update(
                    parent.key(),
                    &py::row(vec![("user_joined", Value::Bool(true))]),
                    Some(self.now()),
                    None,
                    0,
                )?;
            }
        }
        Ok(true)
    }

    // ----------------------------------------------------------- the outcome
    /// `observe(row)`: follow our own recovery turn to its end, reading that turn only.
    pub fn observe(&mut self, row: &Row) -> Res<()> {
        let now = self.now();
        let proof = self.proof(row);
        let record = columns(row);
        let seen = self
            .source
            .try_turn_observation(
                record.thread_id().or_empty(),
                record.recovery_turn_id().or_empty(),
                &proof,
            )
            .ok();
        let started = record.timestamp(Timestamp::TurnStarted);
        // Replacing a lost start with today's clock on every look would move the deadline forever.
        let anchor = [
            Timestamp::TurnStarted,
            Timestamp::Submitted,
            Timestamp::Detected,
        ]
        .into_iter()
        .find_map(|which| {
            record
                .timestamp(which)
                .arithmetic()
                .filter(|t| t.is_finite() && *t != 0.0)
        })
        .unwrap_or(0.0);
        let deadline = anchor + self.options.unknown_reconcile_window_seconds;
        let unreadable = |engine: &mut Self| {
            if now >= deadline {
                engine.transition(
                    row,
                    "outcome_unverified",
                    Some("outcome_deadline"),
                    None,
                    None,
                    Row::new(),
                )
            } else {
                Err(WRONG_KIND.into())
            }
        };
        let Some(started) = started.or(now) else {
            return unreadable(self);
        };
        let Some(seen) = seen.filter(TurnObservation::found) else {
            return if now >= deadline {
                unreadable(self)
            } else {
                Ok(())
            };
        };
        // Kept as the source said it. A status that is no text is none of the words below.
        let status = seen.status();
        let status_word = text(status);
        let Some(foreign) = seen.joined() else {
            return unreadable(self);
        };
        let with_status = |status: &Value| py::row(vec![("recovery_turn_status", status.clone())]);
        let state = state_of(row);
        if foreign && seen.worked_before() {
            // Our continuation worked, then a person's message entered the turn: a recovery.
            if state == Some(RecordState::TurnStarted) {
                self.transition(row, "turn_completed", None, None, None, with_status(status))?;
            } else {
                self.transition(
                    row,
                    "recovered",
                    Some("progress_then_user_joined"),
                    None,
                    None,
                    with_status(status),
                )?;
            }
        } else if foreign {
            // A person joined before the turn did anything: theirs, handed over at once.
            self.transition(
                row,
                "handed_over",
                Some("user_joined"),
                None,
                None,
                py::row(vec![
                    ("user_joined", Value::Bool(true)),
                    ("recovery_turn_status", status.clone()),
                ]),
            )?;
        } else if status_word == Some("other") {
            self.transition(
                row,
                "outcome_unverified",
                Some("unknown_turn_status"),
                None,
                None,
                py::row(vec![("recovery_turn_status", Value::from("other"))]),
            )?;
        } else if status_word == Some("inProgress") {
            if self.cut_off(row, &seen)? {
                // The row can never finish; judged as a failed turn is.
                if !seen.progress() {
                    self.transition(
                        row,
                        "outcome_unverified",
                        Some("stale_turn_row"),
                        None,
                        None,
                        Row::new(),
                    )?;
                } else if state == Some(RecordState::TurnStarted) {
                    self.transition(row, "turn_completed", None, None, None, with_status(status))?;
                } else {
                    self.transition(
                        row,
                        "recovered",
                        Some("progress_then_turn_cut_off"),
                        None,
                        None,
                        with_status(status),
                    )?;
                }
            } else if now >= deadline {
                return unreadable(self);
            } else if record.recovery_turn_status().as_str() != Some("inProgress") {
                self.store.update(
                    record.id().or_empty(),
                    &py::row(vec![("recovery_turn_status", Value::from("inProgress"))]),
                    Some(now),
                    None,
                    0,
                )?;
            }
        } else if state == Some(RecordState::TurnStarted) {
            self.transition(row, "turn_completed", None, None, None, with_status(status))?;
        } else {
            // A start nobody kept is not now: the wait would begin again with every look.
            let since = if record.timestamp(Timestamp::TurnStarted).is_set() {
                started
            } else {
                anchor
            };
            let completed = seen.as_ref().timestamp(Timestamp::Completed);
            let Some(completed) = completed.or(since) else {
                return unreadable(self);
            };
            if now < completed + self.options.settle_seconds {
                return Ok(());
            }
            let progress = seen.progress();
            match status_word.unwrap_or_default() {
                "completed" if progress => self.transition(
                    row,
                    "recovered",
                    Some("progress_observed"),
                    None,
                    None,
                    with_status(status),
                )?,
                "completed" => self.transition(
                    row,
                    "completed_no_progress",
                    Some("no_progress_observed"),
                    None,
                    None,
                    with_status(status),
                )?,
                // A recovery turn that ran and then failed is not a failed recovery (the next usage limit).
                "failed" if progress => self.transition(
                    row,
                    "recovered",
                    Some("progress_then_turn_failed"),
                    None,
                    None,
                    with_status(status),
                )?,
                "failed" => self.transition(
                    row,
                    "recovery_turn_failed",
                    Some("turn_failed"),
                    None,
                    None,
                    with_status(status),
                )?,
                "interrupted" => self.transition(
                    row,
                    "stopped_by_user",
                    Some("turn_interrupted"),
                    None,
                    None,
                    with_status(status),
                )?,
                _ => {}
            }
        }
        Ok(())
    }

    /// `_cut_off(row, seen)`: whether a recovery turn whose row still says inProgress can no longer finish.
    fn cut_off(&self, row: &Row, seen: &TurnObservation) -> Res<bool> {
        if seen.followed() {
            return Ok(true);
        }
        if !columns(row).timestamp(Timestamp::TurnStarted).is_set() {
            return Ok(false);
        }
        let Ok(status) = self.store.watcher_status() else {
            return Ok(false);
        };
        let booted = status.map_or(Value::Null, |status| get(&status, "booted_at").clone());
        Ok(ended_by_boot(get(row, "turn_started_at"), &booted)?)
    }

    /// `observe_all()`: every record following its recovery turn, each one's failure its own.
    pub fn observe_all(&mut self) -> Res<()> {
        let mut rows = self.records_of(&[RecordState::TurnCompleted, RecordState::TurnStarted])?;
        self.source
            .recorded_turns(&mut rows.iter().map(|rec| rec.row()));
        self.in_turn(&mut rows, |rec| rec.thread());
        for rec in rows {
            if crate::caught::guarded(|| self.observe(rec.row())).is_err() {
                self.log(Some(rec.thread()), "outcome_check_unavailable", Value::Null);
            }
        }
        Ok(())
    }

    // --------------------------------------------------------------- attempt
    /// A reset later than the record's own that a reading of an exhausted limit names, to be written into the record as
    /// it is read (standard A12, FLOW-6). Where one exhausted window names no reset the reading as a whole names none, but
    /// nothing comes back before the latest that another does, even when this is the first known reset.
    pub(crate) fn later_reset(&self, row: &Row, limits: &Value) -> Res<Row> {
        // A reset is written as it was read, so each is compared and kept whole. Null, zero and "" name none.
        let known = get(row, "reset_at");
        if available(field(limits, "available")?) != Some(false)
            || columns(row).category_text().as_str() != Some(USAGE_LIMIT)
        {
            return Ok(Row::new());
        }
        let mut latest = known;
        let whole = field(limits, "reset_at")?;
        if truthy(whole) {
            latest = if truthy(known) {
                pyval::max(&[known, whole])?
            } else {
                whole
            };
        } else if let Value::Object(limits) = limits
            && let Value::Array(windows) = get(limits, "windows")
        {
            for window in windows {
                let reset = field(window, "reset_at")?;
                if truthy(reset) && !pyval::less(field(window, "used_percent")?, &Value::from(100))?
                {
                    latest = if truthy(latest) {
                        pyval::max(&[latest, reset])?
                    } else {
                        reset
                    };
                }
            }
        }
        Ok(if pyval::eq(latest, known) {
            Row::new()
        } else {
            py::row(vec![("reset_at", latest.clone())])
        })
    }

    /// `_usage_wait(row, limits, now)`: wait for usage, and give up on a limit that is never going to lift.
    ///
    /// What the deadline counts, in both its forms: time outside quiet hours alone (FLOW-3) - nothing is read or sent
    /// in them, so they are no sign that a limit stays.
    /// - With no reset known: the time between two probes that both said "unavailable, no reset known", capped per
    ///   interval, up to a week (`usage_never_available_seconds`).
    /// - With a reset known: the time since that reset, up to a day (`usage_after_reset_seconds`). The reset is the
    ///   newest Codex has reported ([`later_reset`](Engine::later_reset)), whether or not the readings after it name one.
    pub(crate) fn usage_wait(&mut self, row: &Row, limits: &Value, now: f64) -> Res<()> {
        let unavailable = available(field(limits, "available")?) == Some(false);
        let probe_reset = field(limits, "reset_at")?;
        let later = self.later_reset(row, limits)?;
        let candidates: Vec<&Value> = [get(row, "reset_at"), probe_reset, get(&later, "reset_at")]
            .into_iter()
            .filter(|value| truthy(value))
            .collect();
        let reset = if candidates.is_empty() {
            None
        } else {
            Some(pyval::max(&candidates)?.clone())
        };
        let record = columns(row);
        let probed = record.timestamp(Timestamp::UsageProbe);
        let poll = self.options.conservative_poll_seconds;
        let mut extra;
        if unavailable && reset.is_none() {
            let mut gap = 0.0;
            if probed.is_set() {
                let probed = probed.arithmetic().ok_or(WRONG_KIND)?;
                gap = self.open_seconds(probed, now, 1.5 * poll)?;
            }
            let waited = record.usage_unavailable_seconds().arithmetic();
            let total = waited.ok_or(WRONG_KIND)? + gap;
            if total >= self.options.usage_never_available_seconds {
                return self.transition(
                    row,
                    "terminal_failure",
                    Some("usage_never_available"),
                    None,
                    None,
                    py::row(vec![
                        ("usage_unavailable_seconds", Value::Float(total)),
                        ("usage_probe_at", Value::Null),
                    ]),
                );
            }
            extra = py::row(vec![
                ("usage_unavailable_seconds", Value::Float(total)),
                ("usage_probe_at", Value::Float(now)),
            ]);
        } else {
            extra = if probed.is_set() {
                py::row(vec![("usage_probe_at", Value::Null)])
            } else {
                Row::new()
            };
            let day = self.options.usage_after_reset_seconds;
            if unavailable
                && let Some(reset) = &reset
                && now >= py::num(reset)? + day
                && self.open_seconds(py::num(reset)?, now, day)? >= day
            {
                return self.transition(
                    row,
                    "terminal_failure",
                    Some("usage_not_restored_after_reset"),
                    None,
                    None,
                    extra,
                );
            }
            extra.extend(later);
        }
        let wait = if truthy(probe_reset) {
            60.0_f64.max(py::num(probe_reset)? + self.options.reset_grace_seconds - now)
        } else {
            poll
        };
        // v0.6.26: and a read that said neither says which way it broke, where the helper's last answer names it.
        let reason = if unavailable {
            "usage_unavailable".to_owned()
        } else {
            usage_reason(limits, &self.backend.protocol_results())
        };
        self.transition(
            row,
            "waiting_for_usage",
            Some(&reason),
            Some(wait),
            None,
            extra,
        )
    }
}
