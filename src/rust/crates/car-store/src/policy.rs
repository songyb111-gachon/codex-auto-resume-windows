//! The switches the state holds: recovery on or off, and per conversation; the tiers and holds of schema 4
//! (store/policy.py).

use car_machine::domain::session::SessionSettings;
use car_machine::json::Str;
use car_machine::json::Value;
use car_machine::lax::Decode;
use rusqlite::Connection;

use crate::errors::{Error, Result};
use crate::journal::{Event, event};
use crate::machine::vocab::{EXHAUSTED, HOLDS, TERMINAL, WAITING};
use crate::machine::{has, hold_for_tier, ids};
use crate::session::{SettingsFacts, Store, read_session, read_settings};
use crate::validate::{flag, now as check_now, uuid_text, validated_tier};
use crate::value::{Row, execute, first, get, int, marks, string, text_of, tuples, words};

/// `_thread_enabled(connection, thread_id)`: a conversation with no row of its own is on.
pub(crate) fn thread_enabled(connection: &Connection, thread_id: &str) -> Result<bool> {
    match first(
        connection,
        "SELECT enabled FROM threads WHERE thread_id=?",
        &[string(thread_id)],
    )? {
        None => Ok(true),
        Some(row) => flag(&row[0], "thread enabled"),
    }
}

fn thread_tier(connection: &Connection, thread_id: &str) -> Result<Value> {
    match first(
        connection,
        "SELECT tier FROM threads WHERE thread_id=?",
        &[string(thread_id)],
    )? {
        None => Ok(Value::Null),
        Some(row) => {
            validated_tier(&row[0])?;
            Ok(row[0].clone())
        }
    }
}

/// A session switch at a row boundary, before the caller chooses its reading rule.
#[derive(Clone, Copy, Debug)]
pub enum SessionSwitch {
    Enabled,
    ObserveOnly,
}

impl SessionSwitch {
    fn name(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::ObserveOnly => "observe_only",
        }
    }

    /// Permission gates require a boolean, even if another cell compares equal to one.
    pub fn literal_true(self, row: &Row) -> bool {
        matches!(get(row, self.name()), Value::Bool(true))
    }

    /// Store readers that accept nonempty values also distinguish empty BLOBs.
    pub fn coerced(self, row: &Row) -> bool {
        row.get(self.name()).is_some_and(crate::value::truthy)
    }

    pub(crate) fn stored(self, row: &Row) -> Result<bool> {
        let name = self.name();
        match row.get(name) {
            None if matches!(self, Self::ObserveOnly) => Ok(false),
            cell => flag(cell.unwrap_or(&car_machine::json::NULL), name),
        }
    }
}

impl From<SessionSettings> for SettingsFacts {
    fn from(session: SessionSettings) -> Self {
        Self {
            enabled: session.enabled(),
            armed_at: session.armed_at().encode(),
            poll_seconds: session.poll_seconds(),
            observe_only: session.observe_only(),
        }
    }
}

impl SettingsFacts {
    pub fn into_row(self) -> Row {
        let mut settings = Row::new();
        settings.insert(Str::lit("enabled"), self.enabled.into());
        settings.insert(Str::lit("armed_at"), self.armed_at);
        settings.insert(Str::lit("poll_seconds"), int(self.poll_seconds));
        settings.insert(Str::lit("observe_only"), self.observe_only.into());
        settings
    }
}

impl Store {
    /// Catch a restrictive tier chosen after detection but before the row existed.
    pub(crate) fn registration_hold(connection: &Connection, row: &mut Row) -> Result<()> {
        if matches!(get(row, "hold"), Value::Null) {
            let tier = thread_tier(connection, text_of(row, "thread_id").unwrap_or_default())?;
            if let Some(hold) = hold_for_tier(&tier) {
                row.insert(Str::lit("hold"), string(&hold));
            }
        }
        Ok(())
    }

    /// `settings()`: {enabled, armed_at, poll_seconds, observe_only}.
    pub fn settings(&self) -> Result<Row> {
        self.read(read_settings)
    }

    pub fn session_settings(&self) -> Result<SessionSettings> {
        self.read(read_session)
    }

