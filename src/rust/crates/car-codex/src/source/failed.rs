//! Failures and what a notice names: latest_failures, passed-over turns, identity, task facts, progress, reset hints.

use super::*;
use rollout::Ended;

mod identity;

impl LocalSource {
    /// `latest_failures(since, needs_you, admissible, shapes)`: every conversation's latest turn that failed since
    /// `since` and that this product would recover (`detect`). `needs_you` (v0.6.11) adds those of these categories,
    /// normalized the same way with the id `detect` would give, but never through it: none can become a record
    /// (A14).
    ///
    /// v0.6.14, only while the plug wants P17: `admissible` adds, marked so, those it may take up, and `shapes` gives
    /// each entry its error's shape - never a word of a message; each through the same check of its conversation
    /// (A15).
    pub fn latest_failures(
        &self,
        since: &Value,
        needs_you: &BTreeSet<String>,
        admissible: bool,
        shapes: bool,
    ) -> Result<Vec<Map>> {
        let found = self.latest_failures_typed(since, needs_you, admissible, shapes)?;
        Ok(maps(found, Failure::to_map))
    }

    pub fn latest_failures_typed(
        &self,
        since: &Value,
        needs_you: &BTreeSet<String>,
        admissible: bool,
        shapes: bool,
    ) -> Result<Vec<Failure>> {
        if !epoch(since)? {
            return Err(Error::source("Invalid detection start timestamp"));
        }
        let rows = self.with_db("history", About::Detection, |connection| {
            Ok(sql::query(
                connection,
                "SELECT t.thread_id,t.turn_id,t.status,t.started_at,t.completed_at,\
                 t.rollout_ordinal,t.error_json FROM thread_turns t \
                 WHERE t.status='failed' AND t.completed_at>=? \
                 AND NOT EXISTS (SELECT 1 FROM thread_turns n \
                 WHERE n.thread_id=t.thread_id AND n.rollout_ordinal>t.rollout_ordinal)",
                &[number_param(since)],
            )?)
        })?;
        let mut result = Vec::new();
        let mut candidates = batch::Candidates::new(&rows);
        for (position, row) in rows.iter().enumerate() {
            // A turn recorded under another id is read as its conversation's (`owner`); no owner, no failure.
            let held = TurnRow::of_row(row);
            let judged = |held: &TurnRow| Failure::judge(held, needs_you, admissible, shapes);
            let (owner, why, index) = if judged(&held)?.is_some() {
                candidates.owner(self, position, row.get("turn_id").text())?
            } else {
                (None, None, 0)
            };
            if let Some(owner) = owner
                && why.is_none()
            {
                let placed = held.placed(Value::from(owner.as_str()), index);
                if let Some(found) = judged(&placed)? {
                    if let Some(turn) = row.get("turn_id").text() {
                        self.accepted(&owner, turn);
                    }
                    result.push(found);
                }
            }
        }
        Ok(result)
    }

    /// `passed_over(since, before, every_status, known, newest, deadline)`: what `latest_failures` does not bring, and
    /// why (v0.6.16-beta.3, issue #27). "passed": each failed turn completed at `before` or later - or, with
    /// `every_status` (the Diagnostics check), every conversation's latest turn - whose turn id is not in `known`,
    /// with the reason (`domain/skips.py`) it stops at, in the order `latest_failures` decides: a later turn (A17),
    /// before `since` (A16), its conversation (A15, `owner`), its kind (A13); None where it would be brought, or is no
    /// failure. "seen": how many failed latest turns from `since` on the read held. Lifecycle columns, ids and kind
    /// words only. With `newest` (every_status only) the most recent that many conversations, "more" saying how many
    /// are left out; past `deadline` (`rollout::monotonic`) nothing more is explained, "unchecked" saying how many were
    /// not.
    pub fn passed_over(
        &self,
        since: &Value,
        before: &Value,
        every_status: bool,
        known: &BTreeSet<String>,
        newest: Option<usize>,
        deadline: Option<f64>,
    ) -> Result<Map> {
        let found = self.passed_over_typed(since, before, every_status, known, newest, deadline)?;
        Ok(found.to_map())
    }

    pub fn passed_over_typed(
        &self,
        since: &Value,
        before: &Value,
        every_status: bool,
        known: &BTreeSet<String>,
        newest: Option<usize>,
        deadline: Option<f64>,
    ) -> Result<PassedOver> {
        self.passed_over_with(
            since,
            before,
            every_status,
            known,
            newest,
            deadline,
            Scan::Plain,
        )
    }

