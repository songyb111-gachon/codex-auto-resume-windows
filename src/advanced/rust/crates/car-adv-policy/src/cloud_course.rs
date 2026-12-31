//! What comes next for the Cloud conversations that stand still since usage was used up: when usage is read, when the list
//! is looked at, and the order from there to one message. The caller does each step and says how it went, then asks again.
//!
//! What must outlive a restart is in the store: the readings, and one row for each conversation and closed time. The rest
//! is memory. Losing it costs another look, never another message: a row in flight that this memory does not know belongs
//! to a process that is gone, and it is settled before anything else.
use std::collections::HashMap;

use crate::cloud_time::{
    AFTER_OPENING, APART, BLINK, Due, History, Hold, LOOK_AGE, Look, Owner, READING_AGE, RULE,
    Shown, Stopped, Usage,
};

/// From this percentage on the closing may come any minute.
pub const NEAR: f64 = 95.0;
/// Seconds between two readings: near the limit and right after an opening, which may be a short one, while closed, and else. Each is a little under its round number, so that
/// a reading that took its time still joins the one before it. A reading that failed is tried again after `READ_FAILED`.
pub const READ_NEAR: i64 = 55;
pub const READ_CLOSED: i64 = 280;
pub const READ_OPEN: i64 = 540;
pub const READ_FAILED: i64 = 60;
/// While closed the list only shows what waits, so it is looked at soon after the closing and seldom after that. The look
/// after the opening is the one that counts. Where it stayed partial it is repeated for an hour.
pub const LIST_AFTER: i64 = 300;
pub const LIST_CLOSED: i64 = 3600;
pub const LIST_PARTIAL: i64 = 600;
/// The store refuses a claim this soon after the last one.
pub const BETWEEN: i64 = 150;
/// A claimed row that was not handed to the sender by then is not sent any more.
pub const HANDED_WITHIN: i64 = 60;
const TRY_AGAIN: i64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Waiting,
    Claimed,
    /// Its turn began.
    Following,
    Ended,
}

/// A row of the store, of the account that is signed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub id: &'a str,
    pub thread: &'a str,
    pub updated_at: i64,
    pub closed_at: i64,
    pub claimed_at: Option<i64>,
    pub place: Place,
}

pub struct World<'a> {
    /// The switch is on and the capability is offered.
    pub armed: bool,
    /// None: who is signed in is not proved yet. A reading proves it. Its home is the default Codex home: the history is one,
    /// and the readings of a second home in turn would leave no closed time whole.
    pub owner: Option<&'a Owner>,
    pub history: &'a History,
    pub rows: &'a [Row<'a>],
    pub now: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Hold(Hold),
    /// Not in a whole list any more.
    Gone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Not even a reading.
    Nothing,
    Recover,
    Read,
    List,
    /// The search for this one conversation.
    Look {
        id: String,
        thread: String,
    },
    Claim {
        id: String,
        due: Due,
    },
    Send {
        id: String,
    },
    /// Claimed and never handed over. Nothing says what became of it.
    Settle {
        id: String,
    },
    Wait {
        until: i64,
    },
}

impl Next {
    /// The capability's journal word for a step the store does not write itself.
    pub const fn word(&self) -> Option<&'static str> {
        match self {
            Self::Look { .. } => Some("checking"),
            Self::Send { .. } => Some("launching"),
            _ => None,
        }
    }
}

/// What a look at the list or at one conversation means for the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Keep(Stopped),
    Cancel { id: String, why: Why },
}

#[derive(Clone, Debug)]
struct Kept {
    owner: Owner,
    updated: Shown,
    witness: Option<Shown>,
    at: i64,
}

impl Kept {
    fn of(look: &Look<'_>) -> Self {
        Self {
            owner: look.owner.clone(),
            updated: look.updated,
            witness: look.witness,
            at: look.at,
        }
    }
    fn look<'a>(&'a self, thread: &'a str) -> Look<'a> {
        Look {
            owner: &self.owner,
            thread,
            updated: self.updated,
            witness: self.witness,
            running: None,
            at: self.at,
        }
    }
}

/// What this process knows of one conversation.
#[derive(Clone, Debug, Default)]
struct Known {
    first: Option<Kept>,
    second: Option<Kept>,
    tries: u32,
    tried_at: i64,
}

#[derive(Clone, Copy, Debug)]
struct Tried {
    at: i64,
    kept: bool,
    percent: Option<f64>,
}

/// One process's memory. Made anew at a start and when the switch is turned on.
#[derive(Clone, Debug, Default)]
pub struct Course {
    read: Option<Tried>,
    listed: Option<(i64, bool)>,
    known: HashMap<String, Known>,
    /// The row this process claimed, and whether the sender has it.
    mine: Option<(String, bool)>,
}

