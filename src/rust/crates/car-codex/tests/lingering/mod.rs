//! An engine stand-in whose grandchild can keep an inherited pipe open.
use super::Stand;
use car_codex::transport::Backend;
use car_platform::spawn::{Spawn, Stream, SystemStarter};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[path = "../../../../tests/scratch.rs"]
mod scratch;
use scratch::Scratch;

pub fn start(arguments: &[&str]) {
    let me = std::env::current_exe().unwrap();
    let spawn =
        Spawn::new(std::iter::once(&*me.to_string_lossy()).chain(arguments.iter().copied()))
            .with_streams(Stream::Null, Stream::Inherit, Stream::Null);
    SystemStarter.start_listed(&spawn).expect("the grandchild");
}

// A grandchild can outlive the measured close. Windows denies write access
// while the copied image is in use. Wait outside the timing assertion and
// before the folder guard runs, including when a check unwinds.
pub struct EngineCopy(Scratch, u64);

impl Drop for EngineCopy {
    fn drop(&mut self) {
        let exe = self.0.join("bin/codex.exe");
        let deadline = Instant::now() + Duration::from_secs(self.1 + 10);
        while exe.exists() && std::fs::OpenOptions::new().write(true).open(&exe).is_err() {
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

pub fn backend(which: &str, longest: u64) -> (EngineCopy, Backend) {
    let scratch = Scratch::new(&format!("checks-{which}"));
    let bin = scratch.join("bin");
    let home = scratch.join("home");
    std::fs::create_dir_all(&bin).expect("a scratch bin");
    std::fs::create_dir_all(&home).expect("a scratch home");
    let exe = bin.join("codex.exe");
    std::fs::copy(std::env::current_exe().expect("this test"), &exe).expect("the engine copy");
    let backend = Backend::new(
        Arc::new(Stand),
        &home.to_string_lossy(),
        &exe.to_string_lossy(),
        false,
        "0.6.27-alpha",
    );
    (EngineCopy(scratch, longest), backend)
}
