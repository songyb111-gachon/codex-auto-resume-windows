use super::*;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

const LIMIT: Duration = Duration::from_secs(10);
type Answer = mpsc::Receiver<bool>;
type Call = (String, std::thread::ThreadId, mpsc::SyncSender<bool>);

#[derive(Clone)]
struct Clock(Instant, Arc<AtomicU64>);
impl Clock {
    fn now(&self) -> Instant {
        self.0 + Duration::from_secs(self.1.load(SeqCst))
    }
    fn set(&self, second: u64) {
        self.1.store(second, SeqCst);
    }
    fn start(&self, deliver: Delivery) -> Option<Worker> {
        let clock = self.clone();
        Worker::start_with(deliver, move || clock.now())
    }
}

struct Scene {
    pool: Workers,
    clock: Clock,
    calls: mpsc::Receiver<Call>,
}

fn send(
    pool: &Workers,
    clock: &Clock,
    id: &str,
    start: impl FnOnce(Delivery) -> Option<Worker>,
) -> Answer {
    let (reply, answer) = mpsc::sync_channel(1);
    let request = Request {
        xml: "<toast/>".into(),
        id: id.into(),
        quiet: false,
        deadline: clock.now() + Duration::from_secs(20),
    };
    let accepted = pool.dispatch(request, reply, || clock.now(), start);
    if !accepted {
        assert_eq!(answer.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
    answer
}

fn answered(answer: Answer, expected: bool) {
    let result = answer.recv_timeout(LIMIT);
    assert_ne!(result, Err(mpsc::RecvTimeoutError::Timeout));
    assert_eq!(result.unwrap_or(false), expected);
    assert_eq!(
        answer.recv_timeout(LIMIT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

impl Scene {
    fn new() -> Self {
        let (sent, calls) = mpsc::sync_channel(6);
        let pool = Workers::new(move |r| {
            let (release, wait) = mpsc::sync_channel(1);
            let fail = r.id == "panic";
            sent.try_send((r.id, std::thread::current().id(), release))
                .unwrap();
            let shown = wait.recv_timeout(LIMIT).unwrap_or(false);
            assert!(!fail, "delivery failed");
            shown
        });
        Self {
            pool,
            clock: Clock(Instant::now(), Arc::new(AtomicU64::new(0))),
            calls,
        }
    }
    fn submit(&self, id: &str) -> Answer {
        send(&self.pool, &self.clock, id, |d| self.clock.start(d))
    }
    fn call(&self, id: &str) -> Call {
        let call = self.calls.recv_timeout(LIMIT).unwrap();
        assert_eq!(call.0, id);
        call
    }
    fn stall(&self) -> (Answer, Call, Answer) {
        let base = self.clock.1.load(SeqCst);
        let a = self.submit("A");
        let first = self.call("A");
        self.clock.set(base + 19);
        let b = self.submit("B");
        self.clock.set(base + 21);
        (a, first, b)
    }
    fn finish(&self, (a, first, b): (Answer, Call, Answer)) {
        first.2.send(true).unwrap();
        answered(a, false);
        let second = self.call("B");
        assert_eq!(first.1, second.1);
        second.2.send(true).unwrap();
        answered(b, true);
        assert!(self.calls.try_recv().is_err());
    }
}

#[test]
fn a_failed_delivery_keeps_the_waiting_warning_and_frees_both_slots() {
    let scene = Scene::new();
    let first = scene.submit("panic");
    let (_, worker, release) = scene.call("panic");
    let warning = scene.submit("warning");
    release.send(true).unwrap();
    assert_eq!(first.recv_timeout(LIMIT), Ok(false));
    for (id, answer) in [("warning", warning), ("next", scene.submit("next"))] {
        let (_, thread, release) = scene.call(id);
        assert_eq!(worker, thread);
        release.send(true).unwrap();
        answered(answer, true);
    }
}

#[test]
fn third_passes_the_stall_while_second_keeps_its_place() {
    let scene = Scene::new();
    let stalled = scene.stall();
    let c = scene.submit("C");
    assert_eq!(c.try_recv(), Err(mpsc::TryRecvError::Empty));
    let third = scene.call("C");
    assert_ne!(third.1, stalled.1.1);
    third.2.send(true).unwrap();
    answered(c, true);
    scene.finish(stalled);
}

#[test]
fn full_pool_keeps_the_queue_and_refuses_another_start() {
    let scene = Scene::new();
    let x = scene.submit("X");
    let first = scene.call("X");
    scene.clock.set(21);
    let y = scene.submit("Y");
    let second = scene.call("Y");
    scene.clock.set(42);
    let stalled = scene.stall();
    assert_eq!(Arc::strong_count(&scene.pool.deliver), 4);
    answered(
        send(&scene.pool, &scene.clock, "C", |_| panic!("fourth worker")),
        false,
    );
    scene.finish(stalled);
    first.2.send(true).unwrap();
    second.2.send(true).unwrap();
    answered(x, false);
    answered(y, false);
}

#[test]
fn simultaneous_callers_share_one_replacement() {
    let scene = Scene::new();
    let stalled = scene.stall();
    let barrier = std::sync::Barrier::new(2);
    let pool = &scene.pool;
    let clock = &scene.clock;
    let submit = |id| {
        barrier.wait();
        send(pool, clock, id, |d| clock.start(d))
    };
    let (c, d) = std::thread::scope(|scope| {
        let c = scope.spawn(|| submit("C"));
        let d = submit("D");
        (c.join().unwrap(), d)
    });
    assert_eq!(Arc::strong_count(&pool.deliver), 3);
    let first = scene.calls.recv_timeout(LIMIT).unwrap();
    assert_ne!(first.1, stalled.1.1);
    first.2.send(true).unwrap();
    let second = scene.calls.recv_timeout(LIMIT).unwrap();
    assert_eq!(first.1, second.1);
    assert!(matches!(
        (first.0.as_str(), second.0.as_str()),
        ("C", "D") | ("D", "C")
    ));
    second.2.send(true).unwrap();
    answered(c, true);
    answered(d, true);
    scene.finish(stalled);
}

#[test]
fn failed_start_keeps_the_original_queue_and_allows_retry() {
    let scene = Scene::new();
    let stalled = scene.stall();
    let mut attempted = false;
    let failed = send(&scene.pool, &scene.clock, "C", |_| {
        attempted = true;
        Option::default()
    });
    assert!(attempted);
    answered(failed, false);
    assert_eq!(Arc::strong_count(&scene.pool.deliver), 2);
    scene.finish(stalled);
    let d = send(&scene.pool, &scene.clock, "D", |_| {
        panic!("lost recovered worker")
    });
    scene.call("D").2.send(true).unwrap();
    answered(d, true);
}

#[test]
fn recovery_during_start_keeps_both_deliveries_even_if_start_fails() {
    for succeeds in [true, false] {
        let scene = Scene::new();
        let stalled = scene.stall();
        let original = stalled.1.1;
        let c = send(&scene.pool, &scene.clock, "C", |d| {
            scene.finish(stalled);
            if succeeds {
                scene.clock.start(d)
            } else {
                Option::default()
            }
        });
        let third = scene.call("C");
        assert_eq!(third.1 != original, succeeds);
        third.2.send(true).unwrap();
        answered(c, true);
        assert!(scene.calls.try_recv().is_err());
    }
}

#[test]
fn deadlines_during_start_and_while_waiting_are_final() {
    let scene = Scene::new();
    let (a, first, b) = scene.stall();
    let c = send(&scene.pool, &scene.clock, "C", |d| {
        scene.clock.set(41);
        scene.clock.start(d)
    });
    answered(c, false);
    first.2.send(true).unwrap();
    answered(a, false);
    answered(b, false);
    assert!(scene.calls.try_recv().is_err());
}

#[test]
fn three_fresh_notices_are_delivered_once() {
    let scene = Scene::new();
    let a = scene.submit("A");
    let first = scene.call("A");
    let b = scene.submit("B");
    std::thread::scope(|scope| {
        let (sent, wait) = mpsc::sync_channel(1);
        let pool = &scene.pool;
        let clock = &scene.clock;
        scope.spawn(move || {
            sent.send(send(pool, clock, "C", |_| panic!("extra worker")))
                .unwrap()
        });
        assert!(
            matches!(
                wait.recv_timeout(Duration::from_millis(50)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ),
            "third refused"
        );
        first.2.send(true).unwrap();
        let c = wait.recv_timeout(LIMIT).unwrap();
        scene.call("B").2.send(true).unwrap();
        scene.call("C").2.send(true).unwrap();
        for answer in [a, b, c] {
            answered(answer, true);
        }
        assert!(scene.calls.try_recv().is_err());
    });
}