    /// Serialize the last check before a watcher start with Pause. Observe only still needs its watcher.
    pub fn start_if_enabled<T>(&self, start: impl FnOnce() -> T) -> Result<Option<T>> {
        self.transaction(|connection| Ok(read_session(connection)?.enabled().then(start)))
    }

    /// `set_enabled(enabled, now)`: a new enable period starts at `now`.
    pub fn set_enabled(&self, enabled: bool, now: f64) -> Result<()> {
        check_now(now)?;
        if enabled && now == 0.0 {
            return Err(Error::store("Cannot arm with zero timestamp"));
        }
        self.transaction(|connection| {
            let settings = read_session(connection)?;
            let armed_at = if enabled && !settings.enabled() {
                remember_stop(connection, "paused")?;
                Value::Float(now)
            } else {
                settings.armed_at().encode()
            };
            execute(
                connection,
                "UPDATE settings SET enabled=?, armed_at=? WHERE singleton=1",
                &[int(i64::from(enabled)), armed_at],
            )?;
            Ok(())
        })
    }

    /// `set_observe_only(observe_only)`: returns whether it changed.
    pub fn set_observe_only(&self, observe_only: bool) -> Result<bool> {
        let changed = self.transaction(|connection| {
            let before = read_session(connection)?.observe_only();
            if before != observe_only {
                if !observe_only {
                    remember_stop(connection, "observe_only")?;
                }
                execute(
                    connection,
                    "UPDATE settings SET observe_only=? WHERE singleton=1",
                    &[int(i64::from(observe_only))],
                )?;
            }
            Ok(before != observe_only)
        })?;
        if changed
            && observe_only
            && let Some(claim) = self.claimed_under.borrow_mut().as_mut()
        {
            claim.observe();
        }
        Ok(changed)
    }

    /// `thread_enabled(thread_id)`.
    pub fn thread_enabled(&self, thread_id: &str) -> Result<bool> {
        uuid_text(thread_id, "thread_id")?;
        // A steer asks again inside errand_guard. Starting another transaction
        // there would roll back the write lock that protects its last check.
        let connection = self.open_connection()?;
        if !connection.is_autocommit() {
            return thread_enabled(connection, thread_id);
        }
        self.read(|connection| thread_enabled(connection, thread_id))
    }

    /// `disabled_threads()`, sorted.
    pub fn disabled_threads(&self) -> Result<Vec<Value>> {
        let mut found = self.read(|connection| {
            Ok(tuples(
                connection,
                "SELECT thread_id FROM threads WHERE enabled=0",
                &[],
            )?)
        })?;
        Ok(sorted_set(
            found.drain(..).map(|mut row| row.remove(0)).collect(),
        ))
    }

    /// `set_thread_enabled(thread_id, enabled, actor=..., at=...)`.
    pub fn set_thread_enabled(
        &self,
        thread_id: &str,
        enabled: bool,
        actor: &str,
        at: Option<f64>,
    ) -> Result<()> {
        uuid_text(thread_id, "thread_id")?;
        self.transaction(|connection| self.write_switch(connection, thread_id, enabled, actor, at))
    }

    fn write_switch(
        &self,
        connection: &Connection,
        thread_id: &str,
        enabled: bool,
        actor: &str,
        at: Option<f64>,
    ) -> Result<()> {
        let before = thread_enabled(connection, thread_id)?;
        execute(
            connection,
            "INSERT INTO threads (thread_id, enabled) VALUES (?,?) ON CONFLICT(thread_id) DO UPDATE SET enabled=excluded.enabled",
            &[string(thread_id), int(i64::from(enabled))],
        )?;
        if enabled && !before {
            event(
                connection,
                self.now(at)?,
                "thread_enabled",
                Event {
                    actor,
                    ..Event::default()
                },
            )?;
        }
        Ok(())
    }

    /// Recheck the click under the same write reservation as the switch.
    pub fn set_bound_enabled(
        &self,
        key: &str,
        thread_id: &str,
        enabled: bool,
        actor: &str,
    ) -> Result<Option<Row>> {
        uuid_text(thread_id, "thread_id")?;
        self.transaction(|connection| {
            let Some(row) = self.row(connection, key)? else {
                return Ok(None);
            };
            if text_of(&row, "thread_id") != Some(thread_id)
                || has(TERMINAL, text_of(&row, "state").unwrap_or_default())
                || (enabled && crate::value::truthy(get(&row, "cancel_requested")))
            {
                return Ok(None);
            }
            self.write_switch(connection, thread_id, enabled, actor, None)?;
            Ok(Some(row))
        })
    }

