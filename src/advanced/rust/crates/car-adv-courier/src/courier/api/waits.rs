use super::*;
#[path = "../../../tests/listener/service.rs"]
mod fixture;
use fixture::service;
use std::io::ErrorKind;

thread_local! {
    pub(super) static SHUTDOWN_WAKES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn shutdown_is_signalled_even_if_the_worker_panics() {
    let (alive, finished) = mpsc::sync_channel::<()>(0);
    let mut server = Running {
        port: 0,
        addresses: vec![],
        wakes: Arc::default(),
        worker: Some((
            ListenerStop::new().unwrap(),
            std::thread::spawn(move || {
                let _held = alive;
                std::thread::sleep(Duration::from_millis(150));
                panic!("worker failed");
            }),
        )),
    };
    let start = Instant::now();
    server.close();
    let elapsed = start.elapsed();
    assert_eq!(finished.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    server.close();
    assert!(elapsed < Duration::from_secs(1));
    assert_eq!(SHUTDOWN_WAKES.get(), 1);
}

#[test]
fn a_stuck_worker_gets_one_bounded_wait() {
    let (release, blocked) = mpsc::sync_channel(1);
    let (report, ended) = mpsc::sync_channel(1);
    let stop = ListenerStop::new().unwrap();
    let mut server = Running {
        port: 0,
        addresses: vec![],
        wakes: Arc::default(),
        worker: Some((
            stop.clone(),
            std::thread::spawn(move || {
                let _ = blocked.recv_timeout(Duration::from_secs(6));
                let _ = report.send(());
            }),
        )),
    };
    let before = Instant::now();
    server.close();
    server.close();
    let took = before.elapsed();
    let _ = release.send(());
    ended.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(stop.stopped(0));
    assert!(
        (Duration::from_millis(1950)..Duration::from_secs(4)).contains(&took),
        "{took:?}"
    );
    assert_eq!(SHUTDOWN_WAKES.get(), 1);
}

#[test]
fn drop_also_releases_a_waiting_listener() {
    let (started, released) = mpsc::sync_channel(1);
    let mut config = service();
    config.replaced = Some(Arc::new(Requests { started }));
    let server = start(config, 0).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    let port = server.port;
    drop(server);
    assert_eq!(
        released.recv_timeout(Duration::from_secs(2)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
    start(service(), port).unwrap().close();
}

#[test]
fn idle_hour_and_error_pause() {
    let mut elapsed = Duration::ZERO;
    let mut wakes = 0;
    while elapsed < Duration::from_secs(3600) {
        let Some(limit) = retry_after(ErrorKind::WouldBlock) else {
            break;
        };
        assert!(!limit.is_zero());
        elapsed += limit;
        wakes += 1;
    }
    assert_eq!(
        (wakes, retry_after(ErrorKind::Other)),
        (0, Some(Duration::from_millis(20)))
    );
}

#[test]
fn idle_listener_sleeps_until_stopped() {
    let mut server = start(service(), 0).unwrap();
    std::thread::sleep(Duration::from_secs(10));
    let wakes = server.wakes.load(Ordering::SeqCst);
    let before = Instant::now();
    server.close();
    let elapsed = before.elapsed();
    eprintln!("10 s idle, {wakes} wakes, close {elapsed:?}");
    assert!(elapsed < Duration::from_secs(1));
    assert_eq!(wakes, 0);
}

#[test]
fn stopping_twice_before_accept_wins_over_an_already_queued_client() {
    let listener = Listener::bind(LOOPBACK, 0, 8).unwrap();
    let stop = ListenerStop::new().unwrap();
    let _client = connect(listener.port().unwrap().into());
    stop.signal();
    stop.signal();
    assert!(stop.stopped(0));
    assert!(listener.accept(&stop).unwrap().is_none());
    assert!(stop.stopped(0));
}

struct Requests {
    started: mpsc::SyncSender<()>,
}

impl Replaced for Requests {
    fn deadline(&self) -> Option<f64> {
        self.started.try_send(()).unwrap();
        Some(2.0)
    }
    fn client_of(&self, _: &str) -> Option<String> {
        None
    }
    fn host_allowed(&self, _: &str, _: i64, _: bool) -> Option<Result<bool, ()>> {
        None
    }
    fn compare(&self, _: &[u8], _: &[u8]) -> Option<bool> {
        None
    }
}

#[test]
fn ten_clients_eight_slots_and_a_stop_during_a_partial_request() {
    let (started, ready) = mpsc::sync_channel(10);
    let mut config = service();
    config.replaced = Some(Arc::new(Requests { started }));
    let mut server = start(config, 0).unwrap();
    let port = server.port;
    let mut clients: Vec<_> = (0..8).map(|_| connect(port)).collect();
    for _ in 0..8 {
        ready.recv_timeout(Duration::from_secs(3)).unwrap();
    }
    let mut split = clients.pop().unwrap();
    write!(split, "GET /missing HTTP/1.0\r\nHost: ").unwrap();
    let overflow = [connect(port), connect(port)];
    assert_eq!(overflow.map(read), [Vec::<u8>::new(), Vec::new()]);
    server.close();
    server.close();
    assert!(
        TcpStream::connect_timeout(
            &std::net::SocketAddr::from((LOOPBACK, port as u16)),
            Duration::from_millis(100)
        )
        .is_err()
    );
    let first = crate::state::session::wall_clock() as i64;
    write!(split, "localhost:{port}\r\n\r\n").unwrap();
    let received = read(split);
    let last = crate::state::session::wall_clock() as i64;
    let answer = refuse(404, "not_found", vec![]);
    assert!((first..=last).any(|at| written(&answer, false, false, at as f64) == received));
    for client in clients {
        assert!(read(client).is_empty());
    }
    // The last request owns the last service reference, including its sender.
    assert_eq!(
        ready.recv_timeout(Duration::from_secs(3)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

fn connect(port: i64) -> TcpStream {
    let stream = TcpStream::connect(std::net::SocketAddr::from((LOOPBACK, port as u16))).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    stream
}

fn read(mut stream: TcpStream) -> Vec<u8> {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).unwrap();
    bytes
}

#[test]
fn whole_answers_in_order_including_a_split_request() {
    let mut server = start(service(), 0).unwrap();
    let port = server.port;
    assert_eq!(server.addresses(), Vec::<String>::new());
    for (path, host, status, reason) in [
        ("/missing", "localhost", 404, "not_found"),
        ("/missing", "invalid", 421, "misdirected"),
        ("/pause", "127.0.0.1", 405, "method"),
    ] {
        let mut stream = connect(port);
        let first = crate::state::session::wall_clock() as i64;
        write!(stream, "GET {path} HTTP/1.0\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(40));
        write!(stream, "Host: {host}:{port}\r\n\r\n").unwrap();
        let received = read(stream);
        let last = crate::state::session::wall_clock() as i64;
        let extra = if status == 405 {
            vec![("Allow", "POST".to_owned())]
        } else {
            vec![]
        };
        let answer = refuse(status, reason, extra);
        assert!(
            (first..=last).any(|at| written(&answer, false, false, at as f64) == received),
            "{received:?}"
        );
    }
    server.close();
}

#[test]
fn a_panic_in_one_look_for_a_connection_never_ends_the_server() {
    let stop = ListenerStop::new().unwrap();
    let mut looks = 0;
    serve_until(&stop, || {
        looks += 1;
        if looks == 1 {
            panic!("one connection's panic");
        }
        if looks == 3 {
            stop.signal();
        }
    });
    assert_eq!(looks, 3);
}
