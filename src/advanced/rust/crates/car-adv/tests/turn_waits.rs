//! A hook that waits on the network, a pipe or a child process lets the runtime's turn go while it waits, so a second
//! capability's hook - another thread of the same runtime - does not wait out the first one's whole request.
//!
//! Each test has the turn on one thread while it waits in one of car-adv's own I/O helpers, and asks whether a
//! second thread gets the turn before that wait ends.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use car_adv_courier::courier::http;
use car_adv_courier::courier::http::{Answer, Fault, Opener, Request};
use car_adv_machine::RuntimeTurn;

/// Thread one takes the turn and runs `wait`; once it is inside, thread two asks for the turn. Whether thread two got in
/// before thread one's wait had ended, and how long the two took together.
fn second_gets_in_during(wait: impl FnOnce() + Send + 'static) -> (bool, Duration) {
    let turn = Arc::new(RuntimeTurn::default());
    let (inside, entered) = mpsc::channel::<()>();
    let ended = Arc::new(Mutex::new(None::<Instant>));
    let started = Instant::now();
    let first = {
        let (turn, ended) = (turn.clone(), ended.clone());
        std::thread::spawn(move || {
            turn.enter(|| {
                inside.send(()).unwrap();
                wait();
                *ended.lock().unwrap() = Some(Instant::now());
            })
        })
    };
    entered.recv().unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let second = {
        let turn = turn.clone();
        std::thread::spawn(move || turn.enter(Instant::now))
    };
    let got_in = second.join().unwrap();
    first.join().unwrap();
    let ended = ended.lock().unwrap().expect("the first wait ended");
    (got_in < ended, started.elapsed())
}

/// An opener whose reply comes down a pipe 500 ms after it is asked: a slow service, as a hook's push meets it.
struct PipeOpener;

impl Opener for PipeOpener {
    fn open(&self, _request: &Request, most: usize) -> Result<Answer, Fault> {
        let (mut reader, mut writer) = std::io::pipe().map_err(|_| Fault::Timeout)?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            let _ = writer.write_all(b"{}");
        });
        let mut body = Vec::new();
        reader
            .by_ref()
            .take(most as u64)
            .read_to_end(&mut body)
            .map_err(|_| Fault::Timeout)?;
        Ok(Answer {
            status: Some(200),
            body: Ok(body),
            expired: false,
        })
    }
}

#[test]
fn a_courier_request_lets_the_turn_go_while_the_reply_comes() {
    let (got_in, took) = second_gets_in_during(|| {
        let reply = http::get("https://example.test/status", 5.0, &PipeOpener, 100).unwrap();
        assert_eq!(reply, b"{}");
    });
    assert!(
        got_in,
        "the second thread waited for the first one's request ({took:?})"
    );
}

#[test]
fn a_finished_request_lets_the_turn_go_while_the_child_runs() {
    use car_platform::spawn::{Spawn, Stream, SystemStarter};
    let system = std::env::var_os("SystemRoot").expect("SystemRoot");
    let cmd = std::path::Path::new(&system)
        .join("System32")
        .join("cmd.exe");
    let spawn = Spawn::new(vec![
        cmd.to_string_lossy().into_owned(),
        "/d".to_owned(),
        "/c".to_owned(),
        "ping -n 2 127.0.0.1 >nul".to_owned(),
    ])
    .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let child = SystemStarter.start_listed(&spawn).expect("cmd started");
    let (got_in, took) = second_gets_in_during(move || {
        let finished = car_adv::engine::anchor::finish_request(child, 20.0);
        assert!(!finished.timed_out);
    });
    assert!(
        got_in,
        "the second thread waited for the first one's child ({took:?})"
    );
}

#[test]
fn a_wait_inside_a_wait_takes_the_turn_back_once() {
    // without_runtime_turns reached twice on one stack (a session's close calls its own receive): the turn comes back whole.
    let turn = RuntimeTurn::default();
    let answer = turn.enter(|| {
        turn.enter(|| {
            http::get("https://example.test/a", 5.0, &Nested, 100)
                .map(|body| body.len())
                .unwrap()
        })
    });
    assert_eq!(answer, 2);
    // the turn is free again: another thread gets in at once
    let turn = Arc::new(turn);
    let other = turn.clone();
    let took = std::thread::spawn(move || {
        let asked = Instant::now();
        other.enter(|| asked.elapsed())
    })
    .join()
    .unwrap();
    assert!(took < Duration::from_secs(1), "{took:?}");
}

/// An opener that, while its own wait runs, asks the courier once more (a second wait on the same stack).
struct Nested;

impl Opener for Nested {
    fn open(&self, request: &Request, most: usize) -> Result<Answer, Fault> {
        if request.url.ends_with("/a") {
            let inner = http::get("https://example.test/b", 5.0, &Nested, most)
                .map_err(|_| Fault::Timeout)?;
            return Ok(Answer {
                status: Some(200),
                body: Ok(inner),
                expired: false,
            });
        }
        Ok(Answer {
            status: Some(200),
            body: Ok(b"{}".to_vec()),
            expired: false,
        })
    }
}
