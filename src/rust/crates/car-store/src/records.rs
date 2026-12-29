//! Records: registering one, reading them back, and the rules a change must obey.

use car_machine::domain::newtypes::{HomeKey, InterruptionId};
use car_machine::domain::record::{Record, RecordRef};
use car_machine::domain::states::RecordState;
use car_machine::json::{
    Str,
    Value::{self, Bool, Float, Null},
};
use rusqlite::Connection;

use crate::columns::{MUTABLE, record_columns};
use crate::errors::{Error, Result};
use crate::journal::{Event, event, finite_value};
use crate::machine::ids;
use crate::machine::policy::USAGE_LIMIT;
use crate::machine::policy::gates::{Limits, birth_stop, inherited};
use crate::machine::vocab::STATES;
use crate::session::Store;
use crate::validate::{self, is_usage, validated_record};
use crate::value::{
    Row, execute, first, get, int, marks, py_eq, set, set_lit, string, text, text_of, words,
};

mod changes;
pub use changes::{RecordChanges, RecordEdit};

/// `register`'s keywords, at their defaults.
#[derive(Clone, Debug)]
pub struct Register<S = String> {
    pub state: S,
    pub next_retry_at: Option<f64>,
    pub owner_id: Option<String>,
    /// `failed_turn_progress`: None, or a bool; only `True` itself counts as progress.
    pub failed_turn_progress: Value,
    pub legacy_carry: Value,
    pub limits: Option<Limits>,
    pub hold: Value,
    pub task_print: Value,
    pub context_tokens: Value,
    pub home_key: Value,
    /// The key of the folder the default home is now, where the record is the default home's (`folders.rs`).
    pub folder: String,
}

impl Default for Register {
    fn default() -> Self {
        Self::new(RecordState::WaitingReset)
    }
}

impl Register {
    pub fn new(state: RecordState) -> Self {
        Self::with_state(state.as_str().into())
    }

    pub fn typed(state: RecordState) -> Register<RecordState> {
        Register::with_state(state)
    }
}

impl<S> Register<S> {
    fn with_state(state: S) -> Self {
        Register {
            state,
            next_retry_at: None,
            owner_id: None,
            failed_turn_progress: Null,
            legacy_carry: Null,
            limits: None,
            hold: Null,
            task_print: Null,
            context_tokens: Null,
            home_key: string(""),
            folder: String::new(),
        }
    }
}

/// `update`'s keywords besides the changes.
#[derive(Clone, Debug)]
pub struct Update {
    pub at: Option<f64>,
    pub actor: String,
    pub event: Option<String>,
    pub flags: i64,
}

impl Default for Update {
    fn default() -> Self {
        Update {
            at: None,
            actor: "engine".into(),
            event: None,
            flags: 0,
        }
    }
}

/// `failure_marks`' states (v0.6.20, standard J14).
pub const FAILED_STATES: &[&str] = &[
    RecordState::Failed.as_str(),
    RecordState::RecoveryTurnFailed.as_str(),
    RecordState::RetryBudgetExhausted.as_str(),
    RecordState::NoProgressExhausted.as_str(),
    RecordState::HandedOver.as_str(),
];
pub const UNCONFIRMED_STATES: &[&str] = &[
    RecordState::SubmissionUnknown.as_str(),
    RecordState::OutcomeUnverified.as_str(),
];

impl Store {
    /// `register(record, now, ...)`: the record with its schedule and its chain, in one transaction. False,
    /// without raising, when this failure is known already (the same turn under another identity is journaled).
    pub fn register(&self, record: &Row, now: f64, options: &Register) -> Result<bool> {
        self.register_with(record, now, options, |word| RecordState::parse(word))
    }

    pub fn register_record(
        &self,
        detection: RecordRef<'_>,
        now: f64,
        options: &Register<RecordState>,
    ) -> Result<bool> {
        self.register_with(detection.to_row(), now, options, |state| Some(*state))
    }

