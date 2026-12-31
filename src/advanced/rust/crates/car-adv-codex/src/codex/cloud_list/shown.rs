//! What a conversation's open row says of its times, as numbers. The printed time has no zone beside it, so it goes on with
//! the age, and with the youngest time of the same reading: together they let the rule check that it is UTC.
use super::number;
use car_adv_policy::cloud_time::{Hold, Look, Owner, Shown};

/// The two times of an open row. None: the row does not show it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Times {
    created: Option<Shown>,
    updated: Option<Shown>,
}

impl Times {
    /// `next(label)`: the rest of the coming line, where it begins with the label. None: a time in a form nobody measured.
    pub(super) fn read(mut next: impl FnMut(&str) -> Option<String>) -> Option<Self> {
        let mut told = |label| match next(label) {
            Some(text) => read(text.trim()).map(Some),
            None => Some(None),
        };
        Some(Self {
            created: told("Created:")?,
            updated: told("Updated:")?,
        })
    }
}

/// Why a row makes no look at its conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Less {
    /// The row shows no time of the last activity.
    Untimed,
    /// It shows an age alone, or a time without its seconds.
    Rounded,
    /// The reading has no such conversation.
    Unlisted,
}

impl Less {
    /// The rule's own word for it. None: there is nothing to judge.
    pub const fn hold(self) -> Option<Hold> {
        match self {
            Self::Untimed | Self::Rounded => Some(Hold::Rounded),
            Self::Unlisted => None,
        }
    }
}

/// One conversation of one reading: its id and its times, no title and no other text.
#[derive(Clone, PartialEq, Eq)]
pub struct Listed {
    thread: String,
    times: Times,
    at: i64,
}

impl std::fmt::Debug for Listed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Listed")
    }
}

impl Listed {
    pub(super) fn new(thread: String, times: Times, at: i64) -> Self {
        Self { thread, times, at }
    }

    pub fn thread(&self) -> &str {
        &self.thread
    }
    pub fn created(&self) -> Option<Shown> {
        self.times.created
    }
    pub fn updated(&self) -> Option<Shown> {
        self.times.updated
    }
    /// When the picker was started. It read the list after that, so what the row says is at least as new.
    pub fn at(&self) -> i64 {
        self.at
    }

    /// The rule's look at this conversation, with `among` as the rows of the same reading.
    pub fn look<'a>(&'a self, owner: &'a Owner, among: &[Listed]) -> Result<Look<'a>, Less> {
        let updated = self.times.updated.ok_or(Less::Untimed)?;
        if updated.printed.is_none() {
            return Err(Less::Rounded);
        }
        let witness = among
            .iter()
            .filter(|row| row.at == self.at)
            .chain([self])
            .flat_map(|row| [row.times.updated, row.times.created])
            .flatten()
            .filter(|time| time.printed.is_some())
            .min_by_key(|time| time.age);
        Ok(Look {
            owner,
            thread: &self.thread,
            updated,
            witness,
            // No row says whether a turn is running.
            running: None,
            at: self.at,
        })
    }
}

impl super::Census {
    /// Every conversation of this reading with its look, as `cloud_course::Course::listed` takes them. [`Census::look`]
    /// names the reason where there is none.
    pub fn seen<'a>(&'a self, owner: &'a Owner) -> Vec<(&'a str, Option<Look<'a>>)> {
        let look = |row: &'a Listed| (row.thread(), row.look(owner, &self.rows).ok());
        self.rows.iter().map(look).collect()
    }

    pub fn look<'a>(&'a self, owner: &'a Owner, thread: &str) -> Result<Look<'a>, Less> {
        let row = self.rows.iter().find(|row| row.thread == thread);
        row.ok_or(Less::Unlisted)?.look(owner, &self.rows)
    }
}

pub(in crate::codex) fn clock() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// "45 seconds ago · 2026-12-29 9:45:45 PM". The age stands for every second it could have been rounded down from.
fn read(text: &str) -> Option<Shown> {
    let (relative, absolute) = match text.split_once(" ago · ") {
        Some((relative, absolute)) => (relative, Some(absolute)),
        None => (text.strip_suffix(" ago")?, None),
    };
    let (amount, unit) = relative.split_once(' ')?;
    let amount = i64::try_from(number(amount)?).ok()?;
    // The shortest and the longest a unit can be.
    let (short, long) = match unit.strip_suffix('s').unwrap_or(unit) {
        "second" => (1, 1),
        "minute" => (60, 60),
        "hour" => (3600, 3600),
        "day" => (86400, 86400),
        "week" => (7 * 86400, 7 * 86400),
        "month" => (28 * 86400, 31 * 86400),
        "year" => (365 * 86400, 366 * 86400),
        _ => return None,
    };
    Some(Shown {
        printed: match absolute {
            Some(text) => printed(text)?,
            None => None,
        },
        age: Some((
            amount.checked_mul(short)?,
            amount.checked_add(1)?.checked_mul(long)?,
        )),
    })
}

