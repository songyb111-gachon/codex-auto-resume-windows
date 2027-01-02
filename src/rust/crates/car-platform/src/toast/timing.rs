use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

#[test]
fn queued_warning_keeps_its_own_deadline() {
    sequence(21, true);
    sequence(39, false);
    sequence(19, true);
}

fn sequence(returned: u64, expected: bool) {
    let start = Instant::now();
    let seconds = Arc::new(AtomicU64::new(0));
    let clock = seconds.clone();
    let (sent, calls) = mpsc::sync_channel(2);
    let (release, wait) = mpsc::sync_channel(1);
    let wait = Mutex::new(wait);
    let worker = Worker::start_with(
        Arc::new(move |r| {
            sent.send((r.id, r.quiet)).unwrap();
            if r.quiet {
                wait.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
            true
        }),
        move || start + Duration::from_secs(clock.load(Ordering::SeqCst)),
    )
    .unwrap();
    let queue = |id: &str, quiet, end| {
        let (reply, answer) = mpsc::sync_channel(1);
        let request = Request {
            xml: "<toast/>".into(),
            id: id.into(),
            quiet,
            deadline: start + Duration::from_secs(end),
        };
        assert!(worker.enqueue(
            request,
            reply,
            start + Duration::from_secs(seconds.load(Ordering::SeqCst))
        ));
        answer
    };
    let limit = Duration::from_secs(5);
    let first = queue("first", true, 20);
    assert_eq!(calls.recv_timeout(limit).unwrap(), ("first".into(), true));
    seconds.store(19, Ordering::SeqCst);
    let second = queue("second", false, 39);
    seconds.store(returned, Ordering::SeqCst);
    let now = start + Duration::from_secs(returned);
    assert_eq!(
        worker.active.lock().unwrap().expired_at(now),
        returned >= 39
    );
    let (reply, refused) = mpsc::sync_channel(1);
    let third = Request {
        xml: "<toast/>".into(),
        id: "third".into(),
        quiet: false,
        deadline: now + limit,
    };
    assert!(!worker.enqueue(third, reply, now));
    assert_eq!(refused.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    release.send(()).unwrap();
    let late = Err(mpsc::RecvTimeoutError::Disconnected);
    assert_eq!(
        first.recv_timeout(limit),
        if returned < 20 { Ok(true) } else { late }
    );
    assert_eq!(
        second.recv_timeout(limit),
        if expected { Ok(true) } else { late }
    );
    if expected {
        assert_eq!(calls.try_recv().unwrap(), ("second".into(), false));
    }
    assert!(calls.try_recv().is_err());
}
