//! `SystemHost::launch` - the start of the watcher by `setup`, the Dashboard's Start and the start with Codex - hands
//! the watcher none of its caller's pipes, as `subprocess.Popen(..., close_fds=True, every stream DEVNULL)` does
//! (seat instfix, review install2 B1).
//!
//! The shape the installers have: a caller reads this program's output until it ends (install.ps1's
//! `& $Core setup | ForEach-Object`, the setup program's readers). Here the caller is this test, the program is this
//! test binary in its `parent` role - it launches the watcher through `SystemHost::launch` and ends at once - and the
//! watcher is the same binary in its `watcher` role, which stays a few seconds. The caller's read must end when the
//! parent ends: a watcher that inherited the parent's output pipe would hold it open until the watcher ends.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use car_control::host::{Host, SystemHost};

const ROLE: &str = "CAR_LAUNCH_ROLE";
const WATCHER_STAYS: Duration = Duration::from_secs(8);

fn me() -> String {
    std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn role_argv() -> Vec<String> {
    vec![
        me(),
        "--ignored".into(),
        "--exact".into(),
        "role".into(),
        "--quiet".into(),
        "--nocapture".into(),
    ]
}

/// The two roles this binary plays when the proof starts it.
#[test]
#[ignore = "the parent and the watcher the proof starts, never a test of its own"]
fn role() {
    match std::env::var(ROLE).as_deref() {
        Ok("parent") => {
            // SAFETY of the call: this process's own environment, set before anything else reads it.
            unsafe { std::env::set_var(ROLE, "watcher") };
            let host = SystemHost::new(&std::env::temp_dir().to_string_lossy());
            let started = host.launch(
                &role_argv(),
                &std::env::temp_dir(),
                car_control::lifecycle::DETACHED,
            );
            println!("launched: {}", started.is_ok());
        }
        Ok("watcher") => std::thread::sleep(WATCHER_STAYS),
        _ => {}
    }
}

#[test]
fn the_watcher_launch_leaves_its_callers_pipe_to_close_with_the_caller() {
    let started = Instant::now();
    let mut parent = Command::new(me())
        .args(&role_argv()[1..])
        .env(ROLE, "parent")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut said = String::new();
    parent
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    let read_for = started.elapsed();
    assert!(parent.wait().unwrap().success());
    assert!(said.contains("launched: true"), "{said}");
    // The parent ends within a second or two; a watcher holding the pipe would keep it open for WATCHER_STAYS.
    assert!(
        read_for < WATCHER_STAYS - Duration::from_secs(3),
        "the caller read for {read_for:?}: the watcher held its pipe"
    );
    // The watcher is left to end by itself.
    std::thread::sleep(WATCHER_STAYS);
}