/// The printed time as if it were UTC. Some(None): a time of day without its seconds.
fn printed(text: &str) -> Option<Option<i64>> {
    let (rest, noon) = match text.strip_suffix(" AM") {
        Some(rest) => (rest, 0),
        None => (text.strip_suffix(" PM")?, 12),
    };
    let (day, clock) = rest.rsplit_once(' ')?;
    let part = |text: &str, width: usize, from: usize, to: usize| {
        let n = number(text).filter(|n| text.len() == width && (from..=to).contains(n))?;
        i64::try_from(n).ok()
    };
    let (year, rest) = day.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    let year = part(year, 4, 2000, 9999)?;
    let month = part(month, 2, 1, 12)?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        2 => 28 + usize::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let day = part(day, 2, 1, length)?;
    let (hour, rest) = clock.split_once(':')?;
    let hour = part(hour, 1, 1, 9).or_else(|| part(hour, 2, 10, 12))? % 12 + noon;
    let (minute, second) = match rest.split_once(':') {
        Some((minute, second)) => (minute, Some(part(second, 2, 0, 59)?)),
        None => (rest, None),
    };
    let minute = part(minute, 2, 0, 59)?;
    // Days since 1970-01-01, counted in years that begin in March.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(second.map(|second| days * 86400 + hour * 3600 + minute * 60 + second))
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_adv_policy::cloud::Scope;

    const AT: i64 = 1_798_580_745; // 2026-12-29 21:45:45
    const ID: &str = "11111111-2222-8333-a444-555555555555";

    fn times(created: Option<&str>, updated: Option<&str>) -> Option<Times> {
        Times::read(|label| {
            let text = if label == "Created:" {
                created
            } else {
                updated
            };
            text.map(str::to_owned)
        })
    }
    fn listed(id: &str, created: Option<&str>, updated: Option<&str>) -> Listed {
        Listed::new(id.into(), times(created, updated).unwrap(), AT + 50)
    }

    #[test]
    fn a_time_is_read_to_the_second_as_it_is_printed() {
        for (text, printed, age) in [
            ("45 seconds ago · 2026-12-29 9:45:45 PM", Some(AT), (45, 46)),
            ("1 minute ago · 2026-12-29 9:45:45 PM", Some(AT), (60, 120)),
            (
                "4 hours ago · 2026-12-29 12:00:00 AM",
                Some(1_798_502_400),
                (14400, 18000),
            ),
            (
                "1 day ago · 2026-12-29 12:00:01 PM",
                Some(1_798_545_601),
                (86400, 172800),
            ),
            (
                "2 weeks ago · 2028-02-29 1:00:00 AM",
                Some(1_835_398_800),
                (1209600, 1814400),
            ),
            ("1 month ago", None, (2_419_200, 5_356_800)),
            ("2 hours ago · 2026-12-29 9:45 PM", None, (7200, 10800)),
            ("2 hours ago", None, (7200, 10800)),
        ] {
            let age = Some(age);
            assert_eq!(read(text), Some(Shown { printed, age }), "{text}");
        }
        for text in [
            "",
            "just now",
            "yesterday",
            "2 fortnights ago",
            "-1 hours ago",
            "2 hours ago · yesterday",
            "1 hour ago · 2026-12-29 00:22:00 AM",
            "1 minute ago · 2026-12-29 2:90:00 PM",
            "unknown ago · text: AM",
            "2 hours ago · 2026-12-29 21:45:45",
            "2 hours ago · 2026-12-29 21:45:45 PM",
            "2 hours ago · 2026-12-29 0:45:45 PM",
            "2 hours ago · 2026-12-29 09:45:45 PM",
            "2 hours ago · 2026-02-29 9:45:45 PM",
            "2 hours ago · 2026-12-29 9:45:60 PM",
            "2 hours ago · 2026-12-29 9:5:45 PM",
            "2 hours ago · 1999-13-01 1:00:00 AM",
            "2 hours ago · 26-12-29 9:45:45 PM",
            "99999999999999999999 hours ago",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_row_that_shows_less_says_so_and_makes_no_look() {
        let owner = Owner::new(&Scope::new("viewer", "workspace").unwrap(), "home").unwrap();
        let whole = "4 hours ago · 2026-12-29 5:07:53 PM";
        for (updated, less) in [
            (None, Less::Untimed),
            (Some("4 hours ago"), Less::Rounded),
            (Some("4 hours ago · 2026-12-29 5:07 PM"), Less::Rounded),
        ] {
            let row = listed(ID, Some(whole), updated);
            assert_eq!(row.look(&owner, &[]).unwrap_err(), less);
            assert_eq!(less.hold(), Some(Hold::Rounded));
        }
        assert!(times(Some("sometime"), Some(whole)).is_none());
        // Created is not needed.
        let row = listed(ID, None, Some(whole));
        assert_eq!(row.created(), None);
        let look = row.look(&owner, &[]).unwrap();
        assert_eq!(
            (look.updated, look.witness),
            (row.updated().unwrap(), row.updated())
        );
        let census = super::super::Census {
            rows: vec![row],
            coverage: super::super::Coverage::Complete,
        };
        let seen = census.seen(&owner);
        assert!(matches!(&seen[..], [(_, Some(look))] if look.thread == census.rows[0].thread()));
        assert_eq!(census.look(&owner, "other").unwrap_err(), Less::Unlisted);
        assert_eq!(Less::Unlisted.hold(), None);
        assert!(!format!("{census:?}{:?}", census.rows).contains(ID));
    }

    #[test]
    fn the_youngest_time_of_the_same_reading_is_the_witness() {
        let owner = Owner::new(&Scope::new("viewer", "workspace").unwrap(), "home").unwrap();
        let old = "3 days ago · 2026-12-26 9:45:45 PM";
        let young = "45 seconds ago · 2026-12-29 9:45:45 PM";
        let row = listed(ID, Some(old), Some(old));
        let mut other = listed("other", Some(old), Some(young));
        let look = row.look(&owner, std::slice::from_ref(&other)).unwrap();
        assert_eq!(look.witness, other.updated());
        assert_eq!((look.thread, look.at, look.running), (ID, AT + 50, None));
        // Of another reading, or an age alone, it shows nothing.
        other.at -= 1;
        assert_eq!(row.look(&owner, &[other]).unwrap().witness, row.updated());
        let bare = listed("other", None, Some("1 second ago"));
        assert_eq!(row.look(&owner, &[bare]).unwrap().witness, row.updated());
    }
}
