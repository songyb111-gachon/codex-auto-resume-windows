//! The public installer and the historical synchronous caller take the same
//! recursive mutex. A parent PID, a handle or an environment hint cannot grant entry.
use crate::event::{Answer, Unreadable};
use crate::records::Records;
use crate::request::Refusal;
use car_platform::deployment::Folder;
use car_platform::sync::{KeptMutex, signal_named};
use std::{marker::PhantomData, rc::Rc};

pub const INSTALL_MUTEX: &str = r"Local\CodexAutoResume.Install";
const LET_GO: f64 = 15.;
const HOME_MUTEX: &str = r"Global\CodexAutoResume.Install";

pub struct Installer(KeptMutex);

impl Default for Installer {
    fn default() -> Self {
        Self(KeptMutex::new(INSTALL_MUTEX))
    }
}

/// Kept on the acquiring thread, even when setup is entered recursively.
pub struct Locked<'a> {
    owner: &'a KeptMutex,
    _thread: PhantomData<Rc<()>>,
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        self.owner.give();
    }
}

/// One installation, held against every session of this PC. Given back on the thread that took it.
pub(crate) struct Alone {
    gate: KeptMutex,
    _thread: PhantomData<Rc<()>>,
}
impl Drop for Alone {
    fn drop(&mut self) {
        self.gate.give();
    }
}

impl Locked<'_> {
    /// `Local\` names are one Windows session's own, and a person may have two of them (Remote Desktop, a second sign-in).
    /// The folder is known by what the disk calls it, so that no second spelling of it gets past. None: another holds it.
    pub(crate) fn alone(&self, home: &Folder) -> Option<Alone> {
        let gate = KeptMutex::new(&format!(r"{HOME_MUTEX}.{}", home.identity().ok()?));
        gate.take().ok()?;
        Some(Alone {
            gate,
            _thread: PhantomData,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EnterError {
    Refused(Refusal<'static>),
    Recheck(Unreadable),
}

impl Installer {
    /// Another lock than the product's, for a proof that must never keep this PC's own installer waiting.
    pub fn apart(name: &str) -> Self {
        assert!(!name.eq_ignore_ascii_case(INSTALL_MUTEX));
        Self(KeptMutex::new(name))
    }

    /// Whether this is the lock of the product itself, and no proof's.
    pub fn real(&self) -> bool {
        self.0.name() == INSTALL_MUTEX
    }

    /// For the archive's script, whose own thread may hold the lock: an older version's Install another version takes it
    /// and then runs the script on that thread. `event` is what the script waits for before it lets go, so it is raised
    /// where the lock is held here already and where this thread is about to stand in the queue. Nothing is granted by
    /// it: who holds the lock and keeps it is still busy. The time is the script's to let go, not an installation's.
    pub fn let_in(&self, event: &str) -> Option<Locked<'_>> {
        let free = self.0.take();
        signal_named(event);
        free.or_else(|_| self.0.take_within(LET_GO)).ok()?;
        Some(Locked {
            owner: &self.0,
            _thread: PhantomData,
        })
    }

    /// Resolve any outside relaunch first. Reconciliation and snapshot verification
    /// are mandatory even on a clean acquisition. The bool reports abandoned ownership.
    pub fn enter(
        &self,
        recheck: impl FnOnce(bool) -> Answer<()>,
    ) -> Result<Locked<'_>, EnterError> {
        let abandoned = self
            .0
            .take()
            .map_err(|_| EnterError::Refused(Refusal::Busy))?;
        let guard = Locked {
            owner: &self.0,
            _thread: PhantomData,
        };
        recheck(abandoned).map_err(EnterError::Recheck)?;
        Ok(guard)
    }
}

#[cfg(test)]
impl Installer {
    pub(crate) fn scratch(name: &str) -> Self {
        assert!(name.starts_with(r"Local\car-deploy-test-"));
        Self(KeptMutex::new(name))
    }
}

#[cfg(test)]
#[path = "../tests/support/lock.rs"]
mod tests;