    fn register_with<S>(
        &self,
        record: &Row,
        now: f64,
        options: &Register<S>,
        parse: impl FnOnce(&S) -> Option<RecordState>,
    ) -> Result<bool> {
        validate::detection(record, now)?;
        let state = parse(&options.state)
            .filter(|state| state.is_waiting())
            .ok_or_else(|| Error::store("A new interruption must start in a waiting state"))?;
        let mut row = Row::new();
        set_lit(&mut row, "category", string(USAGE_LIMIT));
        for (name, value) in record {
            row.insert(name.clone(), value.clone());
        }
        let key_value = get(record, "interruption_id");
        let record_key = text(key_value).unwrap_or_default();
        let defaults = [
            ("detected_at", Float(now)),
            ("state", Value::lit(state.as_str())),
            ("retry_count", int(0)),
            ("next_retry_at", Float(options.next_retry_at.unwrap_or(now))),
            ("resumed_at", Null),
            ("last_error", Null),
            ("marker", string(&ids::short_marker(record_key))),
            ("queue_id", Null),
            ("submitted_at", Null),
            ("attempt_count", int(0)),
            ("cancel_requested", Bool(false)),
            ("recovery_attempts", int(0)),
            ("no_progress_count", int(0)),
            ("recovery_turn_id", Null),
            ("recovery_client_id", Null),
            ("recovery_turn_status", Null),
            ("user_joined", Bool(false)),
            ("after_user_work", Bool(false)),
            ("legacy", Bool(false)),
            ("withdraw_reason", Null),
            ("withdrawn_at", Null),
            ("withdraw_deleted", Bool(false)),
            ("withdraw_failures", int(0)),
            ("turn_started_at", Null),
            ("outcome_at", Null),
            ("first_queued_at", Null),
            ("last_claim_at", Null),
            ("parent_interruption_id", Null),
            ("chain_origin_id", key_value.clone()),
            ("chain_first_detected_at", Float(now)),
            ("chain_continuations", int(0)),
            ("budget_resets", int(0)),
            ("retry_now_count", int(0)),
            ("usage_unavailable_seconds", Float(0.0)),
            ("usage_probe_at", Null),
            ("gate_eval", Null),
            ("gate_eval_at", Null),
            ("history_hidden_at", Null),
            ("not_before", Null),
            ("hold", options.hold.clone()),
            ("task_print", options.task_print.clone()),
            ("context_tokens", options.context_tokens.clone()),
            ("objection_at", Null),
            ("objection_until", Null),
            ("home_key", options.home_key.clone()),
        ];
        for (name, value) in defaults {
            set(&mut row, name, value);
        }
        validate::check_record(&row)?;
        let marked = options.home_key == string("") && ids::is_digest_text(&options.folder);
        let register = |connection: &Connection| {
            if let Some(existing) = self.row(connection, record_key)? {
                if [
                    "thread_id",
                    "turn_id",
                    "completed_at",
                    "started_at",
                    "ordinal",
                ]
                .iter()
                .any(|field| !py_eq(get(&existing, field), get(&row, field)))
                {
                    return Err(Error::store("Interruption identity collision"));
                }
                return Ok(false);
            }
            let mut row = row.clone();
            if first(
                connection,
                "SELECT 1 FROM interruptions WHERE thread_id=? AND marker=? LIMIT 1",
                &[get(&row, "thread_id").clone(), get(&row, "marker").clone()],
            )?
            .is_some()
            {
                set_lit(&mut row, "marker", string(&ids::marker(record_key)));
            }
            if self.known_otherwise(connection, now, &row, &options.folder)? {
                return Ok(false);
            }
            Self::registration_hold(connection, &mut row)?;
            let parent = self.parent(connection, &row, options.owner_id.as_deref())?;
            for (name, value) in inherited(
                parent.as_ref(),
                &options.failed_turn_progress,
                &options.legacy_carry,
            ) {
                set(&mut row, name, value);
            }
            let stop = birth_stop(
                parent.as_ref(),
                &options.failed_turn_progress,
                options.limits.as_ref(),
                is_usage(&row),
                now,
                &options.legacy_carry,
            );
            let mut reason = None;
            if let Some((state, why)) = stop {
                set_lit(&mut row, "state", string(state));
                reason = Some(why);
                if why == "parent_cancelled" {
                    set_lit(&mut row, "cancel_requested", Bool(true));
                }
            }
            set_lit(&mut row, "last_error", crate::value::optional(reason));
            let row = validated_record(row)?;
            let columns = record_columns();
            let values: Vec<Value> = columns.iter().map(|name| get(&row, name).clone()).collect();
            execute(
                connection,
                &format!(
                    "INSERT INTO interruptions ({}) VALUES ({})",
                    columns.join(","),
                    marks(columns.len())
                ),
                &values,
            )?;
            event(
                connection,
                now,
                "detected",
                Event {
                    record: Some(&row),
                    to_state: text_of(&row, "state"),
                    reason: crate::value::optional(reason),
                    turn_ref: Some("failed"),
                    ..Event::default()
                },
            )?;
            if marked {
                // Where that cannot be written the record is kept all the same.
                let made = get(&row, "detected_at");
                let _ = self.note_record_home(record_key, made, &options.folder);
            }
            Ok(true)
        };
        let folder = marked.then_some(options.folder.as_str());
        self.register_in_folder(folder, record_key, now, register)
    }

