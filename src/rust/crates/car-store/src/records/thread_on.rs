//! Only the last transition for this exact wait can explain its cancellation.
//! Old writers use zero flags. Missing evidence is a final stop.
use super::*;
use crate::value::number;

pub(crate) const SWITCH_OFF: i64 = 1 << 16;

fn clear(row: &Row) -> bool {
    [
        "submitted_at",
        "queue_id",
        "withdraw_reason",
        "withdrawn_at",
        "recovery_turn_id",
        "turn_started_at",
        "resumed_at",
        "history_hidden_at",
    ]
    .iter()
    .all(|name| matches!(get(row, name), Null))
        && [
            "withdraw_deleted",
            "user_joined",
            "after_user_work",
            "legacy",
        ]
        .iter()
        .all(|name| get(row, name) == &Bool(false))
}

pub(crate) fn unsent_wait(row: &Row) -> bool {
    text_of(row, "state")
        .and_then(RecordState::parse)
        .is_some_and(RecordState::is_waiting)
        && get(row, "cancel_requested") == &Bool(false)
        && clear(row)
}

pub(crate) fn forget_switch(db: &Connection, row: &Row) -> Result<()> {
    execute(
        db,
        "UPDATE events SET flags=0 WHERE interruption_id=? AND code='cancel' AND flags=?",
        &[get(row, "interruption_id").clone(), int(SWITCH_OFF)],
    )?;
    Ok(())
}

impl Store {
    /// Read the cancellation's sequence number before asking for a schedule. Wall time
    /// alone cannot distinguish two cancellations made on the same clock tick.
    pub fn switch_cancel(&self, found: &Row, home: &str, folder: &str) -> Result<Option<i64>> {
        self.read(|db| {
            let Some(id) = text_of(found, "interruption_id") else {
                return Ok(None);
            };
            let Some(row) = self.row(db, id)? else {
                return Ok(None);
            };
            self.switch_event(db, &row, found, home, folder, self.now(None)?)
        })
    }

    fn switch_event(
        &self,
        db: &Connection,
        row: &Row,
        found: &Row,
        home: &str,
        folder: &str,
        now: f64,
    ) -> Result<Option<i64>> {
        if text_of(row, "state") != Some("cancelled")
            || text_of(row, "last_error") != Some("user_cancelled")
            || get(row, "cancel_requested") != &Bool(true)
            || !clear(row)
            || text_of(row, "home_key") != Some(home)
            || [
                "thread_id",
                "turn_id",
                "ordinal",
                "category",
                "interruption_id",
            ]
            .iter()
            .any(|name| get(row, name) != get(found, name))
            || ["completed_at", "started_at"].iter().any(|name| {
                let (a, b) = (get(row, name), get(found, name));
                a != b && !matches!((number(a), number(b)), (Some(x), Some(y)) if x == y)
            })
        {
            return Ok(None);
        }
        let key = get(row, "interruption_id");
        // A pending usage check or a rescan can report that the record already
        // changed. Neither report is a new cancellation.
        let Some(event) = first(
            db,
            "SELECT e.event_id,e.from_state FROM events e JOIN interruptions i USING(interruption_id)
             WHERE e.event_id=(SELECT max(event_id) FROM events WHERE interruption_id=?
                  AND (code NOT IN ('usage_checked','rescan_changed')
                       OR from_state IS NOT 'cancelled' OR to_state IS NOT 'cancelled'))
             AND e.code='cancel' AND e.flags=? AND e.to_state='cancelled' AND e.reason='user_cancelled'
             AND e.at=i.outcome_at AND e.at=i.next_retry_at AND e.chain_origin_id=i.chain_origin_id",
            &[key.clone(), int(SWITCH_OFF)],
        )? else {
            return Ok(None);
        };
        let Int(sequence) = &event[0] else {
            return Ok(None);
        };
        if !text(&event[1])
            .and_then(RecordState::parse)
            .is_some_and(RecordState::is_waiting)
        {
            return Ok(None);
        }
        let thread = get(row, "thread_id");
        let turn = get(row, "turn_id");
        let id = car_machine::domain::ids::interruption_id(
            thread,
            turn,
            get(row, "completed_at"),
            get(row, "ordinal"),
            &string(home),
        );
        if id.as_deref().ok() != text(key) {
            return Ok(None);
        }
        let owner = self.record_owner(db, row)?;
        let expected = if home.is_empty() { folder } else { home };
        if owner.as_deref().is_some_and(|known| known != expected)
            || (home.is_empty() && !folder.is_empty() && owner.is_none())
        {
            return Ok(None);
        }
        // Never choose between twins, or race another wait or an unsettled submission.
        for other in self.records(
            db,
            " WHERE thread_id=? AND interruption_id<>?",
            &[thread.clone(), key.clone()],
        )? {
            let state = text_of(&other, "state").and_then(RecordState::parse);
            if get(&other, "turn_id") == turn
                || !state.is_some_and(RecordState::is_terminal)
                || crate::actions::followed(&other, now)?
            {
                return Ok(None);
            }
        }
        Ok(sequence.as_i64())
    }

