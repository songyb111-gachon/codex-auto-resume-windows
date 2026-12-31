//! The public installer and the historical synchronous caller take the same
//! recursive mutex. A parent PID, a handle or an environment hint cannot grant entry.
use crate::event::{Answer, Unreadable};
use crate::request::Refusal;
use car_platform::sync::KeptMutex;
use std::{marker::PhantomData, rc::Rc};

pub const INSTALL_MUTEX: &str = r"Local\CodexAutoResume.Install";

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