    /// `thread_tier(thread_id)`: the conversation's own tier, or None.
    pub fn thread_tier(&self, thread_id: &str) -> Result<Value> {
        uuid_text(thread_id, "thread_id")?;
        self.read(|connection| thread_tier(connection, thread_id))
    }

    /// `thread_tiers()`: every conversation with a tier of its own.
    pub fn thread_tiers(&self) -> Result<Row> {
        self.read(|connection| {
            let mut found = Row::new();
            for row in tuples(
                connection,
                "SELECT thread_id, tier FROM threads WHERE tier IS NOT NULL",
                &[],
            )? {
                validated_tier(&row[1])?;
                if let Value::Str(name) = &row[0] {
                    found.insert(name.clone(), row[1].clone());
                }
            }
            Ok(found)
        })
    }

    /// `set_thread_tier(thread_id, tier, now, actor="gui")`: returns {tier, held}.
    pub fn set_thread_tier(
        &self,
        thread_id: &str,
        tier: &Value,
        now: f64,
        actor: &str,
    ) -> Result<Row> {
        uuid_text(thread_id, "thread_id")?;
        check_now(now)?;
        validated_tier(tier)?;
        let hold = hold_for_tier(tier);
        let held = self.transaction(|connection| {
            let before = thread_tier(connection, thread_id)?;
            execute(
                connection,
                "INSERT INTO threads (thread_id, enabled, tier) VALUES (?,1,?) ON CONFLICT(thread_id) DO UPDATE SET tier=excluded.tier",
                &[string(thread_id), tier.clone()],
            )?;
            if !crate::value::py_eq(tier, &before) {
                event(connection, now, "tier_set", Event { actor, ..Event::default() })?;
            }
            let mut held = 0;
            if let Some(hold) = hold {
                // A claim or a confirmed deletion can still return to waiting, as can
                // a restored budget. Carry a newly chosen hold through that return.
                let mut waiting = words(WAITING);
                let changed = !crate::value::py_eq(tier, &before);
                if changed {
                    waiting.extend(words(EXHAUSTED));
                }
                let mut parameters = vec![string(thread_id)];
                parameters.extend(waiting.iter().cloned());
                parameters.push(Value::Bool(changed));
                let found = self.records(
                    connection,
                    &format!(
                        " WHERE thread_id=? AND hold IS NULL AND cancel_requested=0 AND
                        ((submitted_at IS NULL AND state IN ({})) OR
                        (? AND state IN ('submitting','queued','withdrawn_unconfirmed')))",
                        marks(waiting.len())
                    ),
                    &parameters,
                )?;
                for row in found {
                    execute(
                        connection,
                        "UPDATE interruptions SET hold=? WHERE interruption_id=?",
                        &[string(&hold), get(&row, "interruption_id").clone()],
                    )?;
                    let state = text_of(&row, "state");
                    event(connection, now, "held", Event {
                        record: Some(&row),
                        from_state: state,
                        to_state: state,
                        actor,
                        ..Event::default()
                    })?;
                    held += 1;
                }
            }
            Ok(held)
        })?;
        let mut answer = Row::new();
        answer.insert(Str::lit("tier"), tier.clone());
        answer.insert(Str::lit("held"), int(held));
        Ok(answer)
    }

    /// `enrol_conversation(thread_id, tier, now)`: a conversation never seen gets `tier`; whether it was new.
    pub fn enrol_conversation(&self, thread_id: &str, tier: &Value, now: f64) -> Result<bool> {
        uuid_text(thread_id, "thread_id")?;
        check_now(now)?;
        validated_tier(tier)?;
        if matches!(tier, Value::Null) {
            return Err(Error::store("A new conversation needs a tier"));
        }
        self.transaction(|connection| {
            let seen = first(
                connection,
                "SELECT 1 FROM threads WHERE thread_id=? UNION ALL SELECT 1 FROM interruptions WHERE thread_id=? LIMIT 1",
                &[string(thread_id), string(thread_id)],
            )?;
            if seen.is_some() {
                return Ok(false);
            }
            execute(
                connection,
                "INSERT INTO threads (thread_id, enabled, tier) VALUES (?,1,?)",
                &[string(thread_id), tier.clone()],
            )?;
            event(connection, now, "tier_set", Event::default())?;
            Ok(true)
        })
    }

