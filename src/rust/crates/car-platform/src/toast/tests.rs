use super::*;

fn request(quiet: bool, timeout: Duration) -> Request {
    Request {
        xml: r#"<toast><visual><binding template="ToastGeneric"><text>?? &amp; ????</text></binding></visual></toast>"#.into(),
        id: crate::startup::AUMID.into(),
        quiet,
        deadline: Instant::now() + timeout,
    }
}

fn wait_for_workers(workers: &Workers, count: usize) {
    let until = Instant::now() + Duration::from_secs(2);
    while Arc::strong_count(&workers.deliver) != count + 1 {
        assert!(Instant::now() < until);
        std::thread::yield_now();
    }
}

#[test]
fn three_stalls_refuse_more_until_a_slot_returns() {
    let (entered, calls) = mpsc::channel();
    let workers = Workers::new(move |r| {
        let (release, wait) = mpsc::channel();
        entered
            .send((r.quiet, std::thread::current().id(), release))
            .unwrap();
        wait.recv_timeout(Duration::from_secs(5)).unwrap()
    });
    let short = Duration::from_millis(200);
    let mut stalled = Vec::new();
    for _ in 0..3 {
        assert!(!workers.submit(request(true, short)));
        let (quiet, id, release) = calls.try_recv().unwrap();
        assert!(quiet);
        assert!(stalled.iter().all(|(other, _)| *other != id));
        stalled.push((id, release));
    }
    let before = Instant::now();
    for _ in 0..1000 {
        assert!(!workers.submit(request(false, Duration::from_secs(1))));
    }
    assert!(before.elapsed() < Duration::from_secs(1));
    assert!(calls.try_recv().is_err());
    assert_eq!(Arc::strong_count(&workers.deliver), 1 + MAX_WORKERS);
    stalled.remove(0).1.send(true).unwrap();
    wait_for_workers(&workers, 2);
    assert!(!workers.submit(request(true, short)));
    let (quiet, id, release) = calls.try_recv().unwrap();
    assert!(quiet);
    assert!(stalled.iter().all(|(other, _)| *other != id));
    stalled.push((id, release));
    for (_, release) in stalled {
        release.send(true).unwrap();
    }
    wait_for_workers(&workers, 0);
    assert!(calls.try_recv().is_err());
    for answer in [false, true] {
        std::thread::scope(|scope| {
            let pending = scope.spawn(|| workers.submit(request(false, short)));
            let (quiet, _, release) = calls.recv_timeout(short).unwrap();
            assert!(!quiet);
            release.send(answer).unwrap();
            assert_eq!(pending.join().unwrap(), answer);
        });
    }
}

#[test]
#[ignore = "run alone for cold start and process private bytes, never calls Show"]
fn prepare_only() {
    let bytes = || crate::ownprocess::memory().unwrap().0;
    let before = bytes();
    let start = Instant::now();
    let prepare = |quiet| {
        crate::presence::with_winrt(|| {
            let (_notifier, toast) = request(quiet, Duration::from_secs(20)).prepare().unwrap();
            assert_eq!(toast.SuppressPopup().unwrap(), quiet);
            assert!(toast.Tag().unwrap().is_empty());
            assert!(toast.Group().unwrap().is_empty());
            Some(())
        })
        .unwrap()
    };
    prepare(false);
    eprintln!(
        "first {:?}, private bytes {} -> {}",
        start.elapsed(),
        before,
        bytes()
    );
    for batch in 1..=20 {
        for i in 0..100 {
            prepare(i % 2 == 0);
        }
        eprintln!("{}: {}", batch * 100, bytes());
    }
}

#[test]
fn a_poisoned_deadline_does_not_silence_the_worker() {
    let worker = Workers::new(|_| true);
    assert!(worker.submit(request(false, Duration::from_secs(1))));
    let active = worker
        .current
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .active
        .clone();
    assert!(
        std::panic::catch_unwind(|| {
            let _guard = active.lock().unwrap();
            panic!("poison deadline");
        })
        .is_err()
    );
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = worker.current.lock().unwrap();
            panic!("poison selection");
        }))
        .is_err()
    );
    assert!(worker.submit(request(false, Duration::from_secs(1))));
}

#[test]
fn two_more_notices_pass_a_hung_call() {
    let worker = OnceLock::new();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let (sent, calls) = mpsc::channel();
    let deliver = move |r: Request| {
        sent.send(std::thread::current().id()).unwrap();
        if r.quiet {
            let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
        }
        true
    };
    let deliver = Arc::new(deliver);
    let show = |quiet| {
        let f = deliver.clone();
        show_with(
            &worker,
            move |r| f(r),
            "<toast/>",
            "id",
            quiet,
            Duration::from_millis(200),
        )
    };
    assert!(!show(true));
    let first = calls.try_recv().unwrap();
    assert!(show(false));
    assert!(show(false));
    let second = calls.try_recv().unwrap();
    assert_ne!(first, second);
    assert_eq!(second, calls.try_recv().unwrap());
    release.send(()).unwrap();
    wait_for_workers(worker.get().unwrap(), 1);
    assert!(calls.try_recv().is_err());
}

#[test]
fn ordinary_show_reuses_one_thread() {
    let worker = OnceLock::new();
    static THREAD: OnceLock<std::thread::ThreadId> = OnceLock::new();
    let r = request(false, Duration::from_secs(20));
    let show = || {
        show_with(
            &worker,
            |_| {
                let id = std::thread::current().id();
                assert_eq!(*THREAD.get_or_init(|| id), id);
                true
            },
            &r.xml,
            &r.id,
            false,
            Duration::from_secs(20),
        )
    };
    assert!(show());
    let mut samples = [Duration::ZERO; 5];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..1000 {
            assert!(show());
        }
        *sample = start.elapsed() / 1000;
    }
    samples.sort();
    eprintln!("show per call: {samples:?}");
}
