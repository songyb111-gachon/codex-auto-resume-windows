//! The pipes of one gh: what it writes and what it is given.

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
        super::drained(Panicking(false))
            .recv_timeout(std::time::Duration::from_secs(2))
            .ok(),
        Some(b"ok".to_vec())
    );
}

/// A pipe nobody reads: a write waits until it is let go.
struct Full(
    std::sync::mpsc::Receiver<()>,
    std::sync::mpsc::Sender<usize>,
);

impl std::io::Write for Full {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        let _ = self.1.send(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The time limit is looked at while the input is still being written, not after: a gh that reads none of a large
/// report was waited for with no limit at all.
#[test]
fn an_input_nobody_reads_holds_no_one() {
    let (let_go, held) = std::sync::mpsc::channel();
    let (wrote, written) = std::sync::mpsc::channel();
    super::fed(Full(held, wrote), vec![b'x'; 100_000]);
    assert!(written.try_recv().is_err());
    let_go.send(()).unwrap();
    assert_eq!(written.recv(), Ok(100_000));
}

const STAND_IN: &str = "CAR_TEST_STAND_IN_GH";

/// This program as gh, or as what gh started: nothing where it is run as the test it is.
#[test]
fn a_stand_in_for_gh() {
    use car_platform::spawn::{Stream, SystemStarter};
    let Ok(role) = std::env::var(STAND_IN) else {
        return;
    };
    if role == "parent" {
        let spawn =
            stand_in("holding").with_streams(Stream::Inherit, Stream::Null, Stream::Inherit);
        let _child = SystemStarter.start_listed(&spawn).unwrap();
        return;
    }
    if role == "holding" {
        std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).unwrap();
        return;
    }
    if role == "answer" {
        std::thread::sleep(std::time::Duration::from_millis(200));
        eprint!("  reply  ");
        return;
    }
    if role == "gh" {
        let spawn =
            stand_in("started by gh").with_streams(Stream::Null, Stream::Inherit, Stream::Inherit);
        let _started = SystemStarter.start_listed(&spawn).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_secs(60));
}

fn stand_in_words() -> Vec<String> {
    let program = std::env::current_exe().unwrap();
    let test = "report::github::tests::a_stand_in_for_gh";
    vec![
        program.to_str().unwrap().to_owned(),
        "--exact".to_owned(),
        test.to_owned(),
        "--nocapture".to_owned(),
    ]
}

fn stand_in_env(role: &str) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = std::env::vars()
        .filter(|(key, _)| key != STAND_IN)
        .collect();
    env.push((STAND_IN.to_owned(), role.to_owned()));
    env
}

fn stand_in(role: &str) -> car_platform::spawn::Spawn {
    let env = stand_in_env(role);
    car_platform::spawn::Spawn::new(stand_in_words()).with_env(
        env.into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect(),
    )
}

/// gh's time limit holds where a process gh started keeps gh's output open after gh itself was ended: that was waited
/// for with no limit.
#[test]
fn what_gh_started_does_not_outlast_its_time_limit() {
    use super::{Call, ProcessRunner, RunError, Runner, SystemJobs};
    let runner = ProcessRunner {
        jobs: std::sync::Arc::new(SystemJobs),
    };
    let started = std::time::Instant::now();
    let answer = runner.run(&Call {
        argv: stand_in_words(),
        env: stand_in_env("gh"),
        cwd: std::env::temp_dir().to_str().unwrap().to_owned(),
        stdin: Some(vec![b'x'; 1_000_000]),
        timeout: 5,
        flags: 0,
    });
    assert_eq!(answer, Err(RunError::Timeout));
    assert!(started.elapsed() < std::time::Duration::from_secs(45));
}

thread_local! {
    pub(super) static WAKES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn collect(role: &str, timeout: u64) -> Result<super::Answer, super::RunError> {
    use car_platform::spawn::{Stream, SystemStarter};
    let spawn = stand_in(role).with_streams(Stream::Null, Stream::Null, Stream::Piped);
    let mut child = SystemStarter.start_listed(&spawn).unwrap();
    let call = super::Call {
        argv: stand_in_words(),
        env: stand_in_env(role),
        cwd: std::env::temp_dir().to_str().unwrap().to_owned(),
        stdin: None,
        timeout,
        flags: 0,
    };
    super::collect(&mut child, &call)
}

#[test]
fn report_waits_for_output() {
    assert_eq!(collect("answer", 6), Ok((0, "reply".into(), String::new())));
    assert!(WAKES.get() <= 2, "{} wakes", WAKES.get());
}

#[test]
fn report_timeout() {
    let start = std::time::Instant::now();
    assert_eq!(collect("held", 1), Err(super::RunError::Timeout));
    assert!((1.0..5.0).contains(&start.elapsed().as_secs_f64()));
    assert!(WAKES.get() <= 1, "{} wakes", WAKES.get());
}

#[test]
fn a_grandchild_holding_stderr_does_not_extend_the_deadline() {
    use car_platform::spawn::{Stream, SystemStarter};
    let spawn = stand_in("parent").with_streams(Stream::Piped, Stream::Null, Stream::Piped);
    let mut child = SystemStarter.start_listed(&spawn).unwrap();
    let release = child.stdin.take().unwrap();
    assert!(
        child
            .wait_timeout(std::time::Duration::from_secs(6))
            .unwrap()
            .unwrap()
            .success()
    );
    let call = super::Call {
        argv: stand_in_words(),
        env: stand_in_env("parent"),
        cwd: std::env::temp_dir().to_str().unwrap().to_owned(),
        stdin: None,
        timeout: 1,
        flags: 0,
    };
    let start = std::time::Instant::now();
    let (send, done) = std::sync::mpsc::sync_channel(1);
    let watchdog = std::thread::spawn(move || {
        let _ = done.recv_timeout(std::time::Duration::from_secs(5));
        drop(release);
    });
    let answer = super::collect(&mut child, &call);
    let _ = send.send(());
    watchdog.join().unwrap();
    assert_eq!(answer, Err(super::RunError::Timeout));
    assert!((1.0..4.0).contains(&start.elapsed().as_secs_f64()));
}
