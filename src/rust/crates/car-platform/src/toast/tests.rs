use super::*;

fn request(quiet: bool, timeout: Duration) -> Request {
    Request {
        xml: r#"<toast><visual><binding template="ToastGeneric"><text>?? &amp; ????</text></binding></visual></toast>"#.into(),
        id: crate::startup::AUMID.into(),
        quiet,
        deadline: Instant::now() + timeout,
    }
}

#[test]
fn a_stalled_call_times_out_and_admits_no_more_until_it_returns() {
    let (release, wait) = mpsc::channel();
    let (entered, calls) = mpsc::channel();
    let worker = Worker::start(move |r| {
        entered.send(r.quiet).unwrap();
        wait.recv_timeout(Duration::from_secs(5)).unwrap()
    })
    .unwrap();
    let short = Duration::from_millis(200);
    assert!(!worker.submit(request(true, short)));
    assert_eq!(calls.try_recv(), Ok(true));
    let before = Instant::now();
    for _ in 0..1000 {
        assert!(!worker.submit(request(false, Duration::from_secs(1))));
    }
    assert!(before.elapsed() < Duration::from_secs(1));
    release.send(true).unwrap();
    while worker.active.lock().unwrap().is_some() {
        assert!(before.elapsed() < Duration::from_secs(2));
        std::thread::yield_now();
    }
    assert!(calls.try_recv().is_err());
    for answer in [false, true] {
        release.send(answer).unwrap();
        assert_eq!(worker.submit(request(false, short)), answer);
        assert_eq!(calls.try_recv(), Ok(false));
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
