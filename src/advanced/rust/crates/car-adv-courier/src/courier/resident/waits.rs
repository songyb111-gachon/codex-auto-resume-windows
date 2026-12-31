use super::*;
use std::sync::mpsc::{TryRecvError, sync_channel};

thread_local! {
    pub(super) static WAITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn the_mutex_name_keeps_its_storage() {
    let key = "courier-resident\0example";
    let mutex = car_platform::sync::Mutex::for_home("example", key, 0.0);
    let bytes = mutex.name.as_ptr();
    let name = into_name(mutex);
    assert_eq!(name, car_platform::names::mutex_name_for("example", key));
    eprintln!(
        "mutex name bytes copied: {}",
        usize::from(name.as_ptr() != bytes) * name.len()
    );
    assert_eq!(name.as_ptr(), bytes);
}

#[test]
fn a_blocked_poll_is_left_to_finish_after_one_wait() {
    let (release, blocked) = sync_channel(1);
    let (done, ended) = sync_channel(1);
    let thread = std::thread::spawn(move || {
        let _ = blocked.recv_timeout(Duration::from_secs(6));
        let _ = done.send(());
    });
    let before = Instant::now();
    join_poll(thread, None);
    let took = before.elapsed();
    let state = ended.try_recv();
    let _ = release.send(());
    ended.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(state, Err(TryRecvError::Empty));
    assert!((Duration::from_millis(950)..Duration::from_secs(4)).contains(&took));
    eprintln!("blocked poll: {} waits in {took:?}", WAITS.get());
    assert_eq!(WAITS.get(), 1);
}

#[test]
fn completion_including_unwind_releases_the_wait() {
    for panic in [false, true] {
        let (live, ended) = sync_channel::<()>(0);
        let thread = std::thread::spawn(move || {
            let _guard = live;
            std::thread::sleep(Duration::from_millis(50));
            assert!(!panic, "poll failed");
        });
        let start = Instant::now();
        join_poll(thread, None);
        assert_eq!(ended.try_recv(), Err(TryRecvError::Disconnected));
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}

#[test]
fn a_harness_can_still_answer_the_poll_on_this_thread() {
    static CALL: std::sync::OnceLock<Stop> = std::sync::OnceLock::new();
    let stop = CALL.get_or_init(Stop::new).clone();
    let thread = std::thread::spawn(move || assert!(stop.wait(3.0)));
    join_poll(
        thread,
        Some(|delay| {
            assert_eq!(delay, Duration::from_millis(10));
            CALL.get().unwrap().set();
            std::thread::sleep(delay);
        }),
    );
    assert!(CALL.get().unwrap().is_set());
}
