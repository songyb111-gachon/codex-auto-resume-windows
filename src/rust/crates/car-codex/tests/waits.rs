//! The child signals readiness so that process creation and loader time are outside the deadline.
#[path = "../src/wait.rs"]
mod wait;
use car_platform::{
    spawn::{Spawn, Stream, SystemStarter},
    win,
};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// One measured wait at a time: `cpu` counts this whole process, and the other test starts children beside it.
static ALONE: Mutex<()> = Mutex::new(());

#[test]
fn stand_in() {
    let Ok(ms) = std::env::var("CAR_WAIT_TEST_MS") else {
        return;
    };
    println!("ready");
    std::io::stdout().flush().unwrap();
    std::io::stdin().read_exact(&mut [0]).unwrap();
    let until = Instant::now() + Duration::from_millis(ms.parse().unwrap());
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        std::thread::park_timeout(left);
    }
    std::process::exit(0);
}

fn cpu() -> Duration {
    let process = win::open_process(0x1000, std::process::id()).unwrap();
    let [_, _, kernel, user] = win::process_times(process.raw()).unwrap();
    Duration::from_nanos((kernel + user) * 100)
}

/// Whether the child ended well, how long the wait took, what it cost this process, and how long after the child was
/// gone it answered: Windows records when a process ended, so neither the child's own timer nor its last work counts.
fn timed(exit: u64, limit: Duration) -> (bool, Duration, Duration, Duration) {
    let _alone = ALONE.lock().unwrap_or_else(|broken| broken.into_inner());
    let mut vars: Vec<_> = std::env::vars_os().collect();
    vars.push(("CAR_WAIT_TEST_MS".into(), exit.to_string().into()));
    let spawn = Spawn::new(vec![
        std::env::current_exe().unwrap().display().to_string(),
        "--exact".into(),
        "stand_in".into(),
        "--nocapture".into(),
    ])
    .with_env(vars)
    .with_streams(Stream::Piped, Stream::Piped, Stream::Null);
    let mut child = SystemStarter.start_listed_guarded(&spawn, true).unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    assert!(stdout.lines().any(|s| s.unwrap().ends_with("ready")));
    let watched = win::open_process(0x1000, child.id()).unwrap();
    let start_cpu = cpu();
    let begin = Instant::now();
    child.stdin.take().unwrap().write_all(&[1]).unwrap();
    let status = wait::until(&mut child, begin + limit).unwrap();
    let elapsed = begin.elapsed();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let used = cpu() - start_cpu;
    let [_, ended, _, _] = win::process_times(watched.raw()).unwrap();
    // FILETIME counts 100 ns from 1601.
    let ended = Duration::from_nanos(ended.saturating_sub(116_444_736_000_000_000) * 100);
    let late = now.saturating_sub(ended);
    if status.is_none() {
        let _ = child.kill();
        child.wait().unwrap();
    }
    eprintln!("exit={exit} limit={limit:?} wall={elapsed:?} late={late:?} cpu={used:?}");
    (status.is_some_and(|s| s.success()), elapsed, used, late)
}

#[test]
fn sees_the_exit_as_it_happens() {
    let mut late: Vec<_> = (0..7)
        .map(|_| {
            let (done, _, _, late) = timed(300, Duration::from_secs(60));
            assert!(done);
            late
        })
        .collect();
    late.sort();
    // The clock Windows stamps an exit with moves in steps of up to 16 ms.
    assert!(late[3] <= Duration::from_millis(20 + 16), "{late:?}");
}

#[test]
fn ten_seconds_cost_less_than_50ms_and_expire_within_20ms() {
    let limit = Duration::from_secs(10);
    let (done, elapsed, used, _) = timed(60000, limit);
    assert!(!done && elapsed >= limit && elapsed <= limit + Duration::from_millis(20));
    assert!(used < Duration::from_millis(50));
}
