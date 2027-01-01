//! Codex names no reason for a Cloud conversation that stands still. What can be read is when it last changed, and when
//! this account's ordinary usage was used up. This is the rule that puts the two together: a conversation whose last
//! activity falls in a time the allowance was closed is continued once when usage is back.
//!
//! It is evidence by time, never proof of the reason. A turn that ran on and finished, or was stopped by the person, in
//! that time looks the same from outside. So the answer has its own name (`Decision::LimitByTime`), and the message that
//! follows it leaves a finished conversation alone.
//!
//! Pure: the readings and the looks come in, nothing is read here. What was not seen counts for nothing.
use car_machine::hash::{hex, sha256};

use crate::cloud::Scope;
use crate::cloud_failure::Decision;
use crate::vocabulary::Verdict;

const DAY: i64 = 86400;
/// Two readings that agree and are further apart than this say nothing about the time between them.
pub const WATCHED: i64 = 600;
/// A closed time that opened for no longer than this goes on under its name.
pub const BLINK: i64 = 600;
/// A reading this much older than the last one is dropped. An older one means that the clock went back.
pub const LATE: i64 = 120;
/// The widest gap between the last open and the first closed reading that may stand for the moment of closing.
pub const CLOSING: i64 = 120;
/// How old the open reading and the second look may be when the conversation is claimed.
pub const READING_AGE: i64 = 30;
pub const LOOK_AGE: i64 = 60;
/// The least time between the two looks.
pub const APART: i64 = 60;
/// How long after the opening a conversation is still continued, and how far back anything is considered.
pub const AFTER_OPENING: i64 = DAY;
pub const HORIZON: i64 = 8 * DAY;
pub const SPANS: usize = 64;
/// What the picker's age and our clock may differ by without a contradiction.
const DRIFT: i64 = 120;

/// The account with its workspace, and the Codex home, that a reading or a look belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    scope: String,
    home: String,
}

