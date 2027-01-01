//! `engine/resetmessage.py`: a message of a person's own, sent to the conversation they picked when the
//! window they picked resets (v0.6.14) - reset_message, at P8, P2 and P3.
//!
//! * P8, the errand: the usage windows counted and the rules adopted ([`super::resetwatch`]).
//! * P2: the windows closed by time first, then every message due handed core with its words, every one in flight to
//!   be watched; one whose conversation is off is cancelled, one unsent eight days after it was written or a day after
//!   it fell due (counted on from the claim's pace, `waiting_since`) has expired. From v0.6.26 one due in a conversation
//!   usage_pause stopped, whose continuation after the reset waits there, is the stop's turn to carry
//!   ([`carried_by_stop`]); while the stop holds it, it does not expire.
//! * P3 `usage`: a core record of the same conversation is held while one of its messages is due or in flight, and
//!   while one counts for the very reset that record waits for - at most HOLD_FOR after it fell due.

use std::sync::{Arc, Mutex, PoisonError};

use car_config::Paths;
use car_machine::json::{Str, Value};
use car_machine::pyval;
use car_policy::plug::{
    Answer, Errand, GateDecision, GateQuestion, Guards, HookFailed, RecordCandidates, View,
};

use super::credits::Opener;
use super::resetwatch::{self, Failed, Family, Resets, Row, TOL, Watch, num};
use super::usage::{Bound, cell, is_time, is_word};
use crate::capabilities::{Binding, Code, Raised, Reply};
use crate::codex::credits;
use crate::codex::session::Channel;
use crate::runtime::AsText;

pub const CAPABILITY: &str = crate::control::resets::MESSAGE;
pub const LONG: &str = crate::control::resets::LONG;
/// A message's words, at most: A27's 2,000 characters, unless Longer reset messages is on.
pub const SHORT_LIMIT: usize = crate::control::resets::SHORT_LIMIT;
/// How long one waits to be sent, at most: eight days from when it was written, a day from when it fell due.
pub const KEEP_FOR: f64 = 8.0 * 86400.0;
pub const DUE_FOR: f64 = 86400.0;
/// How long a core record of its conversation is held for one due or being sent, at most.
pub const HOLD_FOR: f64 = 1800.0;
pub const USAGE: &str = "usage";
pub const PAUSE: &str = "usage_pause";

/// `isinstance(value, (int, float))` (a bool among them).
fn numeric(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Float(_) | Value::Bool(_))
}

