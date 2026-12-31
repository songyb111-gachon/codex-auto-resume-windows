//! A person's own postponement of one recovery, and taking it back.
use super::*;
use crate::actions::not_waiting;
use crate::machine::policy::postponement_problem;
use crate::machine::{own_postponement, raised};
use crate::value::set;

/// What a write of a postponement came to: its answer, and the whole record as it left it where it was accepted.
pub struct Settled {
    pub answer: Answer,
    pub record: Value,
}
impl Settled {
    fn no(why: &str) -> Settled {
        Settled {
            answer: (false, string(why)),
            record: Value::Null,
        }
    }
    fn postponed(mut row: Row, not_before: Value) -> Settled {
        set(&mut row, "not_before", not_before.clone());
        Settled {
            answer: (true, not_before),
            record: Value::Object(row),
        }
    }
}

impl Store {
    /// `postpone(interruption_id, thread_id, until, now, actor="gui")`: only ever later.
    pub fn postpone(
        &self,
        interruption_id: &str,
        thread_id: &str,
        until: &Value,
        now: f64,
        actor: &str,
    ) -> Result<Answer> {
        let settled = self.postpone_settled(interruption_id, thread_id, until, now, actor)?;
        Ok(settled.answer)
    }

    /// `unpostpone(interruption_id, thread_id, now, actor="gui")`: a person's postponement taken away.
    pub fn unpostpone(
        &self,
        interruption_id: &str,
        thread_id: &str,
        now: f64,
        actor: &str,
    ) -> Result<Answer> {
        let settled = self.unpostpone_settled(interruption_id, thread_id, now, actor)?;
        Ok(settled.answer)
    }

    /// [`Store::postpone`], and the record as the write left it.
    pub fn postpone_settled(
        &self,
        interruption_id: &str,
        thread_id: &str,
        until: &Value,
        now: f64,
        actor: &str,
    ) -> Result<Settled> {
        uuid_text(thread_id, "thread_id")?;
        check_now(now)?;
        self.transaction(|connection| {
            let (row, problem) = self.bound(connection, interruption_id, thread_id)?;
            if let Some(problem) = problem {
                return Ok(Settled::no(problem));
            }
            let row = row.expect("bound");
            let state = text_of(&row, "state").unwrap_or_default();
            if !has(WAITING, state) {
                return Ok(Settled::no(not_waiting(state)));
            }
            if let Some(problem) =
                postponement_problem(until, &Value::Float(now), get(&row, "not_before"))
                    .map_err(raised)?
            {
                return Ok(Settled::no(problem));
            }
            let until = number(until).expect("a time");
            execute(
                connection,
                "UPDATE interruptions SET not_before=? WHERE interruption_id=?",
                &[Value::Float(until), string(interruption_id)],
            )?;
            event(
                connection,
                now,
                "postponed",
                Event {
                    record: Some(&row),
                    from_state: Some(state),
                    to_state: Some(state),
                    actor,
                    value: Some(until),
                    ..Event::default()
                },
            )?;
            Ok(Settled::postponed(row, Value::Float(until)))
        })
    }

    /// [`Store::unpostpone`], and the record as the write left it.
    pub fn unpostpone_settled(
        &self,
        interruption_id: &str,
        thread_id: &str,
        now: f64,
        actor: &str,
    ) -> Result<Settled> {
        uuid_text(thread_id, "thread_id")?;
        check_now(now)?;
        self.transaction(|connection| {
            let (row, problem) = self.bound(connection, interruption_id, thread_id)?;
            if let Some(problem) = problem {
                return Ok(Settled::no(problem));
            }
            let row = row.expect("bound");
            let state = text_of(&row, "state").unwrap_or_default();
            if !has(WAITING, state) {
                return Ok(Settled::no(not_waiting(state)));
            }
            if own_postponement(&row, Some(now))?.is_none() {
                return Ok(Settled::no("not_postponed"));
            }
            let window = get(&row, "objection_until");
            let left = match number(window) {
                Some(until) if !matches!(window, Value::Null) && until > now => window.clone(),
                _ => Value::Null,
            };
            execute(
                connection,
                "UPDATE interruptions SET not_before=? WHERE interruption_id=?",
                &[left.clone(), string(interruption_id)],
            )?;
            event(
                connection,
                now,
                "unpostponed",
                Event {
                    record: Some(&row),
                    from_state: Some(state),
                    to_state: Some(state),
                    actor,
                    value: number(&left),
                    ..Event::default()
                },
            )?;
            Ok(Settled::postponed(row, left))
        })
    }
}