impl Owner {
    pub fn new(scope: &Scope, home: &str) -> Option<Self> {
        if home.is_empty() {
            return None;
        }
        let data = [b"cloud-home-v1\0".as_slice(), home.as_bytes()].concat();
        Self::stored(scope.digest(), &hex(&sha256(&data)))
    }
    pub fn stored(scope: &str, home: &str) -> Option<Self> {
        [scope, home]
            .iter()
            .all(|s| {
                s.len() == 64
                    && s.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            .then(|| Self {
                scope: scope.into(),
                home: home.into(),
            })
    }
    pub fn scope(&self) -> &str {
        &self.scope
    }
    pub fn home(&self) -> &str {
        &self.home
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Usage {
    Open,
    Closed,
    /// Credits, or a spending limit: work may have gone on, or stopped, for a reason that is not the allowance.
    Paid,
}

impl Usage {
    /// Of the ordinary allowance alone, never of another bucket: its fullest window and Codex's own word whether it may be
    /// used. Of every bucket: whether any has credits, and whether any is at a spending limit. The word comes late (100 % was seen with a yes, and the message sent then
    /// failed), so either one closes. None is a reading that says nothing and is not kept.
    pub fn of(
        percent: Option<f64>,
        allowed: Option<bool>,
        credits: Option<bool>,
        spending: bool,
    ) -> Option<Self> {
        if spending {
            return Some(Self::Paid);
        }
        let percent = percent.filter(|p| p.is_finite() && *p >= 0.0);
        match (credits?, allowed, percent) {
            (true, ..) => Some(Self::Paid),
            (_, Some(false), _) => Some(Self::Closed),
            (.., Some(p)) if p >= 100.0 => Some(Self::Closed),
            (_, Some(true), Some(_)) => Some(Self::Open),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub owner: Owner,
    pub usage: Usage,
    pub at: i64,
}

/// Readings that agreed, none further than [`WATCHED`] from the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub owner: Owner,
    pub usage: Usage,
    pub from: i64,
    pub until: i64,
}

/// Where the closed time that begins at `first` ends: one owner's closed readings, and between two of them open ones for
/// no longer than [`BLINK`]. What is refused in so short an opening was not back.
fn closed_until(spans: &[Span], first: usize) -> usize {
    let mut end = first + 1;
    for (n, span) in spans.iter().enumerate().skip(end) {
        if span.owner != spans[first].owner {
            break;
        }
        match span.usage {
            Usage::Open => {}
            Usage::Closed if n == end || span.from - spans[end - 1].until <= BLINK => end = n + 1,
            _ => break,
        }
    }
    end
}

/// The closed times of an owner, each from its first span up to but not including the second.
fn closed_times<'a>(
    spans: &'a [Span],
    owner: &'a Owner,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let mut start = 0;
    std::iter::from_fn(move || {
        let closed = |s: &Span| s.usage == Usage::Closed && s.owner == *owner;
        let first = start + spans[start..].iter().position(closed)?;
        start = closed_until(spans, first);
        Some((first, start))
    })
}

/// What usage was, as far as it was read. The closed time a conversation belongs to is named by its first closed
/// reading, so this has to outlive a restart of the watcher.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    spans: Vec<Span>,
    /// Until when something else kept the messages back: the pause near a limit, or quiet hours. Kept with the readings.
    held: i64,
}

impl History {
    pub fn stored(spans: Vec<Span>) -> Option<Self> {
        let each = spans.iter().all(|s| 0 < s.from && s.from <= s.until);
        let order = spans.windows(2).all(|pair| pair[0].until <= pair[1].from);
        (spans.len() <= SPANS && each && order).then_some(Self { spans, held: 0 })
    }
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }
    pub fn held_until(self, held: i64) -> Self {
        Self {
            held: held.max(self.held),
            ..self
        }
    }
    pub fn held_through(&self) -> i64 {
        self.held
    }
    /// Whether the day after the opening is over. It begins when the messages may go.
    pub fn late(&self, opened_at: i64, now: i64) -> bool {
        now - opened_at.max(self.held) > AFTER_OPENING
    }

    /// What usage was at the last reading, if it was this owner's.
    pub fn last(&self, owner: &Owner) -> Option<Usage> {
        let last = self.spans.last().filter(|s| s.owner == *owner)?;
        Some(last.usage)
    }
    /// The name of the closed time that still lasts.
    pub fn closing(&self, owner: &Owner) -> Option<i64> {
        closed_times(&self.spans, owner)
            .find(|(_, end)| *end == self.spans.len())
            .map(|(first, _)| self.spans[first].from)
    }
    /// The first open reading after the last closed time that ended.
    pub fn opening(&self, owner: &Owner) -> Option<i64> {
        self.spans.windows(2).rev().find_map(|pair| {
            let same = pair.iter().all(|s| s.owner == *owner);
            let usage = (pair[0].usage, pair[1].usage);
            (same && usage == (Usage::Closed, Usage::Open)).then_some(pair[1].from)
        })
    }

    pub fn read(&mut self, reading: Reading) {
        let Reading { owner, usage, at } = reading;
        if at <= 0 {
            return;
        }
        if let Some(last) = self.spans.last().filter(|last| at < last.until) {
            // Two readings that ended in the other order, or a clock that was set by a little.
            if last.until - at <= LATE {
                return;
            }
            // The clock went back: no time kept so far can be compared with the ones to come.
            self.spans.clear();
        }
        match self.spans.last_mut() {
            Some(last)
                if last.owner == owner && last.usage == usage && at - last.until <= WATCHED =>
            {
                last.until = at;
            }
            _ => self.spans.push(Span {
                owner,
                usage,
                from: at,
                until: at,
            }),
        }
        // A closed time leaves together with what stood before it. A part of it would carry another name, and what
        // stood before it may forbid it.
        while self
            .spans
            .first()
            .is_some_and(|s| self.spans.len() > SPANS || s.until < at - HORIZON)
        {
            let gone = match self.spans.as_slice() {
                [first, ..] if first.usage == Usage::Closed => closed_until(&self.spans, 0),
                [_, second, ..] if second.usage == Usage::Closed => closed_until(&self.spans, 1),
                _ => 1,
            };
            self.spans.drain(..gone);
        }
    }
}

/// A time as the picker shows it, in seconds: the printed one read as UTC, None where it is not printed to the second,
/// and the age beside it as the seconds it can stand for, from the first up to but not including the second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub printed: Option<i64>,
    pub age: Option<(i64, i64)>,
}

impl Shown {
    /// Whether the printed time is UTC. The age is most likely taken from this same PC's clock and moves with it, so a
    /// clock that is wrong is not seen here, and no usage reply has the server's time to hold it against. An age in days
    /// cannot tell an hour from the next, so it proves nothing.
    fn meets(&self, at: i64) -> Option<bool> {
        let (printed, (least, most)) = (self.printed?, self.age?);
        let gone = at - printed;
        if gone < least - DRIFT || gone >= most + DRIFT {
            return Some(false);
        }
        (most - least <= 3600 && (least..most).contains(&gone)).then_some(true)
    }
}

/// One conversation in one reading of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look<'a> {
    pub owner: &'a Owner,
    pub thread: &'a str,
    pub updated: Shown,
    /// Another time of the same reading, young enough to show that the printed ones are UTC.
    pub witness: Option<Shown>,
    /// None: the list does not say. The sender asks again.
    pub running: Option<bool>,
    pub at: i64,
}

