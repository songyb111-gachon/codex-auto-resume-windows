//! Seat review10 (REVIEW-gate2 finding on seat coreport2's launch guard): `CAR_NO_REAL_LAUNCH` is said by the lane
//! (tests/rustdiff/shim.py at coreharness: "no window or program of ours started where the core reaches them - the
//! test's patches of ... subprocess are Python's") to keep every program of ours from starting, but car-platform's
//! guard sits in `SystemStarter::start_inheriting_nothing` and `handover::hand_over` only. The core's other starters -
//! `start_detached` (car-control SystemHost::launch: `start-watcher`, the Dashboard's Start, setup's watcher start;
//! car-bin's Dashboard after setup) and `start`/`start_guarded` (car-surface SystemLaunch: a card's link through
//! explorer.exe) - start their program with the guard set. Each half below FAILS while that is so.
//!
//! Safe by construction: the program is this PC's cmd.exe with CREATE_NO_WINDOW, and all it can do is leave an empty
//! file in this test's own scratch folder, as tests/realworld_guard.rs's launch half does.

use car_platform::realworld::NO_REAL_LAUNCH;
use car_platform::spawn::{Spawn, SystemStarter};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn marker_command(marker: &std::path::Path) -> Vec<String> {
    let comspec =
        std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
    // Plain words (no quote for list2cmdline to escape): the quoted form realworld_guard.rs uses leaves no file even
    // unguarded (tests/review10_marker_check.rs).
    vec![
        comspec,
        "/c".to_owned(),
        "type".to_owned(),
        "nul".to_owned(),
        ">".to_owned(),
        marker.display().to_string(),
    ]
}

#[test]
fn every_start_of_the_core_is_refused_where_the_launch_guard_is_set() {
    let folder =
        std::env::temp_dir().join(format!("car-v0627-review10-launch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let record = folder.join("launches.txt");
    // SAFETY: this file's one test, before anything else runs.
    unsafe {
        std::env::set_var("CAR_NO_REAL_ENGINE", "1");
        std::env::set_var(car_platform::powerdown::NO_POWER_ACTION, "1");
        std::env::set_var(NO_REAL_LAUNCH, &record);
    }
    let mut ran = Vec::new();

    // The guarded starter: refused and recorded (coreport2's own case, the control).
    let guarded = folder.join("inheriting_nothing.txt");
    let _ = SystemStarter.start_inheriting_nothing(
        &Spawn::new(marker_command(&guarded)).with_flags(CREATE_NO_WINDOW),
        false,
    );

    // start_detached: car-control SystemHost::launch (start-watcher, the Dashboard's Start), car-bin lib.rs's Dashboard.
    let detached = folder.join("detached.txt");
    if let Ok(mut child) = SystemStarter.start_detached(
        &Spawn::new(marker_command(&detached)).with_flags(CREATE_NO_WINDOW),
        false,
    ) {
        let _ = child.wait();
    }

    // start: car-surface SystemLaunch (a card's link handed to explorer.exe).
    let plain = folder.join("start.txt");
    if let Ok(mut child) =
        SystemStarter.start(&Spawn::new(marker_command(&plain)).with_flags(CREATE_NO_WINDOW))
    {
        let _ = child.wait();
    }

    std::thread::sleep(std::time::Duration::from_millis(500));
    for (name, marker) in [
        ("start_inheriting_nothing", &guarded),
        ("start_detached", &detached),
        ("start", &plain),
    ] {
        if marker.exists() {
            ran.push(name);
        }
    }
    let recorded = std::fs::read_to_string(&record).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        ran.is_empty(),
        "started with CAR_NO_REAL_LAUNCH set: {ran:?}; the guard recorded only:\n{recorded}"
    );
}