    /// Take up only the cancellation seen at detection. Keep the chain, its clocks,
    /// attempts, counters and any explicit postponement. No generic terminal transition.
    pub fn resume_wait(
        &self,
        found: &Row,
        now: f64,
        options: &Register,
        seen: i64,
        armed: f64,
    ) -> Result<bool> {
        validate::detection(found, now)?;
        let Some(id) = text_of(found, "interruption_id") else {
            return Ok(false);
        };
        let Some(home) = text(&options.home_key) else {
            return Ok(false);
        };
        let Some(next) = options
            .next_retry_at
            .filter(|at| at.is_finite() && *at >= now)
        else {
            return Ok(false);
        };
        if !RecordState::parse(&options.state).is_some_and(RecordState::is_waiting) {
            return Ok(false);
        }
        self.transaction(|db| {
            let session = crate::session::read_settings_facts(db)?;
            if !session.enabled || number(&session.armed_at) != Some(armed) {
                return Ok(false);
            }
            let Some(mut row) = self.row(db, id)? else {
                return Ok(false);
            };
            if self.switch_event(db, &row, found, home, &options.folder, now)? != Some(seen)
                || first(
                    db,
                    "SELECT 1 FROM threads WHERE thread_id=? AND enabled=1",
                    &[get(&row, "thread_id").clone()],
                )?
                .is_none()
            {
                return Ok(false);
            }
            let parent = self.find_parent(
                db,
                get(&row, "thread_id"),
                get(&row, "turn_id"),
                options.owner_id.as_deref(),
                Some(&options.home_key),
            )?;
            if parent
                .as_ref()
                .map(|p| get(p, "interruption_id"))
                .unwrap_or(&Null)
                != get(&row, "parent_interruption_id")
                || birth_stop(
                    parent.as_ref(),
                    &options.failed_turn_progress,
                    options.limits.as_ref(),
                    is_usage(&row),
                    now,
                    &options.legacy_carry,
                )
                .is_some()
            {
                return Ok(false);
            }
            let changes = [
                ("state", string(&options.state)),
                ("next_retry_at", Float(next)),
                ("reset_at", get(found, "reset_at").clone()),
                ("limit_type", get(found, "limit_type").clone()),
                ("uncertain", get(found, "uncertain").clone()),
                ("cancel_requested", Bool(false)),
                ("last_error", Null),
                ("outcome_at", Null),
                ("hold", options.hold.clone()),
                ("task_print", options.task_print.clone()),
                ("context_tokens", options.context_tokens.clone()),
                ("gate_eval", Null),
                ("gate_eval_at", Null),
                ("usage_probe_at", Null),
                ("objection_at", Null),
                ("objection_until", Null),
            ];
            for (name, value) in &changes {
                set(&mut row, name, value.clone());
            }
            Self::registration_hold(db, &mut row)?;
            validate::check_record(&row)?;
            let assignments = changes
                .iter()
                .map(|(name, _)| format!("{name}=?"))
                .collect::<Vec<_>>()
                .join(",");
            let mut args = changes
                .iter()
                .map(|(name, _)| get(&row, name).clone())
                .collect::<Vec<_>>();
            args.push(string(id));
            execute(
                db,
                &format!("UPDATE interruptions SET {assignments} WHERE interruption_id=?"),
                &args,
            )?;
            event(
                db,
                now,
                "state",
                Event {
                    record: Some(&row),
                    from_state: Some("cancelled"),
                    to_state: Some(&options.state),
                    ..Event::default()
                },
            )?;
            Ok(true)
        })
    }
}
