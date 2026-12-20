//! Exercise the real backend's discovery-to-lock boundary on a scratch engine and synthetic
//! Restart Manager answers. Only --version and queue --help can run here. No real Codex home.

#[path = "support/desktop.rs"]
mod desktop;

use std::sync::Arc;

use car_codex::transport::Backend;
use desktop::{Stand, home, main_path, row};

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--version") {
        println!("codex-cli 0.0.0-pairing-test");
        return;
    }
    if args.iter().any(|arg| arg == "--help") && args.iter().any(|arg| arg == "queue") {
        println!("Usage: codex queue --thread <THREAD> --message <MESSAGE>");
        return;
    }
    assert!(!args.iter().any(|arg| arg == "queue" || arg == "app-server"));
    let scratch = home();
    let folder = scratch.join("thread-writer-locks");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join(format!("{THREAD}.lock")), []).unwrap();
    let file = scratch.join("codex.exe");
    std::fs::copy(std::env::current_exe().unwrap(), &file).unwrap();
    let path = file.to_string_lossy();
    let second = scratch.join("updated").join("codex.exe");
    std::fs::create_dir(second.parent().unwrap()).unwrap();
    std::fs::copy(&file, &second).unwrap();
    let updated = second.to_string_lossy();
    let app = main_path("26.1215.5372.0");
    let rows = vec![
        row(10, 1, &app, 100, true),
        row(11, 10, &app, 110, true),
        row(21, 10, &path, 120, false),    // exec-server
        row(20, 11, &path, 130, false),    // app-server
        row(22, 1, &path, 140, false),     // separate CLI session
        row(23, 11, &updated, 150, false), // a different build during an update
    ];
    let mut stand = Stand::new(rows, &[20]);
    stand.signed_engines = vec![path.to_string(), updated.to_string()];
    let stand = Arc::new(stand);
    let mut backend = Backend::new(
        stand.clone(),
        &scratch.to_string_lossy(),
        &path,
        true,
        "0.6.27",
    );
    let identity = backend.app_identity().unwrap().expect("paired app");
    assert_eq!(backend.server_holds, Some(true));
    for (locks, expected) in [
        (vec![(20, 130)], "loaded"),
        (vec![], "notLoaded"),
        (vec![(20, 131)], "unknown"), // reused pid
        (vec![(21, 120)], "unknown"), // sibling engine
        (vec![(20, 130), (21, 120)], "unknown"),
        (vec![(22, 140)], "elsewhere"),
    ] {
        *stand.locks.lock().unwrap() = locks.clone();
        assert_eq!(
            backend.loaded(THREAD, &identity).unwrap(),
            expected,
            "{locks:?}"
        );
    }
    *stand.locks.lock().unwrap() = vec![(20, 130)];
    assert_eq!(backend.loaded("invalid", &identity).unwrap(), "unknown");
    for holders in [vec![], vec![20, 21], vec![21]] {
        *stand.holders.lock().unwrap() = holders;
        assert_eq!(backend.loaded(THREAD, &identity).unwrap(), "unknown");
    }
    *stand.holders.lock().unwrap() = vec![23];
    backend.named_engine = true;
    assert!(backend.app_identity().unwrap().is_none());
    assert_eq!(backend.app_look_why, Some("named_engine"));
    assert_eq!(backend.served_elsewhere, vec![updated.to_string()]);
    assert_eq!(backend.codex_exe, path);
    assert_eq!(backend.loaded(THREAD, &identity).unwrap(), "unknown");
    drop(backend);
    // The exec-server a restart left, alone, with nobody seen holding the databases: paired and not proven. The conversation
    // is loaded only where that very process holds its lock, so the app-server that comes next is never mistaken for it.
    let mut left = Stand::new(
        vec![
            row(10, 1, &app, 100, true),
            row(21, 10, &path, 120, false),
            row(22, 1, &path, 140, false),
        ],
        &[],
    );
    left.signed_engines = vec![path.to_string()];
    let left = Arc::new(left);
    let mut backend = Backend::new(
        left.clone(),
        &scratch.to_string_lossy(),
        &path,
        false, // as the product asks: a holder is wanted, not required
        "0.6.27",
    );
    let identity = backend
        .app_identity()
        .unwrap()
        .expect("the one engine there is");
    assert_eq!(backend.server_holds, Some(false));
    for (locks, expected) in [
        (vec![], "notLoaded"),
        (vec![(20, 130)], "unknown"), // the app-server, started since
        (vec![(22, 140)], "unknown"), // a terminal's session: not told apart without proof
    ] {
        *left.locks.lock().unwrap() = locks.clone();
        assert_eq!(
            backend.loaded(THREAD, &identity).unwrap(),
            expected,
            "{locks:?}"
        );
    }
    std::fs::remove_dir_all(scratch).unwrap();
    println!("ok   exactly one writer with the paired server identity is loaded");
}