/// `carried_by_stop(rule, stops)`: whether a message due is the forced stop's turn to carry - usage_pause stopped its
/// conversation and that stop's continuation after the reset still waits there, made before the message fell due.
pub fn carried_by_stop(rule: &Row, stops: &[Row]) -> Result<bool, Raised> {
    let due = cell(rule, "due_at");
    if !is_time(due) {
        return Ok(false);
    }
    for stop in stops {
        let created = cell(stop, "created_at");
        if is_word(cell(stop, "capability"), PAUSE)
            && is_word(cell(stop, "kind"), "after_reset")
            && pyval::eq(cell(stop, "thread_id"), cell(rule, "thread_id"))
            && matches!(cell(stop, "finished_at"), Value::Null)
            && is_word(cell(stop, "record_state"), "waiting")
            && numeric(created)
            && num(due)? >= num(created)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `handed(rule)`: what core is handed of one message, or None (the keys are engine/continued's). The rule is
/// subscripted as the reference's is: `record_id`, `thread_id` and `record_state` always, `sent_at` for one in flight,
/// `state` (and `words` after it) for one waiting - KeyError where one read is missing.
pub fn handed(rule: &Row) -> Result<Option<Value>, &'static str> {
    use super::continued::{in_flight, is, marker, or_null, truthy, waiting, word};
    let field = |name: &str| rule.get(name);
    let item = |name: &str| rule.get(name).cloned().ok_or("KeyError");
    let key = item("record_id")?;
    let own = [
        ("record_id", key.clone()),
        ("thread_id", item("thread_id")?),
        ("marker", marker(&key)),
        ("purpose", word("message")),
        ("ordinal", Value::Null),
    ];
    let record_state = item("record_state")?;
    if is(Some(&record_state), "in_flight") {
        let sent_at = item("sent_at")?;
        return Ok(Some(in_flight(
            &own,
            sent_at,
            or_null(field("queue_id")),
            truthy(field("withdraw")),
        )));
    }
    if is(Some(&item("state")?), "ready")
        && is(Some(&record_state), "waiting")
        && truthy(Some(&item("words")?))
    {
        return Ok(Some(waiting(&own, item("words")?)));
    }
    Ok(None)
}

/// `ResetMessage._same_reset(rule, row, record, now)`: whether a counting message falls due at the reset a usage-limit
/// record of core's waits for - its next reset is its occasion, the window open now resets when the record's reset is,
/// not yet HOLD_FOR past.
pub fn same_reset(rule: &Row, row: Option<&Row>, record: &Value, now: f64) -> Result<bool, Raised> {
    let reset_at = super::usage::get_of(record, "reset_at")?;
    let Some(row) = row else { return Ok(false) };
    if !is_word(cell(rule, "state"), "counting")
        || matches!(cell(rule, "base"), Value::Null)
        || !is_word(super::usage::field(record, "category"), "usage_limit")
        || !numeric(reset_at)
        || matches!(cell(row, "open_reset_at"), Value::Null)
    {
        return Ok(false);
    }
    let opened = num(cell(row, "open_reset_at"))?;
    Ok(
        num(cell(row, "resets"))? + 1.0 >= num(cell(rule, "base"))? + num(cell(rule, "ordinal"))?
            && (num(reset_at)? - opened).abs() <= TOL as f64
            && now < opened + HOLD_FOR,
    )
}

fn failed(error: Failed) -> Raised {
    error.raised()
}

/// What the code keeps.
pub struct Inner {
    pub paths: Paths,
    turns: Arc<dyn super::usage::CodexReads>,
    bound: Option<Bound>,
    open: Opener,
}

/// `ResetMessage(paths, session=None)`.
pub struct ResetMessage {
    inner: Arc<Mutex<Inner>>,
}

struct MessageErrand {
    inner: Arc<Mutex<Inner>>,
}

impl Errand for MessageErrand {
    fn run(&self, view: &dyn View, _guards: &mut Guards<'_>) -> Result<Value, HookFailed> {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.look(view).map_err(crate::capabilities::errand_failed)
    }
}

impl ResetMessage {
    pub fn new(paths: Paths, open: Opener) -> ResetMessage {
        ResetMessage {
            inner: Arc::new(Mutex::new(Inner {
                turns: super::usage::World::installed().for_watcher(&paths).codex,
                paths,
                bound: None,
                open,
            })),
        }
    }

    pub fn bind_to(&mut self, bound: Bound) {
        self.lock().bound = Some(bound);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The errand's look, as a probe runs it.
    pub fn look(&self, view: &dyn View) -> Result<Value, Raised> {
        self.lock().look(view)
    }
}

impl Inner {
    fn resets(&self) -> Option<Resets> {
        self.bound.clone().map(|bound| Resets { bound })
    }

    fn count(&self, code: &str) {
        if let Some(bound) = &self.bound {
            bound.count(code);
        }
    }

    fn measured(&self, measurement: &str, passed: bool) -> bool {
        self.bound
            .as_ref()
            .and_then(|bound| {
                bound.with(|scoped| {
                    let word = Value::from(measurement);
                    if passed {
                        scoped.passed(&word)
                    } else {
                        scoped.failed(&word)
                    }
                })
            })
            .unwrap_or(false)
    }

    fn armed(&self, other: &str) -> bool {
        self.bound.as_ref().is_some_and(|bound| bound.armed(other))
    }

    /// `look(view)`: one look of the tracker's, this edition's own reading made where it is due, each reading in a
    /// session of its own closed at the look's end.
    pub fn look(&self, view: &dyn View) -> Result<Value, Raised> {
        let Some(handle) = self.resets() else {
            return Err(Raised::new("AttributeError"));
        };
        if !handle.on() {
            return Ok(Value::Null);
        }
        let mut opened: Vec<Box<dyn Channel>> = Vec::new();
        let early = !self.measured("mu", false);
        let light = self.measured("mu", true);
        let looked = {
            let open = self.open.clone();
            let paths = self.paths.clone();
            let opened = &mut opened;
            let mut reader = move |params: &Value| -> Result<Value, Raised> {
                let mut session =
                    open(&paths, CAPABILITY).map_err(|error| Raised::new(error.class()))?;
                session
                    .enter()
                    .map_err(|error| Raised::new(error.class()))?;
                let reply = session.call(credits::READ, Some(params.clone()));
                opened.push(session);
                reply.map_err(|error| Raised::new(error.class()))
            };
            let mut watch = Watch {
                resets: &handle,
                reader: Some(&mut reader),
                early,
                light,
                keep_credits: false,
            };
            watch.step(Some(view), false)
        };
        for mut session in opened {
            session.exit();
        }
        let looked = looked?;
        for (_, events) in &looked.events {
            for event in events {
                if *event == "gap" || *event == "gone" {
                    self.count(event);
                }
            }
        }
        Ok(Value::Null)
    }

    /// `_ended(rule, view, now)`: (state, reason) a message not yet sent ends with now, or None.
    fn ended(
        &self,
        rule: &Row,
        view: &dyn View,
        now: f64,
    ) -> Result<Option<(&'static str, &'static str)>, Raised> {
        let thread = car_machine::pytext::py_str(cell(rule, "thread_id"));
        let on = view.read_thread_enabled(&thread).unwrap_or(true);
        if !on {
            return Ok(Some(("cancelled", "conversation_off")));
        }
        let created = num(cell(rule, "created_at"))?;
        let due = cell(rule, "due_at");
        let waited = if now - created >= KEEP_FOR || matches!(due, Value::Null) {
            false
        } else {
            let since = cell(rule, "waiting_since");
            let since = if car_machine::pyval::truthy(since) {
                since.clone()
            } else {
                Value::from(0)
            };
            let latest = if car_machine::pyval::greater(&since, due)
                .map_err(|_| Raised::new("TypeError"))?
            {
                since
            } else {
                due.clone()
            };
            now - num(&latest)? >= DUE_FOR
        };
        if (now - created >= KEEP_FOR || waited) && !self.held_by_stop(rule, now)? {
            return Ok(Some(("done", "expired")));
        }
        if let Value::Str(words) = cell(rule, "words")
            && words.len() > SHORT_LIMIT
            && !self.armed(LONG)
        {
            return Ok(Some(("cancelled", "turned_off")));
        }
        Ok(None)
    }

    /// The forced stops of the message's conversation made in this home; None where they cannot be read now.
    fn home_stops(&self, rule: &Row, pending: &Value) -> Option<Vec<Row>> {
        let home = crate::codex::home::codex_home(&self.paths).ok()?;
        self.bound
            .as_ref()?
            .call(|scoped| {
                let rows =
                    scoped.continuations_of(&PAUSE.into(), cell(rule, "thread_id"), pending)?;
                scoped.state.local_answers(&home, rows)
            })
            .ok()
    }

    /// Those of `stops` whose turn is still the conversation's last, which alone can take the message's place - with
    /// `ending` also those that end by themselves, because a newer turn came or the conversation is gone. A stop whose
    /// turn was replaced by another of its number is never among them: nothing ends it.
    fn still_last(&self, rule: &Row, stops: Vec<Row>, ending: bool) -> Option<Vec<Row>> {
        if stops.is_empty() {
            return Some(stops);
        }
        let bound = self.bound.as_ref()?;
        let thread = cell(rule, "thread_id");
        let home = crate::codex::home::codex_home(&self.paths).ok()?;
        let Some(latest) = self.turns.latest(&home, thread.as_text()?).ok()? else {
            return Some(if ending { stops } else { Vec::new() });
        };
        let id = latest.turn_id.as_text()?;
        let mut matched = Vec::new();
        for stop in stops {
            let last = pyval::eq(cell(&stop, "ordinal"), &latest.ordinal);
            if (!last && ending)
                || (last
                    && bound
                        .call(|scoped| scoped.state.answers_turn(&stop, &home, id))
                        .ok()?)
            {
                matched.push(stop);
            }
        }
        Some(matched)
    }

    /// `_stop_carries(rule)`: whether a message due waits for the forced stop's turn after the reset to carry it,
    /// usage_pause on; held that look where usage_pause's continuations cannot be read.
    fn stop_carries(&self, rule: &Row) -> bool {
        if !is_word(cell(rule, "state"), "ready")
            || !is_word(cell(rule, "record_state"), "waiting")
            || !car_machine::pyval::truthy(cell(rule, "words"))
        {
            return false;
        }
        if !self.armed(PAUSE) {
            return false;
        }
        self.home_stops(rule, &Value::Bool(true))
            .and_then(|stops| self.still_last(rule, stops, false))
            .is_none_or(|stops| carried_by_stop(rule, &stops).unwrap_or(true))
    }

    /// `_held_by_stop(rule, now)`: whether a message that would expire is held by the forced stop instead.
    fn held_by_stop(&self, rule: &Row, now: f64) -> Result<bool, Raised> {
        let state = cell(rule, "state");
        if !(is_word(state, "ready") || is_word(state, "counting"))
            || !is_word(cell(rule, "record_state"), "waiting")
            || !car_machine::pyval::truthy(cell(rule, "words"))
        {
            return Ok(false);
        }
        if self.stop_carries(rule) {
            return Ok(true);
        }
        let due = cell(rule, "due_at");
        let due = if is_time(due) {
            Some(due.clone())
        } else {
            None
        };
        let armed = self.armed(PAUSE);
        let Some(stops) = self.home_stops(rule, &Value::Null) else {
            return Ok(false);
        };
        let stops: Vec<Row> = stops
            .into_iter()
            .filter(|stop| {
                is_word(cell(stop, "kind"), "after_reset") && numeric(cell(stop, "created_at"))
            })
            .collect();
        let waiting = stops.iter().filter(|stop| {
            matches!(cell(stop, "finished_at"), Value::Null)
                && is_word(cell(stop, "record_state"), "waiting")
        });
        if armed
            && self
                .still_last(rule, waiting.cloned().collect(), true)
                .is_none_or(|stops| !stops.is_empty())
        {
            return Ok(true);
        }
        // One that ended gives the message its day from then, whatever turn came since.
        let since = match &due {
            Some(due) => num(due)?,
            None => num(cell(rule, "created_at"))?,
        };
        for stop in &stops {
            let finished = cell(stop, "finished_at");
            if !numeric(finished) {
                continue;
            }
            let finished = num(finished)?;
            if finished >= since
                && due.as_ref().map_or(Ok(true), |due| {
                    Ok::<bool, Raised>(num(cell(stop, "created_at"))? <= num(due)?)
                })?
                && now - finished < DUE_FOR
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn watch<'a>(&self, resets: &'a Resets) -> Watch<'a> {
        Watch {
            resets,
            reader: None,
            early: !self.measured("mu", false),
            light: self.measured("mu", true),
            keep_credits: false,
        }
    }

    fn records(&self, view: &dyn View) -> Reply<RecordCandidates> {
        let Some(handle) = self.resets() else {
            return Ok(Answer::Defer);
        };
        let rows = self.watch(&handle).by_time()?;
        let now = handle.now();
        let mut found = Vec::new();
        let mut waiting = Vec::new();
        for rule in handle
            .reset_rules(Some(CAPABILITY), &Value::Bool(true))
            .map_err(failed)?
        {
            let mut rule = rule;
            if is_word(cell(&rule, "record_state"), "in_flight") {
                if !matches!(cell(&rule, "words"), Value::Null)
                    && !matches!(cell(&rule, "launching_at"), Value::Null)
                {
                    let launching = cell(&rule, "launching_at").clone();
                    handle
                        .change_rule(
                            cell(&rule, "rule_id"),
                            &Value::from("ready"),
                            &[("sent_at", launching.clone())],
                        )
                        .map_err(failed)?;
                    rule = resetwatch::with(&rule, &[("sent_at", launching)]);
                }
                if let Some(record) = handed(&rule).map_err(Raised::new)? {
                    found.push(record);
                }
                continue;
            }
            if let Some((state, reason)) = self.ended(&rule, view, now)? {
                handle
                    .end_rule(cell(&rule, "rule_id"), state, reason)
                    .map_err(failed)?;
                if reason == "expired" {
                    self.count("expired");
                }
                continue;
            }
            let family: Family = (
                cell(&rule, "bucket").clone(),
                cell(&rule, "minutes").clone(),
            );
            let row = resetwatch::find(&rows, &family);
            if resetwatch::early(row, now) {
                continue;
            }
            if resetwatch::due(&rule, row)? {
                handle
                    .change_rule(
                        cell(&rule, "rule_id"),
                        &Value::from("counting"),
                        &[
                            ("state", Value::from("ready")),
                            ("due_at", Value::from(now)),
                        ],
                    )
                    .map_err(failed)?;
                rule = resetwatch::with(
                    &rule,
                    &[
                        ("state", Value::from("ready")),
                        ("due_at", Value::from(now)),
                    ],
                );
                self.count("due");
            }
            if self.stop_carries(&rule) {
                continue;
            }
            if let Some(record) = handed(&rule).map_err(Raised::new)? {
                waiting.push(record);
            }
        }
        found.extend(waiting);
        if found.is_empty() {
            return Ok(Answer::Defer);
        }
        Ok(Answer::Is(RecordCandidates::new(found)))
    }

    fn watched_due(&self, view: &dyn View) -> Result<Vec<Str>, Raised> {
        let Some(handle) = self.resets() else {
            return Ok(Vec::new());
        };
        let now = handle.now();
        let rules = handle
            .reset_rules(Some(CAPABILITY), &Value::Bool(true))
            .map_err(failed)?;
        let mut rows: Vec<(Family, Row)> = Vec::new();
        for (family, row) in handle.windows().map_err(failed)? {
            rows.push((family, resetwatch::by_time(&row, &now.into())?.0));
        }
        let mut found = Vec::new();
        for rule in rules {
            if is_word(cell(&rule, "record_state"), "in_flight")
                || matches!(cell(&rule, "words"), Value::Null)
            {
                continue;
            }
            let thread = car_machine::pytext::py_str(cell(&rule, "thread_id"));
            if !view.read_thread_enabled(&thread).unwrap_or(true) {
                continue;
            }
            let family: Family = (
                cell(&rule, "bucket").clone(),
                cell(&rule, "minutes").clone(),
            );
            let row = resetwatch::find(&rows, &family);
            if resetwatch::early(row, now) {
                continue;
            }
            if is_word(cell(&rule, "state"), "ready")
                || (resetwatch::due(&rule, row)? && !resetwatch::unseen(&rule, row, now))
            {
                let id = cell(&rule, "rule_id");
                let Value::Int(id) = id else {
                    return Err(Raised::new("TypeError"));
                };
                found.push(format!("rule:{id}").into());
            }
        }
        Ok(found)
    }

    fn gate(&self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        let Some(handle) = self.resets() else {
            return Ok(Answer::Defer);
        };
        if q.name != USAGE {
            return Ok(Answer::Defer);
        }
        let record = q.record.as_value();
        let thread = super::usage::field(record, "thread_id");
        let read = (|| -> Result<(Vec<Row>, resetwatch::Rows, f64), Failed> {
            let rules: Vec<Row> = handle
                .reset_rules(Some(CAPABILITY), &Value::Bool(true))?
                .into_iter()
                .filter(|rule| pyval::eq(cell(rule, "thread_id"), thread))
                .collect();
            let rows = if rules.is_empty() {
                Vec::new()
            } else {
                handle.windows()?
            };
            Ok((rules, rows, handle.now()))
        })();
        let Ok((rules, rows, now)) = read else {
            return Ok(Answer::Defer);
        };
        for rule in &rules {
            if is_word(cell(rule, "state"), "ready")
                || is_word(cell(rule, "record_state"), "in_flight")
            {
                let due = cell(rule, "due_at");
                if !matches!(due, Value::Null) && (0.0..HOLD_FOR).contains(&(now - num(due)?)) {
                    return Ok(Answer::Is(GateDecision::Hold));
                }
                continue;
            }
            let family: Family = (cell(rule, "bucket").clone(), cell(rule, "minutes").clone());
            if same_reset(rule, resetwatch::find(&rows, &family), record, now)? {
                return Ok(Answer::Is(GateDecision::Hold));
            }
        }
        Ok(Answer::Defer)
    }
}

impl Code for ResetMessage {
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.lock().bound = Some(Bound::of(binding));
        Some(Ok(()))
    }

    /// P8: an errand while a rule of this capability waits.
    fn tick(&mut self, _view: &dyn View) -> Reply<Box<dyn Errand>> {
        {
            let inner = self.lock();
            let Some(handle) = inner.resets() else {
                return Ok(Answer::Defer);
            };
            match handle.reset_rules(Some(CAPABILITY), &Value::Bool(true)) {
                Ok(found) if !found.is_empty() => {}
                _ => return Ok(Answer::Defer),
            }
        }
        Ok(Answer::Is(Box::new(MessageErrand {
            inner: self.inner.clone(),
        })))
    }

    /// P2: the windows closed by time first, then every message due, with its words, and every one in flight.
    fn records(&mut self, view: &dyn View) -> Reply<RecordCandidates> {
        self.lock().records(view)
    }

    /// While watched: the id of each message whose reset has come by the windows as last stored, or that is due.
    fn watched_due(&mut self, view: &dyn View) -> Option<Result<Vec<Str>, Raised>> {
        Some(self.lock().watched_due(view))
    }

    /// P3 `usage`: HOLD a core record of a conversation one of these messages is due or in flight in, or one that
    /// counts for the very reset that record waits for.
    fn gate(&mut self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        self.lock().gate(q)
    }
}

/// `make(paths)`: the capability's code for one installation, its session the product's own.
pub fn make(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(ResetMessage::new(
        paths.clone(),
        super::usage::World::installed().open,
    )))
}

/// `LongMessages(paths)`: Longer reset messages, an action - nothing of it runs.
pub struct LongMessages {
    pub paths: Paths,
}

impl Code for LongMessages {}

/// `make_long(paths)`.
pub fn make_long(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(LongMessages {
        paths: paths.clone(),
    }))
}
