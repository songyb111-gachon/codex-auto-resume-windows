use super::*;
use car_platform::spawn::{Spawn, Stream, SystemStarter};

const ROLE: &str = "CAR_TEST_SHUTDOWN";

#[test]
fn helper() {
    let Ok(role) = std::env::var(ROLE) else {
        return;
    };
    if role == "blocked" {
        std::thread::sleep(Duration::from_secs(15));
    } else {
        let mut input = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut input).unwrap();
        assert!(input.is_empty());
        if role == "slow" {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

#[cfg(test)]
fn helper_session(role: &str) -> Session {
    let mut env: Vec<_> = std::env::vars_os().collect();
    env.push((ROLE.into(), role.into()));
    let spawn = Spawn::new(vec![
        std::env::current_exe()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned(),
        "session::shutdown::helper".into(),
    ])
    .with_env(env)
    .with_streams(Stream::Piped, Stream::Null, Stream::Null);
    let mut child = SystemStarter.start_listed(&spawn).unwrap();
    let backend = Backend::new(
        Arc::new(car_codex::system::Platform::new()),
        &std::env::temp_dir().to_string_lossy(),
        r"C:\no-such-folder\codex.exe",
        false,
        "test",
    );
    let mut session = Session::new(backend, Some(Measurement::M1), None, Vec::new()).unwrap();
    session.input.open(child.stdin.take().unwrap()).unwrap();
    session.process = Some(child);
    session
}

#[test]
fn shutdown_after_eof() {
    for role in ["quiet", "slow"] {
        let mut session = helper_session(role);
        let start = Instant::now();
        session.exit();
        session.exit();
        let elapsed = start.elapsed();
        eprintln!("{role} shutdown {elapsed:?}");
        assert!(elapsed < Duration::from_secs(3));
        if role == "slow" {
            assert!(elapsed >= Duration::from_millis(250));
        }
        assert!(session.process.is_none());
        assert!(!session.input.is_open());
    }
}

#[test]
fn shutdown_with_held_pipe() {
    let mut session = helper_session("blocked");
    let (release, held) = sync_channel::<()>(1);
    let (ended, done) = sync_channel(1);
    let (signal, finished) = sync_channel(1);
    session.reader = Some(finished);
    let thread = std::thread::spawn(move || {
        let _ = held.recv_timeout(Duration::from_secs(15));
        let _ = signal.send(());
        let _ = ended.send(());
    });
    let start = Instant::now();
    session.exit();
    let elapsed = start.elapsed();
    release.send(()).unwrap();
    done.recv_timeout(Duration::from_secs(2)).unwrap();
    thread.join().unwrap();
    let (wakes, last) = (WAKES.get(), LAST_LOOKS.get());
    eprintln!("blocked shutdown {elapsed:?}, wakes {wakes}, last looks {last}");
    assert!(elapsed >= Duration::from_secs(5) && elapsed < Duration::from_secs(9));
    assert!(wakes <= 3 && last <= 20, "{wakes} {last}");
}

/// More than a pipe holds.
#[cfg(test)]
fn long() -> Value {
    let mut words = Map::new();
    words.insert("words".into(), Value::from("A".repeat(400_000)));
    Value::Object(words)
}

/// Codex holds its input open and reads none of it.
#[test]
fn a_request_nobody_reads_ends_and_so_does_the_session() {
    let mut session = helper_session("blocked");
    session.allowed.insert("a/request");
    session.patience = Duration::from_secs(1);
    let start = Instant::now();
    for _ in 0..3 {
        let sent = session.submit("a/request", Some(long()));
        assert_eq!(sent, Err(SessionError::Adapter("protocol_unavailable")));
    }
    session.exit();
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(12), "{elapsed:?}");
}

/// The same, where it is the answer to a request of Codex's own that nobody reads.
#[test]
fn an_answer_nobody_reads_does_not_hold_up_the_end() {
    let mut session = helper_session("blocked");
    session.input.post(&long()).unwrap();
    let start = Instant::now();
    session.exit();
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(9), "{elapsed:?}");
}