    /// b2fix (beta.2 review): `passed_over(since, before, known=known)` for a look that comes back every minute (NU5's
    /// unknown labels): each failed turn's owner is looked up once and remembered ([`Owners`]), so a second look over
    /// the same day reads the turns again but scans the threads table only for the turns it has not seen.
    pub fn passed_over_remembered(
        &self,
        since: &Value,
        before: &Value,
        known: &BTreeSet<String>,
    ) -> Result<Map> {
        Ok(self
            .passed_over_remembered_typed(since, before, known)?
            .to_map())
    }

    pub fn passed_over_remembered_typed(
        &self,
        since: &Value,
        before: &Value,
        known: &BTreeSet<String>,
    ) -> Result<PassedOver> {
        self.passed_over_with(since, before, false, known, None, None, Scan::Remember)
    }

    /// How many owners `passed_over_remembered` has looked up (not found remembered) in this reader's life.
    pub fn owners_looked_up(&self) -> usize {
        self.owners
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .looked_up
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn passed_over_with(
        &self,
        since: &Value,
        before: &Value,
        every_status: bool,
        known: &BTreeSet<String>,
        newest: Option<usize>,
        deadline: Option<f64>,
        scan: Scan,
    ) -> Result<PassedOver> {
        if !epoch(since)? || !epoch(before)? {
            return Err(Error::source("Invalid detection start timestamp"));
        }
        let newest = newest.filter(|each| *each != 0);
        let rows = self.scan("history", |connection| {
            let ending = if newest.is_some() {
                " AND NOT EXISTS (SELECT 1 FROM thread_turns n WHERE n.thread_id=t.thread_id AND n.rollout_ordinal\
                 >t.rollout_ordinal) ORDER BY coalesce(t.completed_at,t.started_at) DESC"
            } else {
                ""
            };
            Ok(sql::query(
                connection,
                &format!(
                    "SELECT t.thread_id,t.turn_id,t.status,t.started_at,t.completed_at,t.rollout_ordinal,t.error_json,\
                     EXISTS (SELECT 1 FROM thread_turns n WHERE n.thread_id=t.thread_id \
                     AND n.rollout_ordinal>t.rollout_ordinal) AS later FROM thread_turns t \
                     WHERE (t.status='failed' OR ?) AND coalesce(t.completed_at,t.started_at)>=?{ending}"
                ),
                &[Param::Int(i64::from(every_status)), number_param(before)],
            )?)
        })?;
        let total = rows.len();
        let kept = newest.unwrap_or(total);
        let more = total.saturating_sub(kept);
        let rows = &rows[..kept.min(total)];
        let (mut seen, mut found, mut unchecked) = (0i64, Vec::new(), 0i64);
        // Every look comes back to each failure nobody has settled: their conversations are read together, not each on
        // two connections of its own.
        let mut candidates = batch::Candidates::new(rows);
        for (position, row) in rows.iter().enumerate() {
            if let Some(limit) = deadline
                && rollout::monotonic() > limit
            {
                unchecked += 1;
                continue;
            }
            let failed = row.get("status").text() == Some("failed");
            let when = row.value("completed_at");
            let later = row.get("later").truthy();
            let inside = epoch(&when)? && pyval::less_or_equal(since, &when)?;
            seen += i64::from(failed && inside && !later);
            let turn = row.get("turn_id");
            if (every_status && later) || turn.text().is_some_and(|word| known.contains(word)) {
                continue;
            }
            let held = TurnRow::of_row(row);
            let category = if failed {
                held.read()?.and_then(|found| found.category)
            } else {
                None
            };
            let mut change = HistoryChange::None;
            let recorded = row.value("thread_id");
            // None where the conversation was not looked for, or not found.
            let (owner, why, index): Owned = if later {
                (None, Some(Why::new(skips_newer(), None)), 0)
            } else if failed && !inside {
                (None, Some(Why::new(skips_before(), None)), 0)
            } else {
                let turn = turn.text();
                let (owned, observed) =
                    self.owner_for(row.get("thread_id").text(), turn, scan, |check| {
                        candidates.inspect(self, position, turn, check)
                    })?;
                change = observed;
                owned
            };
            let mut why = why;
            if why.is_none() && failed {
                let owner = owner.as_deref().map_or(Value::Null, Value::from);
                if Failure::recoverable(&held.placed(owner, index))?.is_none() {
                    why = Some(Why::new(
                        skips_not_recovered(),
                        Some(skips::kind(&category.map_or(Value::Null, Value::from))),
                    ));
                }
            }
            let elsewhere = owner
                .as_deref()
                .is_some_and(|owner| !pyval::is(&recorded, owner));
            let mut entry = Passed {
                thread: match owner.as_deref().filter(|owner| !owner.is_empty()) {
                    Some(owner) => Value::from(owner),
                    None => recorded.clone(),
                },
                turn: row.value("turn_id"),
                turns: elsewhere.then_some(recorded),
                status: Status::stored(&row.value("status"))?,
                category,
                completed: if epoch(&when)? {
                    Number::decode(&when)
                } else {
                    None
                },
                why,
                changed: None,
            };
            if scan == Scan::Check && category.is_some_and(failures::is_recoverable) {
                self.mark_change(&mut entry, change);
            }
            found.push(entry);
        }
        Ok(PassedOver {
            seen,
            passed: found,
            more,
            unchecked,
        })
    }

    /// `progress(thread_id, after_ordinal)`: content-free evidence that something happened after a given turn:
    /// whether a later turn exists, one completed, and a completed one recorded a final agent item - lifecycle
    /// columns only.
    pub fn progress(&self, thread_id: &str, after_ordinal: &Value) -> Result<Map> {
        self.progress_after(thread_id, after_ordinal, None)
    }

    /// [`Self::progress`] with the id of the turn that ordinal belongs to.
    pub fn progress_after(
        &self,
        thread_id: &str,
        after_ordinal: &Value,
        after_turn: Option<&str>,
    ) -> Result<Map> {
        Ok(self
            .progress_typed(thread_id, after_ordinal, after_turn)?
            .to_map())
    }

    pub fn progress_typed(
        &self,
        thread_id: &str,
        after_ordinal: &Value,
        after_turn: Option<&str>,
    ) -> Result<Progress> {
        if !is_uuid(thread_id) || !pyval::is_int(after_ordinal) {
            return Ok(Progress::default());
        }
        let outcome = (|| -> Result<(Vec<Row>, bool)> {
            let chain = self.ids(thread_id)?;
            let (condition, parameters) = Self::after(&chain, after_ordinal, "")?;
            self.with_db(
                "history",
                About::After(&chain, after_turn, after_ordinal),
                |connection| {
                    let columns = sql::columns(connection, "thread_turns")?;
                    let last = columns.iter().any(|each| each == "final_agent_item_id");
                    let rows = sql::query(
                        connection,
                        &format!(
                            "SELECT status, completed_at{} FROM thread_turns WHERE {condition}",
                            if last { ", final_agent_item_id" } else { "" }
                        ),
                        &parameters,
                    )?;
                    Ok((rows, last))
                },
            )
        })();
        let (rows, last) = match outcome {
            Err(error) if self.history_fallback() => {
                return Err(error);
            }
            other => match unless_unread(other)? {
                Some(pair) => pair,
                None => return Ok(Progress::default()),
            },
        };
        let mut result = Progress {
            later_turn: !rows.is_empty(),
            ..Progress::default()
        };
        for row in &rows {
            if row.get("status").text() == Some("completed")
                && *row.get("completed_at") != Cell::Null
            {
                result.later_completed = true;
                result.assistant_reply |= last && row.get("final_agent_item_id").truthy();
            }
        }
        Ok(result)
    }

    /// `reset_hint(thread_id, turn_id)`: when the usage limit a turn failed on says it resets, from the file its turn
    /// was written to.
    pub fn reset_hint(&self, thread_id: &str, turn_id: &str) -> Result<Map> {
        Ok(self.reset_hint_typed(thread_id, turn_id)?.to_map())
    }

    pub fn reset_hint_typed(&self, thread_id: &str, turn_id: &str) -> Result<ResetHint> {
        self.hint(thread_id, turn_id, Ended::UsageLimit)
    }

    /// v0.6.27 beta (seat nu-a, NU6): `failure_snapshot(thread_id, turn_id)`: the rate-limit snapshot Codex wrote
    /// before a failed turn whose error tag this version does not know, as the reset hint reads one
    /// (`rollout::failure_scan`, `payload::choose_reset`) - what may corroborate it as a usage limit
    /// (`failures::snapshot_spent`, `snapshot_high`). The unknown hint for anything else: a turn not failed, one
    /// classified (a usage limit's own hint is `reset_hint`), a file not readable.
    pub fn failure_snapshot(&self, thread_id: &str, turn_id: &str) -> Result<Map> {
        Ok(self.failure_snapshot_typed(thread_id, turn_id)?.to_map())
    }

    pub fn failure_snapshot_typed(&self, thread_id: &str, turn_id: &str) -> Result<ResetHint> {
        self.hint(thread_id, turn_id, Ended::AnyError)
    }

    /// The reset hint of a usage limit (v0.6.26's `reset_hint`) or of an unknown failure (`Ended::AnyError`, NU6), read
    /// the same way from the file its turn was written to.
    fn hint(&self, thread_id: &str, turn_id: &str, ended: Ended) -> Result<ResetHint> {
        let unknown_tag = matches!(ended, Ended::AnyError);
        if !is_uuid(thread_id) || !is_uuid(turn_id) {
            return Ok(ResetHint::unknown());
        }
        let (path, chain, _) = self.chain(thread_id, false, None)?;
        let Some(path) = path else {
            return Ok(ResetHint::unknown());
        };
        let (row, bounded) = self.with_db("history", About::Chain(&chain), |connection| {
            let mut parameters = texts(&chain);
            parameters.push(Param::Text(turn_id));
            // v0.6.27 beta (NU12a): the byte bound is only a hint's - a history without that column is as supported as
            // one with it, and its turns have no bound: `NULL`, as a turn whose column holds none, so the hint is none.
            let bounded = sql::columns(connection, "thread_turns")?
                .iter()
                .any(|each| each == END_OFFSET);
            let bound = if bounded {
                END_OFFSET
            } else {
                "NULL AS rollout_end_byte_offset"
            };
            Ok((
                sql::first(
                    connection,
                    &format!(
                        "SELECT thread_id,turn_id,status,started_at,completed_at,\
                         rollout_ordinal,error_json,{bound} \
                         FROM thread_turns WHERE {} AND turn_id=?",
                        of(&chain, "thread_id")
                    ),
                    &parameters,
                )?,
                bounded,
            ))
        })?;
        let eligible = match &row {
            Some(row) => {
                let turn = TurnRow::of_row(row).under(Value::from(thread_id));
                if unknown_tag {
                    Failure::of_kinds(&turn, &[failures::UNKNOWN])?
                } else {
                    Failure::recoverable(&turn)?
                }
            }
            None => None,
        };
        // A reset timestamp only means anything for a usage limit - read from the file its turn was written to.
        let last = chain.last().cloned().unwrap_or_default();
        let files: Vec<(String, String)> = if chain.len() > 1 {
            rollout::earlier(self.os(), &self.home, thread_id, &last)
        } else {
            Vec::new()
        };
        let held = match &row {
            Some(row) if row.get("thread_id").text() == Some(last.as_str()) => Some(path.clone()),
            Some(row) => row
                .get("thread_id")
                .text()
                .and_then(|id| files.iter().rev().find(|(other, _)| other == id))
                .map(|(_, file)| file.clone()),
            None => None,
        };
        let wanted = if unknown_tag {
            failures::UNKNOWN
        } else {
            failures::USAGE_LIMIT
        };
        let usage = eligible.is_some_and(|found| found.turn.category == Some(wanted));
        let (Some(row), Some(held), true) = (&row, held, usage) else {
            return Ok(ResetHint::unknown());
        };
        // F5 (AUDIT-v0628): a rate-limit snapshot no reset time can be read from (a 400-digit `resets_at`) is no hint
        // - v0.6.26 let its OverflowError out of the call, so the one conversation's hint ended the tick's read.
        // Seat nufix2 (REVIEW-nu11 NU11R-2): NU6's snapshot DECIDES whether an unknown failure is taken up (car-engine
        // detect.rs `corroborated`), so where the history has no byte-bound column at all it is read up to the end of the
        // line holding the turn's own task_complete, found in the file (`rollout::turn_end`) - the bytes the column would
        // name - and NU6 decides from what it would decide from with the column. The usage-limit reset hint keeps design
        // 2.3's "None without the column" (the policy then reads the usage or polls).
        let end = if unknown_tag && !bounded {
            rollout::turn_end(&held, turn_id).map_or(Value::Null, |end| {
                i64::try_from(end).map_or(Value::Null, Value::from)
            })
        } else {
            row.value("rollout_end_byte_offset")
        };
        let completed = row.value("completed_at");
        Ok(rollout::snapshot(&held, &end, turn_id, &completed, ended)
            .unwrap_or_else(|_| ResetHint::unknown()))
    }
}
