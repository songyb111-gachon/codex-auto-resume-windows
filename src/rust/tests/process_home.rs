//! The private registry and some CLI log handles live until process exit.
//! A parent with no handles in the test directory waits for the worker, then
//! releases its own scratch home even when the worker fails.
use car_platform::spawn::{Spawn, Stream, SystemStarter};

use crate::scratch::Scratch;

pub fn in_parent(args: &[&str]) -> bool {
    const WORKER: &str = "CAR_TEST_PRIVATE_TEMP";
    if std::env::var_os(WORKER).is_some() {
        return false;
    }
    let root = Scratch::new("worker");
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(key, _)| {
            let key = key.to_string_lossy();
            !key.eq_ignore_ascii_case("TMP") && !key.eq_ignore_ascii_case("TEMP")
        })
        .collect();
    for name in ["TMP", "TEMP"] {
        env.push((name.into(), root.as_os_str().to_owned()));
    }
    env.push((WORKER.into(), "1".into()));
    let exe = std::env::current_exe().unwrap();
    let run = Spawn::new(std::iter::once(&*exe.to_string_lossy()).chain(args.iter().copied()))
        .with_env(env)
        .with_streams(Stream::Null, Stream::Inherit, Stream::Inherit);
    let mut child = SystemStarter.start_listed(&run).unwrap();
    let status = child.wait().unwrap();
    drop(child);
    drop(root);
    assert!(status.success(), "worker failed: {status}");
    true
}