    /// `chain_parent(thread_id, turn_id, owner_id)`: the record `register` would continue, nothing written.
    pub fn chain_parent(
        &self,
        thread_id: &str,
        turn_id: &str,
        owner_id: Option<&str>,
    ) -> Result<Option<Row>> {
        self.read(|connection| {
            self.find_parent(
                connection,
                &string(thread_id),
                &string(turn_id),
                owner_id,
                None,
            )
        })
    }

    fn find_parent(
        &self,
        connection: &Connection,
        thread_id: &Value,
        turn_id: &Value,
        owner_id: Option<&str>,
        home: Option<&Value>,
    ) -> Result<Option<Row>> {
        let local = |parent: &Row| home.is_none_or(|key| get(parent, "home_key") == key);
        let found = self.records(
            connection,
            " WHERE thread_id=? AND recovery_turn_id=?",
            &[thread_id.clone(), turn_id.clone()],
        )?;
        if let Some(found) = found.into_iter().find(local) {
            return Ok(Some(found));
        }
        let Some(id) = owner_id else { return Ok(None) };
        Ok(self
            .row(connection, id)?
            .filter(|owner| local(owner) && py_eq(get(owner, "thread_id"), thread_id)))
    }

    fn parent(
        &self,
        connection: &Connection,
        row: &Row,
        owner_id: Option<&str>,
    ) -> Result<Option<Row>> {
        let owner = self.find_parent(
            connection,
            get(row, "thread_id"),
            get(row, "turn_id"),
            owner_id,
            Some(get(row, "home_key")),
        )?;
        let Some(mut owner) = owner else {
            return Ok(None);
        };
        if text_of(&owner, "interruption_id") != owner_id
            || matches!(
                text_of(&owner, "last_error"),
                Some("ambiguous_receipt" | "duplicate_marker")
            )
        {
            return Ok(Some(owner));
        }
        if matches!(get(&owner, "recovery_turn_id"), Null) {
            match execute(
                connection,
                "UPDATE interruptions SET recovery_turn_id=? WHERE interruption_id=? AND recovery_turn_id IS NULL",
                &[
                    get(row, "turn_id").clone(),
                    string(owner_id.unwrap_or_default()),
                ],
            ) {
                Ok(_) => set_lit(&mut owner, "recovery_turn_id", get(row, "turn_id").clone()),
                Err(error) => {
                    let error = Error::from(error);
                    if !error.is_integrity() {
                        return Err(error);
                    }
                }
            }
        }
        Ok(Some(owner))
    }

    /// `get(interruption_id)`.
    pub fn get(&self, interruption_id: &str) -> Result<Option<Row>> {
        self.read(|connection| self.row(connection, interruption_id))
    }

    pub fn record(&self, interruption_id: &InterruptionId) -> Result<Option<Record>> {
        let id = interruption_id
            .as_text()
            .as_str()
            .ok_or_else(|| Error::store("Invalid interruption_id"))?;
        self.read(|connection| self.record_row(connection, id))
    }

    /// `all_records()`, oldest first.
    pub fn all_records(&self) -> Result<Vec<Row>> {
        self.all_as(std::convert::identity)
    }

