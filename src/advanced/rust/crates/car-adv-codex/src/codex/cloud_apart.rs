//! The Codex programs of the Cloud steps and a switch of the account, kept apart.
//!
//! Each of these programs reads the sign-in file and may write newer tokens of ITS account over it. So one begins only
//! while the saved accounts are held here, and a switch holds them from its first look to its end. A switch that comes
//! later finds the program in the list of processes and waits: it is not one of the servers a switch leaves out as its
//! own. The two readings of the account are such servers, so they hold the saved accounts until they are done.
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use car_codex::{pairing, system::System};
use car_machine::json::Value;
use car_platform::spawn::{Child, Spawn, SpawnError};

use super::live_profiles::live_profiles;
use super::swap::{locked, unmoved};
use crate::profiles::Profiles;

/// How a program of the Cloud steps is started.
pub type Start<'a> = &'a dyn Fn(&dyn System, &Spawn) -> Result<Child, SpawnError>;

/// With no switch to be kept apart from.
pub fn start(system: &dyn System, spawn: &Spawn) -> Result<Child, SpawnError> {
    pairing::start_engine(system, spawn, cfg!(test))
}

/// How long a start waits for the saved accounts. The tick waits longer than that for a sender.
const HELD: f64 = 15.0;

pub struct Apart {
    accounts: Profiles,
    /// When the account was last switched before it was read. None: not read yet.
    read: Mutex<Option<Value>>,
}

impl Apart {
    pub fn new(home: &Path) -> Apart {
        Apart {
            accounts: live_profiles(home),
            read: Mutex::default(),
        }
    }

    fn known(&self) -> Option<Value> {
        self.read
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Whether the account is still the one that was read, as far as a switch of ours could have changed it.
    pub fn stands(&self) -> bool {
        self.known()
            .is_some_and(|read| unmoved(&self.accounts, &read).unwrap_or(false))
    }

    /// Who is signed in, asked while nobody switches the account. None where a switch goes on or waits to be settled.
    pub fn reading<R>(&self, ask: impl FnOnce() -> Option<R>) -> Option<R> {
        let mut asked = None;
        let read = locked(&self.accounts, HELD, || {
            let switched = self.accounts.last_switch_at()?;
            if unmoved(&self.accounts, &switched)? {
                asked = ask();
                return Ok(Some(switched));
            }
            Ok(None)
        });
        *self.read.lock().unwrap_or_else(PoisonError::into_inner) = read.ok().flatten();
        asked.filter(|_| self.known().is_some())
    }

    /// A program begins only for the account that was read.
    pub fn start(&self, system: &dyn System, spawn: &Spawn) -> Result<Child, SpawnError> {
        let begun = locked(&self.accounts, HELD, || {
            Ok(self.stands().then(|| start(system, spawn)))
        });
        begun.ok().flatten().unwrap_or_else(|| {
            let held = io::Error::other("the account is being switched");
            Err(SpawnError::Os(held))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The accounts are held for as long as the reading's Codex runs, so a switch waits for it.
    #[test]
    fn no_switch_begins_while_the_account_is_read() {
        let home = std::env::temp_dir().join(car_platform::ipc_pipe::uuid4());
        let apart = Apart::new(&home);
        let held = || {
            let other = live_profiles(&home);
            let asked = std::thread::spawn(move || locked(&other, 0.0, || Ok(())).is_err());
            asked.join().unwrap()
        };
        assert!(!apart.stands() && !held());
        assert_eq!(apart.reading(|| Some(held())), Some(true));
        assert!(apart.stands() && !held());
        assert_eq!(apart.reading(|| None::<()>), None);
    }
}