/// Why nothing is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Running,
    /// No time to the second.
    Rounded,
    /// A time in the future, another time zone, or nothing that shows the zone.
    Clock,
    Moved,
    Unsettled,
    Stale,
    /// No reading ever said the allowance was used up.
    NeverClosed,
    /// The last activity is in no time that is known to have been closed.
    Outside,
    StillClosed,
    Credits,
    OtherAccount,
}

impl Hold {
    pub const fn decision(self) -> Decision {
        match self {
            Self::Running => Decision::Active,
            _ => Decision::InsufficientEvidence,
        }
    }
}

/// A conversation that last changed in a closed time. Only the rule makes one. It is worth a waiting row, not a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    scope: String,
    thread: String,
    updated_at: i64,
    closed_at: i64,
    opened_at: Option<i64>,
}

impl Stopped {
    pub const fn decision(&self) -> Decision {
        Decision::LimitByTime
    }
    /// `Scope::digest` of the account it was read under.
    pub fn scope(&self) -> &str {
        &self.scope
    }
    pub fn thread(&self) -> &str {
        &self.thread
    }
    pub fn updated_at(&self) -> i64 {
        self.updated_at
    }
    /// The first closed reading. It names the closed time.
    pub fn closed_at(&self) -> i64 {
        self.closed_at
    }
    /// The first open reading after it: seen, never the reset that was announced.
    pub fn opened_at(&self) -> Option<i64> {
        self.opened_at
    }
}

/// The same, seen twice unchanged and with usage back. Good for one claim, for as long as it is fresh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    stopped: Stopped,
    opened_at: i64,
    looked_at: i64,
    read_at: i64,
}

impl Due {
    pub fn stopped(&self) -> &Stopped {
        &self.stopped
    }
    pub fn opened_at(&self) -> i64 {
        self.opened_at
    }
    pub fn fresh(&self, now: i64) -> bool {
        (0..=READING_AGE).contains(&(now - self.read_at))
            && (0..=LOOK_AGE).contains(&(now - self.looked_at))
    }
}

/// The rule as this build ships it. Whether a turn that is running at the limit is cut there was never measured. Until a
/// measurement passed, the minutes around the closing are not used: a turn that ended by itself just before it would look
/// the same.
pub const RULE: Rule = Rule { cut: None };

pub struct Rule {
    cut: Option<Verdict>,
}