    pub fn all_record_rows(&self) -> Result<Vec<Record>> {
        self.all_as(Record::from_row)
    }

    fn all_as<T>(&self, keep: impl Fn(Row) -> T) -> Result<Vec<T>> {
        self.read(|connection| {
            self.sorted_as(
                connection,
                "",
                " ORDER BY detected_at, interruption_id",
                &[],
                |row| Some(keep(row)),
            )
        })
    }

    /// `records_in(states, home_key=None)`.
    pub fn records_in(&self, states: &[String], home_key: Option<&str>) -> Result<Vec<Row>> {
        let names: Vec<_> = states.iter().map(String::as_str).collect();
        self.records_where(&names, home_key, &mut |_| true)
    }

    /// [`Store::records_in`], but for those `wanted` says no to: none of them is held once it is read, however many a
    /// person's history keeps.
    pub fn records_where(
        &self,
        states: &[&str],
        home_key: Option<&str>,
        wanted: &mut dyn FnMut(&Row) -> bool,
    ) -> Result<Vec<Row>> {
        let known: Vec<&str> = STATES
            .iter()
            .copied()
            .filter(|state| states.contains(state))
            .collect();
        self.selected_as(&known, home_key, None, |row| wanted(&row).then_some(row))
    }

    /// The same oldest-first query with typed states and home. The legacy row signature remains available.
    pub fn records_with(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
    ) -> Result<Vec<Record>> {
        self.records_at(states, home_key, None)
    }

    pub fn records_at(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
        follow: Option<(f64, f64)>,
    ) -> Result<Vec<Record>> {
        self.filtered_at(states, home_key, follow, |_| true)
    }

