//! The way in to Codex: one thread of the session's own writes every line, so a Codex that reads nothing holds up neither
//! what waits for its answer nor the end of the session.

use std::io::Write;
use std::process::ChildStdin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use car_machine::json::{Options, Value, to_string};
use car_machine::lax::FaultKind;

use super::SessionError;

/// Lines that wait for the one being written. More than this is a Codex that reads none of them.
const LINES: usize = 64;

struct Line {
    bytes: Vec<u8>,
    written: SyncSender<bool>,
}

/// A session's input: open while its process runs.
#[derive(Default)]
pub struct Input {
    lines: Mutex<Option<SyncSender<Line>>>,
    stuck: AtomicBool,
}

impl Input {
    /// The thread that writes to `stream` until the input is closed or a line cannot be written. It lets go of the pipe as
    /// it ends, which is how Codex learns that nothing more comes.
    pub fn open(&self, mut stream: ChildStdin) -> std::io::Result<()> {
        let (send, lines) = sync_channel::<Line>(LINES);
        std::thread::Builder::new()
            .name("car-session-input".into())
            .spawn(move || {
                // A panic ends the input as a line that cannot be written does.
                let _ = car_machine::caught::catch(|| {
                    for line in lines {
                        let done = stream.write_all(&line.bytes).and_then(|()| stream.flush());
                        let _ = line.written.send(done.is_ok());
                        if done.is_err() {
                            return;
                        }
                    }
                });
            })?;
        *self.held() = Some(send);
        Ok(())
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Option<SyncSender<Line>>> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `_write(payload)`: one line as a text-mode pipe writes it (`\n` as `\r\n`, what UTF-8 cannot carry replaced),
    /// handed to the thread. What it answers says whether the line was written.
    fn hand(&self, payload: &Value) -> Result<Receiver<bool>, SessionError> {
        let text = to_string(payload, &Options::wire()).map_err(|_| FaultKind::InvalidValue)?;
        let mut bytes = String::from_utf8_lossy(text.as_bytes())
            .replace('\n', "\r\n")
            .into_bytes();
        bytes.extend(b"\r\n");
        let held = self.held();
        let lines = held.as_ref().ok_or(FaultKind::InvalidValue)?;
        if self.stuck() {
            return Err(FaultKind::Io.into());
        }
        let (written, done) = sync_channel(1);
        lines
            .try_send(Line { bytes, written })
            .map_err(|_| FaultKind::Io)?;
        Ok(done)
    }

    /// One line written within `limit`. One that takes longer may be written yet: what became of it is not known, and
    /// nothing is written after it.
    pub fn write(&self, payload: &Value, limit: Duration) -> Result<(), SessionError> {
        use std::sync::mpsc::RecvTimeoutError::Timeout;
        let done = self.hand(payload)?.recv_timeout(limit);
        if done == Err(Timeout) {
            self.stuck.store(true, Ordering::SeqCst);
        }
        if done == Ok(true) {
            Ok(())
        } else {
            Err(FaultKind::Io.into())
        }
    }

    /// One line to be written when its turn comes, nobody waiting for it: the answer to a request of Codex's own, whose
    /// reader reads on meanwhile.
    pub fn post(&self, payload: &Value) -> Result<(), SessionError> {
        self.hand(payload).map(drop)
    }

    /// Whether a line was not written within its time.
    pub fn stuck(&self) -> bool {
        self.stuck.load(Ordering::SeqCst)
    }

    /// Nothing more is written after what was handed over. Never waits.
    pub fn close(&self) {
        drop(self.held().take());
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.held().is_some()
    }
}
