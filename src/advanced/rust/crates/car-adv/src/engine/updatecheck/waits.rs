use super::*;
use car_platform::spawn::{Spawn, Stream, SystemStarter};
use std::time::Duration;

thread_local! {
    pub(super) static WAKES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

const ROLE: &str = "CAR_TEST_UPDATE_PIPE";

#[test]
fn helper() {
    if std::env::var_os(ROLE).is_some() {
        eprint!("first");
        let mut input = Vec::new();
        std::io::stdin().read_to_end(&mut input).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        eprint!(" last");
    }
}

fn start(input: Stream, errors: Stream) -> Child {
    let mut env: Vec<_> = std::env::vars_os().collect();
    env.push((ROLE.into(), "reader".into()));
    let spawn = Spawn::new([
        std::env::current_exe()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned(),
        "--exact".into(),
        "engine::updatecheck::waits::helper".into(),
        "--nocapture".into(),
    ])
    .with_env(env)
    .with_streams(input, Stream::Null, errors);
    SystemStarter.start_listed(&spawn).unwrap()
}

#[test]
fn update_reads_the_whole_reply() {
    let child = start(Stream::Null, Stream::Piped);
    assert_eq!(
        communicate(child, 6.0).ok(),
        Some((0, vec![], b"first last".to_vec()))
    );
    assert!(WAKES.get() <= 2, "{} wakes", WAKES.get());
}

#[test]
fn update_timeout_keeps_the_reader_and_child_for_retry() {
    let child = start(Stream::Piped, Stream::Piped);
    let mut late = communicate(child, 0.25).unwrap_err();
    assert!(late.child.try_wait().unwrap().is_none());
    drop(late.child.stdin.take());
    assert_eq!(
        late.communicate(6.0).ok(),
        Some((0, vec![], b"first last".to_vec()))
    );
    assert!(WAKES.get() <= 3, "{} wakes", WAKES.get());
}

#[test]
fn process_alone_can_time_out() {
    let child = start(Stream::Piped, Stream::Null);
    let mut late = communicate(child, 0.25).unwrap_err();
    drop(late.child.stdin.take());
    assert_eq!(late.communicate(6.0).ok(), Some((0, vec![], vec![])));
    assert!(WAKES.get() <= 2, "{} wakes", WAKES.get());
}

#[test]
fn finished_stdout_survives_an_inherited_error_pipe() {
    let (send, pipe) = sync_channel(1);
    let mut child = start(Stream::Null, Stream::Null);
    assert!(
        child
            .wait_timeout(Duration::from_secs(6))
            .unwrap()
            .unwrap()
            .success()
    );
    let late = Late {
        child,
        back: ReadBack {
            out: Drain::start(Some(&b"reply"[..])),
            err: Drain::Reading(pipe),
        },
    };
    let late = late.communicate(0.2).unwrap_err();
    assert!(matches!(&late.back.out, Drain::Ready(bytes) if bytes == b"reply"));
    send.send(b"warning".to_vec()).unwrap();
    assert_eq!(
        late.communicate(0.0).ok(),
        Some((0, b"reply".to_vec(), b"warning".to_vec()))
    );
}

#[test]
fn disconnected_and_panicking_readers_finish() {
    struct Broken(bool);
    impl Read for Broken {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            assert!(!self.0, "reader stopped");
            self.0 = true;
            buf[..2].copy_from_slice(b"ok");
            Ok(2)
        }
    }
    let (send, pipe) = sync_channel(1);
    drop(send);
    let mut back = ReadBack {
        out: Drain::Reading(pipe),
        err: Drain::start(Some(Broken(false))),
    };
    let end = Deadline::after(Duration::from_secs(2));
    assert!(back.out.ready(end) && back.err.ready(end));
    assert_eq!(back.finish(), (Vec::new(), b"ok".to_vec()));
}