impl Rule {
    /// Whether it finds what the switch promises: a turn that the closing itself cut off. Most of them stopped before the
    /// first closed reading, so without that measurement the capability is not offered.
    pub(crate) const fn finds_cuts(&self) -> bool {
        matches!(self.cut, Some(Verdict::Pass))
    }

    /// The closed time `updated` lies in: its first reading, and the first open one after it.
    pub(crate) fn closed(
        &self,
        history: &History,
        owner: &Owner,
        updated: i64,
    ) -> Result<(i64, Option<i64>), Hold> {
        let spans = history.spans();
        let mut hold = Hold::NeverClosed;
        for (first, end) in closed_times(spans, owner) {
            hold = Hold::Outside;
            let since = spans[first].from;
            let before = spans[..first].last().filter(|s| s.owner == *owner);
            let at_the_closing = self.cut == Some(Verdict::Pass)
                && before.is_some_and(|s| {
                    s.usage == Usage::Open
                        && since - s.until <= CLOSING
                        && s.until < updated
                        && updated < since
                });
            if !at_the_closing
                && !spans[first..end]
                    .iter()
                    .any(|s| s.usage == Usage::Closed && (s.from..=s.until).contains(&updated))
            {
                continue;
            }
            let after = &spans[end..];
            if after.iter().any(|s| s.owner != *owner) {
                return Err(Hold::OtherAccount);
            }
            // Credits from before it were read as gone by its first reading. Later ones may have carried work on, and pay
            // for the message.
            if after.iter().any(|s| s.usage == Usage::Paid) {
                return Err(Hold::Credits);
            }
            return Ok((since, after.first().map(|s| s.from)));
        }
        Err(hold)
    }

    /// One look, usage back or not.
    pub fn stopped(&self, history: &History, look: &Look<'_>) -> Result<Stopped, Hold> {
        if look.running == Some(true) {
            return Err(Hold::Running);
        }
        let updated_at = look.updated.printed.ok_or(Hold::Rounded)?;
        if updated_at > look.at
            || [Some(look.updated), look.witness]
                .iter()
                .flatten()
                .any(|shown| shown.meets(look.at) == Some(false))
        {
            return Err(Hold::Clock);
        }
        let (closed_at, opened_at) = self.closed(history, look.owner, updated_at)?;
        Ok(Stopped {
            scope: look.owner.scope().into(),
            thread: look.thread.into(),
            updated_at,
            closed_at,
            opened_at,
        })
    }

    /// Two looks, the second after the opening and right before the claim, and an open reading just as fresh.
    pub fn due(
        &self,
        history: &History,
        first: &Look<'_>,
        second: &Look<'_>,
        now: i64,
    ) -> Result<Due, Hold> {
        let stopped = self.stopped(history, second)?;
        if first.owner != second.owner {
            return Err(Hold::OtherAccount);
        }
        if first.running == Some(true) {
            return Err(Hold::Running);
        }
        if first.thread != second.thread || first.updated.printed != second.updated.printed {
            return Err(Hold::Moved);
        }
        if second.at - first.at < APART {
            return Err(Hold::Unsettled);
        }
        let shown = |look: &Look<'_>| {
            [Some(look.updated), look.witness].map(|time| time.and_then(|t| t.meets(look.at)))
        };
        let zones = [shown(first), shown(second)].concat();
        if zones.contains(&Some(false)) || !zones.contains(&Some(true)) {
            return Err(Hold::Clock);
        }
        let last = history.spans().last().ok_or(Hold::NeverClosed)?;
        let opened_at = stopped
            .opened_at
            .filter(|_| last.usage == Usage::Open)
            .ok_or(Hold::StillClosed)?;
        let due = Due {
            stopped,
            opened_at,
            looked_at: second.at,
            read_at: last.until,
        };
        if second.at < opened_at || history.late(opened_at, now) || !due.fresh(now) {
            return Err(Hold::Stale);
        }
        Ok(due)
    }
}

#[cfg(test)]
mod tests;
