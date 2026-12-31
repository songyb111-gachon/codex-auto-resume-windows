//! One run of the engine for its exit code and what it prints.

use std::path::Path;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

use car_platform::job::{self, CREATE_SUSPENDED};
use car_platform::spawn::{Spawn, Stream};

use crate::codex::session::Deadline;

pub(super) const LIMIT: Duration = Duration::from_secs(super::CHILD_SECONDS as u64);

/// A child's output read to its end on a thread of its own (`communicate`'s reader): what was read before a panic, the
/// panic caught (D15).
fn read_out(mut stdout: impl std::io::Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (send, whole) = sync_channel(1);
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = car_machine::caught::catch(|| std::io::Read::read_to_end(&mut stdout, &mut bytes));
        let _ = send.send(bytes);
    });
    whole
}

/// `subprocess.run(argv, stdin=DEVNULL, stdout=PIPE or DEVNULL, stderr=DEVNULL, cwd=..., env=..., timeout=60,
/// creationflags=NO_WINDOW)`: the exit code and what it printed, or none where it could not start or ran out of time -
/// one time for its end and its output both. It runs in a job of its own: what it started ends with it, and holds
/// neither the output nor the check.
pub(super) fn run_child(
    argv: Vec<String>,
    cwd: &Path,
    env: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    keep: bool,
    limit: Duration,
) -> Option<(i64, Vec<u8>)> {
    let spawn = Spawn::new(argv)
        .with_env(env)
        .with_cwd(cwd)
        .with_flags(CREATE_SUSPENDED)
        .with_streams(
            Stream::Null,
            if keep { Stream::Piped } else { Stream::Null },
            Stream::Null,
        );
    let mut child = car_codex::pairing::start_engine_here(&spawn, cfg!(test)).ok()?;
    let tree = job::own_tree(&mut child).ok()?;
    let reading = child.stdout.take().map(read_out);
    let deadline = Deadline::after(limit);
    let status = deadline.wait(&mut child).ok().flatten();
    drop(tree);
    let Some(status) = status else {
        let _ = child.wait();
        return None;
    };
    let bytes = match reading {
        Some(whole) => deadline.receive(&whole).ok()?,
        None => Vec::new(),
    };
    Some((
        status.code().map_or(-1, |code| i64::from(code as u32)),
        bytes,
    ))
}

#[cfg(test)]
mod tests {
    /// Two bytes, then a panic, as a reader's own bug would.
    struct Panicking(bool);

    impl std::io::Read for Panicking {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            if std::mem::replace(&mut self.0, true) {
                panic!("a reader's bug")
            }
            buffer[..2].copy_from_slice(b"ok");
            Ok(2)
        }
    }

    #[test]
    fn a_reader_that_panics_answers_what_it_had_read() {
        assert_eq!(
            super::read_out(Panicking(false)).recv().ok(),
            Some(b"ok".to_vec())
        );
    }

    fn shell(line: &str, limit: f64) -> (Option<(i64, Vec<u8>)>, f64) {
        let words = ["cmd.exe", "/d", "/c", line].map(str::to_owned).to_vec();
        let started = std::time::Instant::now();
        let folder = std::env::temp_dir();
        let limit = super::Duration::from_secs_f64(limit);
        let answer = super::run_child(words, &folder, std::env::vars_os().collect(), true, limit);
        (answer, started.elapsed().as_secs_f64())
    }

    /// What the engine started can hold its output for as long as it runs: the check was then under way for ever, and none
    /// came after it.
    #[test]
    fn what_a_child_left_running_does_not_hold_the_check() {
        let (answer, took) = shell("echo first& start /b ping -n 15 127.0.0.1", 10.0);
        let (code, printed) = answer.expect("it ended in time");
        assert_eq!(code, 0);
        assert!(printed.starts_with(b"first"), "{printed:?}");
        assert!(took < 8.0, "{took}");
        let (late, took) = shell("ping -n 15 127.0.0.1", 1.0);
        assert_eq!(late, None);
        assert!(took < 8.0, "{took}");
    }
}