impl Course {
    /// When usage is read again.
    pub fn reading_due(&self, owner: Option<&Owner>, history: &History) -> i64 {
        let Some(read) = self.read else { return 0 };
        let last = owner.and_then(|owner| history.last(owner));
        let opened = owner.and_then(|owner| history.opening(owner));
        read.at
            + match last {
                _ if !read.kept => READ_FAILED,
                Some(Usage::Closed) => READ_CLOSED,
                _ if read.percent.is_some_and(|p| p >= NEAR) => READ_NEAR,
                Some(Usage::Open) if opened.is_some_and(|at| read.at - at < BLINK) => READ_NEAR,
                _ => READ_OPEN,
            }
    }

    /// When the whole list is looked at again. None: nothing in it could be waiting.
    pub fn list_due(&self, owner: &Owner, history: &History, now: i64) -> Option<i64> {
        let since = |from: i64| self.listed.filter(|(at, _)| *at >= from);
        match history.last(owner)? {
            Usage::Closed => {
                let closed = history.closing(owner)?;
                Some(since(closed).map_or(closed + LIST_AFTER, |(at, _)| at + LIST_CLOSED))
            }
            Usage::Open => {
                let opened = history.opening(owner)?;
                if now - opened > AFTER_OPENING {
                    return None;
                }
                match since(opened) {
                    None => Some(opened),
                    Some((at, false)) if at < opened + LIST_CLOSED => Some(at + LIST_PARTIAL),
                    Some(_) => None,
                }
            }
            Usage::Paid => None,
        }
    }

    pub fn next(&self, world: &World<'_>) -> Next {
        let &World {
            history, rows, now, ..
        } = world;
        if !world.armed {
            return Next::Nothing;
        }
        let flying = |row: &&Row<'_>| matches!(row.place, Place::Claimed | Place::Following);
        let mine = self.mine.as_ref().and_then(|(id, handed)| {
            let row = rows.iter().filter(flying).find(|row| row.id == id)?;
            Some((row, *handed))
        });
        match mine {
            None if rows.iter().any(|row| flying(&row)) => return Next::Recover,
            Some((row, false)) if row.place == Place::Claimed => {
                let id = row.id.to_owned();
                let age = now - row.claimed_at.unwrap_or(0);
                return if (0..=HANDED_WITHIN).contains(&age) {
                    Next::Send { id }
                } else {
                    Next::Settle { id }
                };
            }
            _ => {}
        }
        // A clock that went back waits for nothing.
        let mut read = self.reading_due(world.owner, history);
        if self.read.is_some_and(|read| read.at > now) {
            read = now;
        }
        let Some(owner) = world.owner else {
            return if now >= read {
                Next::Read
            } else {
                Next::Wait { until: read }
            };
        };
        let waiting = || rows.iter().filter(|row| row.place == Place::Waiting);
        let last_claim = rows.iter().filter_map(|row| row.claimed_at).max();
        let free = last_claim.map_or(0, |at| at + BETWEEN);
        let open = mine.is_none() && history.last(owner) == Some(Usage::Open);
        let mut look = None;
        for row in waiting().filter(|_| open) {
            let known = self.known.get(row.thread);
            let first = known.and_then(|known| known.first.as_ref());
            let second = known.and_then(|known| known.second.as_ref());
            if let (Some(first), Some(second)) = (first, second)
                && now >= free
                && (0..=LOOK_AGE).contains(&(now - second.at))
            {
                let looks = (first.look(row.thread), second.look(row.thread));
                match RULE.due(history, &looks.0, &looks.1, now) {
                    Ok(due) => {
                        let id = row.id.to_owned();
                        return Next::Claim { id, due };
                    }
                    // The look is good and the reading too old for it.
                    Err(Hold::Stale) => {
                        let quiet = self.read.map_or(0, |read| read.at + READING_AGE / 3);
                        read = read.min(quiet.max(now));
                    }
                    Err(_) => {}
                }
            }
            let tries = known.filter(|known| known.tries != 0);
            let again = tries.map_or(0, |known| {
                known.tried_at + (TRY_AGAIN << (known.tries - 1).min(6))
            });
            let ready = first
                .map_or(0, |first| first.at + APART)
                .max(again)
                .max(free);
            if look.as_ref().is_none_or(|(at, _)| ready < *at) {
                look = Some((ready, row));
            }
        }
        if now >= read {
            return Next::Read;
        }
        let mut until = read;
        if mine.is_none()
            && let Some(at) = self.list_due(owner, history, now)
        {
            if now >= at || self.listed.is_some_and(|(at, _)| at > now) {
                return Next::List;
            }
            until = until.min(at);
        }
        if let Some((at, row)) = look {
            if now >= at {
                return Next::Look {
                    id: row.id.to_owned(),
                    thread: row.thread.to_owned(),
                };
            }
            until = until.min(at);
        }
        Next::Wait { until }
    }