    /// `hold_changed(interruption_id, task_print, now, actor="engine")`: the task-changed guard's hold.
    pub fn hold_changed(
        &self,
        interruption_id: &str,
        task_print: &Value,
        now: f64,
        actor: &str,
    ) -> Result<bool> {
        check_now(now)?;
        if !ids::is_digest(task_print) {
            return Err(Error::store("Invalid task_print"));
        }
        let waiting = words(WAITING);
        self.transaction(|connection| {
            let mut parameters = vec![string(interruption_id)];
            parameters.extend(waiting.iter().cloned());
            let found = self.records(
                connection,
                &format!(
                    " WHERE interruption_id=? AND hold IS NULL AND submitted_at IS NULL AND cancel_requested=0 AND task_print IS NOT NULL AND state IN ({})",
                    marks(waiting.len())
                ),
                &parameters,
            )?;
            let Some(row) = found.into_iter().next() else {
                return Ok(false);
            };
            execute(
                connection,
                "UPDATE interruptions SET hold=?, task_print=? WHERE interruption_id=?",
                &[string("workspace_changed"), task_print.clone(), string(interruption_id)],
            )?;
            let state = text_of(&row, "state");
            event(connection, now, "held", Event {
                record: Some(&row),
                from_state: state,
                to_state: state,
                actor,
                ..Event::default()
            })?;
            Ok(true)
        })
    }

    /// `hold_waiting(interruption_ids, hold, now, actor="gui")`: how many it held.
    pub fn hold_waiting(
        &self,
        interruption_ids: &[String],
        hold: &str,
        now: f64,
        actor: &str,
    ) -> Result<i64> {
        check_now(now)?;
        if !has(HOLDS, hold) {
            return Err(Error::store("Invalid hold"));
        }
        let mut keys: Vec<&String> = interruption_ids.iter().collect();
        keys.sort();
        keys.dedup();
        let waiting = words(WAITING);
        self.transaction(|connection| {
            let mut held = 0;
            for key in keys {
                let mut parameters = vec![string(key)];
                parameters.extend(waiting.iter().cloned());
                let found = self.records(
                    connection,
                    &format!(
                        " WHERE interruption_id=? AND hold IS NULL AND submitted_at IS NULL AND cancel_requested=0 AND state IN ({})",
                        marks(waiting.len())
                    ),
                    &parameters,
                )?;
                let Some(row) = found.into_iter().next() else { continue };
                execute(connection, "UPDATE interruptions SET hold=? WHERE interruption_id=?", &[string(hold), string(key)])?;
                let state = text_of(&row, "state");
                event(connection, now, "held", Event {
                    record: Some(&row),
                    from_state: state,
                    to_state: state,
                    actor,
                    ..Event::default()
                })?;
                held += 1;
            }
            Ok(held)
        })
    }
}

/// A Python `set` of values, sorted for an answer that does not depend on hashing.
pub fn sorted_set(mut values: Vec<Value>) -> Vec<Value> {
    car_machine::pyval::sort_by(&mut values, &mut |a, b| sort_key(a).cmp(&sort_key(b)));
    values.dedup_by(|a, b| crate::value::py_eq(a, b));
    values
}

fn sort_key(value: &Value) -> (u8, Vec<u8>) {
    if let Some(bytes) = crate::value::blob_bytes(value) {
        // `bytes` sort by their bytes.
        return (3, bytes);
    }
    match value {
        Value::Str(text) => (1, text.as_bytes().to_vec()),
        Value::Null => (0, Vec::new()),
        other => (2, format!("{other:?}").into_bytes()),
    }
}

// The live switch protects this interval. On release retain it against late receipts,
// including a prior failed withdrawal. Never rewrite a withdrawal being settled.
fn remember_stop(connection: &Connection, reason: &str) -> Result<()> {
    execute(
        connection,
        "UPDATE interruptions SET withdraw_reason=? WHERE state IN ('queued','submitting','submission_unknown') AND submitted_at IS NOT NULL AND (withdraw_reason IS NULL OR state='submission_unknown')",
        &[string(reason)],
    )?;
    Ok(())
}
