//! Runtime data that follows RefCell's borrowing rules even across a suspended turn.

use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};

/// Readers may nest. Waiting for a conflicting borrow could deadlock the turn.
/// After a panic the next caller can borrow again, as it could with a RefCell.
#[derive(Default)]
pub(crate) struct Kept<T>(RwLock<T>);

impl<T: Copy> Kept<T> {
    pub(crate) fn get(&self) -> T {
        *self.borrow()
    }

    pub(crate) fn set(&self, value: T) {
        *self.borrow_mut() = value;
    }
}

impl<T> Kept<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self(RwLock::new(value))
    }

    pub(crate) fn borrow(&self) -> RwLockReadGuard<'_, T> {
        match self.0.try_read() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => panic!("already mutably borrowed"),
        }
    }

    pub(crate) fn borrow_mut(&self) -> RwLockWriteGuard<'_, T> {
        match self.0.try_write() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => panic!("already borrowed"),
        }
    }
}