    /// The filter sees each validated record inside the snapshot. Only kept records outlive it.
    pub fn filter_records(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
        wanted: impl FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Vec<Record>> {
        self.filtered_at(states, home_key, None, wanted)
    }

    pub fn select_records(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
        wanted: &mut dyn FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Vec<Record>> {
        self.filter_records(states, home_key, wanted)
    }

    fn filtered_at(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
        follow: Option<(f64, f64)>,
        mut keep: impl FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Vec<Record>> {
        let wanted: Vec<&str> = STATES
            .iter()
            .copied()
            .filter(|word| states.iter().any(|state| state.as_str() == *word))
            .collect();
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let home = home_key
            .map(|key| {
                key.as_text()
                    .as_str()
                    .ok_or_else(|| Error::store("Invalid home_key"))
            })
            .transpose()?;
        self.selected_as(&wanted, home, follow, |row| {
            let record = Record::from_row(row);
            keep(record.as_ref()).then_some(record)
        })
    }

    pub(crate) fn selected_as<T>(
        &self,
        wanted: &[&str],
        home_key: Option<&str>,
        follow: Option<(f64, f64)>,
        keep: impl FnMut(Row) -> Option<T>,
    ) -> Result<Vec<T>> {
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let mut parameters = words(wanted);
        let home = match home_key {
            Some(home) => {
                parameters.push(string(home));
                " AND home_key=?"
            }
            None => "",
        };
        // still_followed: never age out a queue receipt or a missing timestamp.
        let live = if let Some((now, window)) = follow {
            parameters.extend([now, now, window].map(Float));
            " AND (state<>'submission_unknown' OR queue_id IS NOT NULL OR
             ?-coalesce(nullif(submitted_at,0),nullif(detected_at,0),?)<=?)"
        } else {
            ""
        };
        self.read(|connection| {
            self.sorted_as(
                connection,
                &format!(" AND state IN ({}){home}{live}", marks(wanted.len())),
                " ORDER BY detected_at, interruption_id",
                &parameters,
                keep,
            )
        })
    }

    /// `failure_marks()`: {failed_at, started_at, unconfirmed_at} for the icon.
    pub fn failure_marks(&self) -> Result<Row> {
        let newest = |states: &[&str]| {
            format!(
                "SELECT max(outcome_at) FROM interruptions WHERE state IN ({}) AND outcome_at IS NOT NULL AND history_hidden_at IS NULL",
                marks(states.len())
            )
        };
        let as_words =
            |states: &[&str]| states.iter().map(|state| string(state)).collect::<Vec<_>>();
        let (failed, unconfirmed, started) = self.read(|connection| {
            let failed = crate::value::scalar(connection, &newest(FAILED_STATES), &as_words(FAILED_STATES))?;
            let unconfirmed = crate::value::scalar(connection, &newest(UNCONFIRMED_STATES), &as_words(UNCONFIRMED_STATES))?;
            let started = crate::value::scalar(
                connection,
                "SELECT max(max(coalesce(submitted_at, 0), coalesce(first_queued_at, 0), coalesce(turn_started_at, 0))) FROM interruptions",
                &[],
            )?;
            Ok((failed, unconfirmed, started))
        })?;
        let started = finite_value(&started, None).filter(|started| *started != 0.0);
        let mut marks_found = Row::new();
        marks_found.insert(
            Str::lit("failed_at"),
            crate::value::float_or_null(finite_value(&failed, None)),
        );
        marks_found.insert(Str::lit("started_at"), crate::value::float_or_null(started));
        marks_found.insert(
            Str::lit("unconfirmed_at"),
            crate::value::float_or_null(finite_value(&unconfirmed, None)),
        );
        Ok(marks_found)
    }

    /// `update(interruption_id, at=None, actor="engine", event=None, flags=0, **changes)`: a change within
    /// the transition table.
    pub fn update(&self, interruption_id: &str, changes: &Row, options: &Update) -> Result<()> {
        self.apply_changes(Some(interruption_id), changes, options)
    }

    pub fn update_record(
        &self,
        id: &InterruptionId,
        changes: &RecordChanges,
        options: &Update,
    ) -> Result<()> {
        self.apply_changes(id.as_text().as_str(), changes.as_columns(), options)
    }

    fn apply_changes(&self, id: Option<&str>, changes: &Row, options: &Update) -> Result<()> {
        if changes.is_empty()
            || !changes
                .keys()
                .all(|name| name.as_str().is_some_and(|name| MUTABLE.contains(&name)))
        {
            return Err(Error::store("Invalid record update"));
        }
        let interruption_id = id.ok_or_else(|| Error::store("Invalid interruption_id"))?;
        let entered = self.transaction(|connection| {
            let Some(old) = self.record_row(connection, interruption_id)? else {
                return Err(Error::store("Unknown interruption"));
            };
            let mut merged = old.to_row().clone();
            for (name, value) in changes {
                merged.insert(name.clone(), value.clone());
            }
            let merged = Record::from_row(validated_record(merged)?);
            validate::transition(old.as_ref(), merged.as_ref())?;
            let old = old.to_row();
            let old_state = text_of(old, "state").expect("validated");
            let mut names: Vec<&str> = changes.keys().filter_map(|name| name.as_str()).collect();
            let row = self.finish_unsent(old, merged.into_row(), &mut names, options.at)?;
            let new_state = text_of(&row, "state").expect("validated");
            let assignments = names
                .iter()
                .map(|name| format!("{name}=?"))
                .collect::<Vec<_>>()
                .join(",");
            let mut values: Vec<Value> = names.iter().map(|name| get(&row, name).clone()).collect();
            values.push(string(interruption_id));
            execute(
                connection,
                &format!("UPDATE interruptions SET {assignments} WHERE interruption_id=?"),
                &values,
            )?;
            let entry = |code: &str| {
                event(
                    connection,
                    self.now(options.at)?,
                    code,
                    Event {
                        record: Some(&row),
                        from_state: Some(old_state),
                        to_state: Some(new_state),
                        reason: get(&row, "last_error").clone(),
                        actor: &options.actor,
                        flags: options.flags,
                        ..Event::default()
                    },
                )
            };
            if let Some(code) = &options.event {
                entry(code)?;
            } else if old_state != new_state
                || !py_eq(get(old, "last_error"), get(&row, "last_error"))
            {
                entry("state")?;
            }
            Ok((old_state != new_state).then_some(row))
        })?;
        if let Some(row) = entered {
            let _ = self.remember_entry(interruption_id, &row);
        }
        Ok(())
    }
}
