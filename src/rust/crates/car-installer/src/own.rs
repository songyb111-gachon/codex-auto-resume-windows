//! The installation as this program does it itself. The one-file Setup hands it in (car-setup); this crate's windows know
//! only its lines and its code.
use std::{ffi::OsString, path::Path, sync::Mutex, thread::JoinHandle};

/// What Install.cmd would be started with.
pub struct Given<'a> {
    pub folder: &'a Path,
    pub switches: &'a [String],
    pub environment: &'a [(OsString, OsString)],
}
/// Told what the installation says, as bytes, and whether it is said on the error stream; the code is the script's.
pub type Work = Box<dyn FnOnce(&mut dyn FnMut(bool, &[u8])) -> i32 + Send>;

#[derive(Clone, Copy)]
pub struct Own {
    /// `None` for what only the archive's Install.cmd can do.
    pub install: fn(&Given<'_>) -> Option<Work>,
    /// The archive's core's answer to a word, without a start of it.
    pub answers: fn(&Path, &str) -> Option<(i32, String)>,
}

/// An installation the window no longer waits for. It has this process, which stays until it has ended.
static LEFT: Mutex<Option<JoinHandle<i32>>> = Mutex::new(None);

pub(crate) fn leave(work: JoinHandle<i32>) {
    if let Ok(mut left) = LEFT.lock() {
        *left = Some(work)
    }
}
pub(crate) fn left() -> bool {
    LEFT.lock().is_ok_and(|left| left.is_some())
}
/// Until it has ended. Where Windows itself is closing, what it had done is put right by the next run.
pub(crate) fn wait() {
    let work = LEFT.lock().ok().and_then(|mut left| left.take());
    if let Some(work) = work
        && !car_platform::setup::closing()
    {
        let _ = work.join();
    }
}
