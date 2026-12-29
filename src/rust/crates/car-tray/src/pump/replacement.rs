use super::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

#[derive(Default)]
struct Hour(AtomicU32, AtomicU32);
impl Core for Hour {
    fn next(&self, ms: u32) -> Option<String> {
        assert!((1..=1250).contains(&ms));
        self.1.fetch_add(1, Ordering::Relaxed);
        let end = self.0.fetch_add(ms, Ordering::Relaxed) + ms;
        (end >= 3_600_000).then(|| r#"{"kind":"ended"}"#.into())
    }
    fn stop(&self) -> i32 {
        panic!("no replacement")
    }
    fn post(&self, _: Action) -> Value {
        unreachable!()
    }
}

#[test]
fn an_idle_hour_checks_the_image_on_the_fallback_only() {
    let clock = Hour::default();
    let start = Instant::now();
    let mut checks = 0;
    pull(
        &clock,
        true,
        || {
            checks += 1;
            false
        },
        |v| {
            assert_eq!(v, decode(r#"{"kind":"ended"}"#));
            true
        },
        || start + Duration::from_millis(clock.0.load(Ordering::Relaxed).into()),
    );
    assert_eq!((checks, clock.1.load(Ordering::Relaxed)), (3000, 3000));
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static ID: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "tray-watch-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let scratch = Self(root);
        fs::create_dir(scratch.0.join("bin")).unwrap();
        fs::write(scratch.image(), b"old").unwrap();
        scratch
    }
    fn image(&self) -> PathBuf {
        self.0.join("bin/app.exe")
    }
    fn replace(&self, folder: bool) {
        if folder {
            fs::rename(self.0.join("bin"), self.0.join("old")).unwrap();
            fs::create_dir(self.0.join("bin")).unwrap();
        } else {
            fs::rename(self.image(), self.0.join("bin/old.exe")).unwrap();
        }
        fs::write(self.image(), b"new").unwrap();
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

// A real directory, with only the clock and core simulated. In the last
// case a stream of unrelated replies keeps interrupting the bounded wait.
struct Update {
    files: Scratch,
    folder: bool,
    busy: bool,
    elapsed: AtomicU32,
    stopped: AtomicU32,
}
impl Core for Update {
    fn next(&self, ms: u32) -> Option<String> {
        if self.stopped.load(Ordering::Relaxed) > 0 {
            return Some(r#"{"kind":"ended","exit_code":0}"#.into());
        }
        if self.elapsed.load(Ordering::Relaxed) == 0 {
            self.files.replace(self.folder);
        }
        let step = if self.busy { ms.min(91) } else { ms };
        let elapsed = self.elapsed.fetch_add(step, Ordering::Relaxed) + step;
        assert!(elapsed <= 1250, "old image still active after {elapsed} ms");
        self.busy.then(|| r#"{"kind":"snapshot"}"#.into())
    }
    fn stop(&self) -> i32 {
        self.stopped.fetch_add(1, Ordering::Relaxed);
        0
    }
    fn post(&self, _: Action) -> Value {
        unreachable!()
    }
}

#[test]
fn lost_notice_or_renamed_folder_still_stops_before_handover() {
    for (folder, busy) in [(false, false), (true, false), (true, true)] {
        let core = Update {
            files: Scratch::new(),
            folder,
            busy,
            elapsed: AtomicU32::new(0),
            stopped: AtomicU32::new(0),
        };
        let path = core.files.image();
        // Leave the live signal unread, including across the directory
        // rename. The unsupported case runs without a signal at all.
        let _lost = folder.then(|| FolderNotice::for_image(&path).unwrap());
        let moved = replacement(&path, &core.files.0);
        let start = Instant::now();
        let mut ended = false;
        pull(
            &core,
            folder,
            &moved,
            |v| {
                if text(&v, "kind") == "ended" {
                    assert_eq!(core.stopped.load(Ordering::Relaxed), 1);
                    assert_eq!(v, decode(r#"{"kind":"ended","exit_code":0}"#));
                    ended = true;
                }
                true
            },
            || start + Duration::from_millis(core.elapsed.load(Ordering::Relaxed).into()),
        );
        assert!(ended && !moved());
        assert_eq!(fs::read(path).unwrap(), b"new");
    }
}

#[test]
fn only_the_first_real_image_change_requests_a_stop() {
    let scratch = Scratch::new();
    let path = scratch.image();
    let moved = replacement(&path, &scratch.0);
    assert!(FolderNotice::for_image(&scratch.0.join("missing/app.exe")).is_none());
    let registry =
        car_platform::registry::WinRegistry::over(Default::default(), Default::default());
    let mut changes = car_platform::ui::tray::Changes::new(&registry);
    let watch = FolderNotice::for_image(&path).unwrap();
    fs::write(scratch.0.join("bin/other"), b"unrelated").unwrap();
    assert!(changes.rest(Duration::from_millis(200), Some(&watch)));
    assert!(!moved());
    drop(watch);
    let watch = FolderNotice::for_image(&path).unwrap();
    let old = scratch.0.join("old.exe");
    fs::rename(&path, &old).unwrap();
    assert!(changes.rest(Duration::from_millis(200), Some(&watch)));
    assert!(moved());
    fs::rename(old, &path).unwrap();
    assert!(!moved());
    scratch.replace(false);
    assert!(!moved());
}

#[test]
fn a_missing_image_at_either_end_preserves_the_original_rules() {
    let scratch = Scratch::new();
    let image = scratch.image();
    let other = scratch.0.join("bin/other.exe");
    let present = replacement(&image, &scratch.0);
    let unknown = replacement(&other, &scratch.0);
    fs::rename(image, other).unwrap();
    assert!(!unknown());
    assert!(present());
}

#[test]
fn review_temporary_move_without_a_folder_signal() {
    struct Brief {
        files: Scratch,
        elapsed: AtomicU32,
        stops: AtomicU32,
    }
    impl Core for Brief {
        fn next(&self, ms: u32) -> Option<String> {
            let before = self.elapsed.fetch_add(ms, Ordering::Relaxed);
            let after = before + ms;
            let old = self.files.0.join("old.exe");
            if before < 100 && after >= 100 {
                fs::rename(self.files.image(), &old).unwrap();
            }
            if before < 1000 && after >= 1000 {
                fs::rename(old, self.files.image()).unwrap();
            }
            (after >= 1500).then(|| r#"{"kind":"ended"}"#.into())
        }
        fn stop(&self) -> i32 {
            self.stops.fetch_add(1, Ordering::Relaxed);
            0
        }
        fn post(&self, _: Action) -> Value {
            unreachable!()
        }
    }
    let core = Brief {
        files: Scratch::new(),
        elapsed: AtomicU32::new(0),
        stops: AtomicU32::new(0),
    };
    let path = core.files.image();
    let probe = image_probe(&path);
    let original = probe().unwrap();
    let start = Instant::now();
    pull(
        &core,
        false,
        replacement(&path, &core.files.0),
        |v| {
            assert_eq!(v, decode(r#"{"kind":"ended"}"#));
            true
        },
        || start + Duration::from_millis(core.elapsed.load(Ordering::Relaxed).into()),
    );
    assert_eq!(
        (probe(), core.stops.load(Ordering::Relaxed)),
        (Some(original), 1)
    );
}
