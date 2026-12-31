//! Resets that went by unseen: a family not read for longer than its window lasts may have reset more than once, or been
//! reset by a person, so what counts its resets waits for a person to say go on. The first of them is known all the
//! same, by its time: what waited for that one goes within a day of it, however long nothing looked.

use super::super::resetmessage::DUE_FOR;
use super::*;

/// Whether the family of `row` was last seen longer ago than its window lasts, or at a time that cannot be read.
pub(super) fn gap(row: &Row, now: f64) -> bool {
    !matches!(get(row, "seen_at"), Null)
        && match (number(get(row, "seen_at")), number(get(row, "minutes"))) {
            (Some(seen), Some(minutes)) => now - seen > minutes * 60.0,
            _ => true,
        }
}

/// Whether the last reset counted of the family is still to come: a clock that ran ahead closed its window too soon. The
/// count stands, and what it made due waits for that reset, as it does where its time cannot be read.
pub(in crate::engine) fn early(row: Option<&Row>, now: f64) -> bool {
    row.map(|row| get(row, "last_closed_at"))
        .filter(|closed| !matches!(closed, Null))
        .is_some_and(|closed| number(closed).is_none_or(|closed| now < closed))
}

/// Whether `rule` is one a look at `now` would hold: `row` is its family's, as it was last seen and as time has closed it
/// since.
pub(in crate::engine) fn unseen(rule: &Row, row: Option<&Row>, now: f64) -> bool {
    row.is_some_and(|row| counts(rule) && gap(row, now) && !came(rule, row, now))
}

/// Whether the reset `rule` waits for came less than a day before `now`, by the time the window had.
fn came(rule: &Row, row: &Row, now: f64) -> bool {
    matches!(Counter::read(rule).due(Some(row)), Ok(true))
        && number(get(row, "last_closed_at")).is_some_and(|closed| now - closed < DUE_FOR)
}

/// Whether `rule` counts resets of time and has begun to.
fn counts(rule: &Row) -> bool {
    let counter = Counter::read(rule);
    counter.state == State::Counting && !counter.fills && !matches!(counter.base, Null)
}

/// A count as it is written: whole where it is.
fn whole(count: f64) -> Value {
    match count.fract() == 0.0 && count < 9.0e15 {
        true => (count as i64).into(),
        false => count.into(),
    }
}

impl Watch<'_> {
    /// A counting rule held for `reason`, with what `row` leaves it to count, at least one.
    pub(super) fn hold(&self, rule: &Row, row: &Row, reason: &str) -> Result<bool, Failed> {
        let counter = Counter::read(rule);
        let read = |found| num(found).map_err(Failed::Other);
        let counted = match counter.base {
            Null => 0.0,
            base => read(counter.count(row))? - read(base)?,
        };
        let left = (read(counter.ordinal)? - counted.max(0.0)).max(1.0);
        self.resets.change_rule(
            get(rule, "rule_id"),
            &"counting".into(),
            &[
                ("state", "held".into()),
                ("reason", reason.into()),
                ("ordinal", whole(left)),
                ("base", Null),
                ("adopted_at", Null),
            ],
        )
    }

    /// The rules of `family` a look at `now` holds: `row` is what is known of it by then.
    pub(super) fn unseen(
        &self,
        rules: &[Row],
        family: &Family,
        row: &Row,
        now: f64,
    ) -> Result<(), Failed> {
        for rule in rules.iter().filter(|rule| unseen(rule, Some(row), now)) {
            let (bucket, minutes) = family_of(rule);
            if car_machine::pyval::eq(&bucket, &family.0)
                && car_machine::pyval::eq(&minutes, &family.1)
            {
                self.hold(rule, row, "count_gap")?;
            }
        }
        Ok(())
    }
}