    /// `Next::Read` was done. `kept`: it said something and is in the history.
    pub fn read(&mut self, at: i64, kept: bool, percent: Option<f64>) {
        self.read = Some(Tried { at, kept, percent });
    }

    /// `Next::List` was done. `at`: when it began. `whole`: no conversation is missing in it. Each conversation comes
    /// with the look its row made, or none. The world is the one of now.
    pub fn listed(
        &mut self,
        world: &World<'_>,
        at: i64,
        whole: bool,
        seen: &[(&str, Option<Look<'_>>)],
    ) -> Vec<Found> {
        self.listed = Some((at, whole));
        let mut found = Vec::new();
        for (_, look) in seen {
            if let Some(look) = look {
                self.judge(world, look, &mut found);
            }
        }
        if whole {
            let there = |thread: &str| seen.iter().any(|(name, _)| *name == thread);
            self.known.retain(|thread, _| there(thread));
            for row in world.rows {
                if row.place == Place::Waiting && !there(row.thread) {
                    found.push(Found::Cancel {
                        id: row.id.to_owned(),
                        why: Why::Gone,
                    });
                }
            }
        }
        found
    }

    /// `Next::Look` was done. None: the search did not name this one conversation, or its row made no look.
    pub fn looked(
        &mut self,
        world: &World<'_>,
        thread: &str,
        look: Option<&Look<'_>>,
    ) -> Vec<Found> {
        let mut found = Vec::new();
        let known = self.known.entry(thread.to_owned()).or_default();
        let first = known.first.clone();
        let same = |look: &&Look<'_>| {
            let same = |first: &Kept| {
                first.updated.printed == look.updated.printed && first.owner == *look.owner
            };
            first.as_ref().is_none_or(same)
        };
        if first.is_some() || look.is_none() {
            known.tries += 1;
            known.tried_at = world.now;
        }
        known.second = look.filter(same).filter(|_| first.is_some()).map(Kept::of);
        if let Some(look) = look {
            self.judge(world, look, &mut found);
        }
        found
    }

    /// `Next::Claim` was done, and whether the claim was committed.
    pub fn claimed(&mut self, id: &str, thread: &str, done: bool) {
        if done {
            self.mine = Some((id.to_owned(), false));
        }
        if let Some(known) = self.known.get_mut(thread) {
            known.second = None;
        }
    }

    /// Before the sender gets the row of `Next::Send`: after this it is never given to it again.
    pub fn handed(&mut self, id: &str) {
        self.mine = Some((id.to_owned(), true));
    }

    fn judge(&mut self, world: &World<'_>, look: &Look<'_>, found: &mut Vec<Found>) {
        let waiting = world
            .rows
            .iter()
            .filter(|row| row.place == Place::Waiting && row.thread == look.thread);
        let mut cancel = |id: &str, hold| {
            found.push(Found::Cancel {
                id: id.to_owned(),
                why: Why::Hold(hold),
            });
        };
        match RULE.stopped(world.history, look) {
            Ok(stopped) => {
                // It moved into another closed time, which has a row of its own.
                waiting
                    .filter(|row| row.closed_at != stopped.closed_at())
                    .for_each(|row| cancel(row.id, Hold::Moved));
                let known = self.known.entry(look.thread.to_owned()).or_default();
                let same = known.first.as_ref().is_some_and(|first| {
                    first.updated.printed == look.updated.printed && first.owner == *look.owner
                });
                if !same {
                    *known = Known {
                        first: Some(Kept::of(look)),
                        ..Known::default()
                    };
                }
                found.push(Found::Keep(stopped));
            }
            // What this look cannot tell, another one may.
            Err(Hold::Rounded | Hold::Clock | Hold::Running) => {}
            Err(hold) => {
                waiting.for_each(|row| cancel(row.id, hold));
                self.known.remove(look.thread);
            }
        }
    }
}

/// Whether a waiting row has lost what it stands on, or usage has been back for too long. The store asks it at each reading.
pub fn over(history: &History, owner: &Owner, row: &Row<'_>, now: i64) -> bool {
    match RULE.closed(history, owner, row.updated_at) {
        Ok((closed, opened)) => {
            closed != row.closed_at || opened.is_some_and(|at| now - at > AFTER_OPENING)
        }
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests;