thread_local! {
    pub(super) static WAKES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static LAST_LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A wait of `limit` begins. Windows' timer may return a little early, as often as it likes near the end, and what is
/// left is waited for again: those last looks are counted apart from the waits that could be polling.
#[cfg(test)]
pub(super) fn count(limit: Duration) {
    if limit > Duration::from_millis(20) {
        WAKES.set(WAKES.get() + 1);
    } else if !limit.is_zero() {
        LAST_LOOKS.set(LAST_LOOKS.get() + 1);
    }
}

// Every script advances the clock only while the caller is asleep.
#[test]
fn process_deadline() {
    use std::cell::Cell;
    let start = Instant::now();
    let end = Deadline {
        start,
        limit: Duration::from_millis(4000),
    };
    for (exit, expected, waits) in [
        (3999999, Some(17), &[4000][..]),
        (4000000, Some(17), &[4000]),
        (4000001, None, &[4000, 0]),
        (u64::MAX, None, &[4000, 0]),
    ] {
        let clock = Cell::new(0);
        let mut calls = Vec::new();
        let result = end
            .wait_with(
                || start + Duration::from_micros(clock.get()),
                |limit| {
                    calls.push(limit.as_millis());
                    assert!(calls.len() <= 2);
                    clock.set(exit.min(clock.get() + limit.as_micros() as u64));
                    Ok((clock.get() == exit).then_some(17))
                },
            )
            .unwrap();
        assert_eq!((result, calls.as_slice()), (expected, waits));
    }
}

#[test]
fn early_timer_and_exit_between_waits() {
    use std::cell::Cell;
    let start = Instant::now();
    let end = Deadline {
        start,
        limit: Duration::from_secs(4),
    };
    let clock = Cell::new(start);
    let mut steps = [
        (4000, 3_999_999, None),
        (1, 4_000_000, None),
        (0, 4_000_000, Some(9)),
    ]
    .into_iter();
    let result = end.wait_with(
        || clock.get(),
        |limit| {
            let (millis, elapsed, status) = steps.next().unwrap();
            assert_eq!(limit, Duration::from_millis(millis));
            clock.set(start + Duration::from_micros(elapsed));
            Ok(status)
        },
    );
    assert_eq!(result.unwrap(), Some(9));
    assert!(steps.next().is_none());
    let failure = end.wait_with::<()>(|| start, |_| Err(std::io::ErrorKind::BrokenPipe.into()));
    assert_eq!(failure.unwrap_err().kind(), std::io::ErrorKind::BrokenPipe);
}

#[test]
fn reader_signal_before_during_and_after_the_wait() {
    for before in [true, false] {
        let (tx, rx) = sync_channel(1);
        let (release, gate) = sync_channel(1);
        let reader = std::thread::spawn(move || {
            gate.recv_timeout(Duration::from_secs(2)).unwrap();
            if !before {
                std::thread::sleep(Duration::from_millis(25));
            }
            tx.send(7).unwrap();
        });
        release.send(()).unwrap();
        if before {
            reader.join().unwrap();
            assert_eq!(Deadline::after(Duration::ZERO).receive(&rx), Ok(7));
        } else {
            assert_eq!(Deadline::after(Duration::from_secs(2)).receive(&rx), Ok(7));
            reader.join().unwrap();
        }
        assert_eq!(
            Deadline::after(Duration::ZERO).receive(&rx),
            Err(RecvTimeoutError::Disconnected)
        );
    }
    let (tx, rx) = sync_channel(1);
    assert_eq!(
        Deadline::after(Duration::ZERO).receive(&rx),
        Err(RecvTimeoutError::Timeout)
    );
    tx.send(8).unwrap();
    assert_eq!(Deadline::after(Duration::ZERO).receive(&rx), Ok(8));
}
