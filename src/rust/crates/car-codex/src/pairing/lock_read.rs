//! One conversation lock check. A mixed answer can nominate a candidate for
//! verification, but never supplies either of the two required clean reads.
use super::*;
use std::time::Duration;

const PAUSE: Duration = Duration::from_millis(100);
// Bound extra work by the launch check's usage freshness window.
const WINDOW: f64 = 30.0;

/// Whether an answer about a lock came after the ceiling, counted from before its first question.
pub(crate) fn answered_late(system: &dyn System, start: f64) -> bool {
    !(0.0..WINDOW).contains(&(system.monotonic() - start))
}

pub(super) struct Look<'a> {
    pub system: &'a dyn System,
    pub rows: &'a [Value],
    index: Option<usize>,
    pub locks: &'a [String],
    pub users: Vec<Value>,
    start: f64,
}

impl<'a> Look<'a> {
    pub fn new(system: &'a dyn System, rows: &'a [Value], locks: &'a [String]) -> Result<Self> {
        let start = system.monotonic();
        let users = system.resource_users(locks)?;
        let index = match users.as_slice() {
            [_] => Some(0),
            _ if locks.len() == 1 => candidate(system, rows, &users),
            _ => None,
        };
        Ok(Self {
            system,
            rows,
            index,
            locks,
            users,
            start,
        })
    }

    /// Every answer read here has one ceiling, from before the first question to the end of whatever was asked
    /// about it. Windows' synchronous query cannot be interrupted, so a late answer is discarded instead.
    pub fn late(&self) -> bool {
        answered_late(self.system, self.start)
    }

    pub fn candidate(&self) -> Option<&Value> {
        self.index.map(|i| &self.users[i])
    }

    pub fn confirm(&self) -> Result<bool> {
        let Some(user) = self.candidate() else {
            return Ok(false);
        };
        // The first answer alone can use the time up. Do not wait for another.
        if self.late() {
            return Ok(false);
        }
        let only = std::slice::from_ref(user);
        let needed = if self.users.len() == 1 {
            let second = self.system.resource_users(self.locks)?;
            if second == only {
                return Ok(!self.late());
            }
            if second.len() < 2
                || self.locks.len() != 1
                || candidate(self.system, self.rows, &second).map(|i| &second[i]) != Some(user)
            {
                return Ok(false);
            }
            1
        } else {
            2
        };
        // Budget the remaining calls at the measured cost.
        let elapsed = || self.system.monotonic() - self.start;
        let fits = |left: i32, pause: f64| {
            let used = elapsed();
            (0.0..WINDOW).contains(&used) && used * 3.0 / f64::from(3 - left) + pause < WINDOW
        };
        if !fits(needed, PAUSE.as_secs_f64()) {
            return Ok(false);
        }
        self.system.pause_lock_read(PAUSE);
        for left in (1..=needed).rev() {
            if !fits(left, 0.) || self.system.resource_users(self.locks)? != only {
                return Ok(false);
            }
        }
        Ok(!self.late())
    }
}

// Named inventory omits unrelated programs. Read each live image and
// creation time, including our own. Renamed signed writers count too.
fn candidate(system: &dyn System, rows: &[Value], users: &[Value]) -> Option<usize> {
    let mut engine = None;
    for (i, user) in users.iter().enumerate() {
        let pid = index(user, "pid").ok()?;
        let live = system.process_identity(pid).ok()?;
        let Born::At(time) = born(user) else {
            return None;
        };
        if field(&live, "pid") != pid || field(&live, "created") != time {
            return None;
        }
        let path = path_text(&live)?;
        if !std::path::Path::new(&path).is_absolute() {
            return None;
        }
        let mut listed = rows.iter().filter(|r| field(r, "pid") == pid);
        let row = listed.next();
        if let Some(row) = row
            && (listed.next().is_some()
                || field(row, "created") != time
                || lower(&path_text(row)?) != lower(&path))
        {
            return None;
        }
        let official = if named_codex(&path) {
            true
        } else {
            match system.signer(&path) {
                Err(Some("unsigned")) => false,
                Ok(name) if name == OPENAI_SIGNER => true,
                Ok(name) if !name.is_empty() => {
                    let identity = system
                        .signer_identity(&path)
                        .ok()
                        .filter(|id| !id.is_empty())?;
                    app_signed_by(system, &identity)
                }
                _ => return None,
            }
        };
        if official {
            if engine.replace(i).is_some() {
                return None;
            }
        } else if row.is_some_and(outside::packaged)
            || package_file(system, &path)
            || crate::paths::name_of(&path).eq_ignore_ascii_case("ChatGPT.exe")
        {
            return None;
        }
    }
    engine
}
