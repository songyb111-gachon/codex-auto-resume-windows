//! What the evaluator looks at again: a report from a clock that was ahead, and bundled data it could not read.

use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use car_machine::json::Value;

use super::{Evaluator, Registry};
use crate::errors::{Error, Result};
use crate::system::{Platform, System};

/// A PC with no Codex on it.
struct Stand;

impl System for Stand {
    fn env(&self, _name: &str) -> Option<String> {
        None
    }
    fn processes_named(&self, _names: &[&str], _families: &[&str]) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }
    fn resource_users(&self, _paths: &[String]) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }
    fn process_identity(&self, _pid: &Value) -> Result<Value> {
        Err(Error::Os)
    }
    fn signer(&self, _path: &str) -> std::result::Result<String, Option<&'static str>> {
        Err(None)
    }
    fn own_pid(&self) -> i64 {
        1
    }
    fn monotonic(&self) -> f64 {
        0.0
    }
    fn resolve(&self, text: &str) -> Option<String> {
        Some(text.to_owned())
    }
    fn restart_manager_available(&self) -> bool {
        true
    }
    fn package_roots(&self, _family: &str) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
}

const NOW: f64 = 1_790_000_000.0;

struct World {
    folder: PathBuf,
    clock: Arc<Mutex<f64>>,
    evaluator: Evaluator,
}

impl World {
    fn new(tag: &str, bundled: impl FnOnce(&Path)) -> World {
        let folder = std::env::temp_dir().join(format!("car-again-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("codex")).unwrap();
        bundled(&folder.join("bundled.json"));
        let text = |name: &str| folder.join(name).to_string_lossy().into_owned();
        let registry = Registry {
            system: Arc::new(Stand),
            config: Platform::new().config,
            bundled: text("bundled.json"),
            reported: text("reported.json"),
            cache_file: text("cache.json"),
            report_file: text("compatibility.json"),
            version: "0.6.30".to_owned(),
        };
        let clock = Arc::new(Mutex::new(NOW));
        let read = clock.clone();
        let evaluator = Evaluator::new(
            registry,
            &text("codex"),
            None,
            None,
            Box::new(|_| {}),
            Box::new(move || *read.lock().unwrap()),
            None,
        );
        World {
            folder,
            clock,
            evaluator,
        }
    }

    fn tick(&mut self, now: f64) {
        *self.clock.lock().unwrap() = now;
        self.evaluator.tick(None, &[]).unwrap();
    }

    /// What a reader says of the report at `now`, and when the report is from.
    fn read(&self, now: f64) -> (&'static str, Option<f64>) {
        let file = &self.evaluator.registry.report_file;
        let (report, status) = crate::compat::views::read_report(file, now).unwrap();
        (status, report.map(|_| self.evaluator.last_at.unwrap()))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_report_from_a_clock_that_was_ahead_is_made_again() {
    let mut world = World::new("clock", |_| {});
    world.tick(NOW + 7200.0);
    assert_eq!(world.read(NOW + 7200.0), ("ok", Some(NOW + 7200.0)));
    world.tick(NOW);
    assert_eq!(world.read(NOW), ("ok", Some(NOW)));
}

#[test]
fn a_clock_put_back_by_as_much_as_a_reader_allows_makes_no_new_report() {
    let mut world = World::new("allowed", |_| {});
    world.tick(NOW + 300.0);
    world.tick(NOW);
    assert_eq!(world.read(NOW), ("ok", Some(NOW + 300.0)));
}

fn data() -> &'static [u8] {
    include_bytes!("../../../../../../codex_auto_resume/data/codex_compat.json")
}

#[test]
fn bundled_data_that_could_not_be_read_is_read_again() {
    let mut held = None;
    let mut world = World::new("bundled", |file| {
        std::fs::write(file, data()).unwrap();
        held = Some(File::options().read(true).share_mode(0).open(file).unwrap());
    });
    world.tick(NOW);
    assert_eq!(world.evaluator.bundled_state, "rejected");
    drop(held);
    // Not at every look.
    world.tick(NOW + 1.0);
    assert_eq!(world.evaluator.bundled_state, "rejected");
    world.evaluator.retry_bundled = Instant::now().checked_sub(Duration::from_secs(31));
    world.tick(NOW + 2.0);
    assert_eq!(world.evaluator.bundled_state, "ok");
    let report = world.evaluator.report.as_ref().unwrap();
    assert_eq!(report.data.bundled, "ok");
    assert!(world.evaluator.retry_bundled.is_none());
}

#[test]
fn bundled_data_that_is_damaged_or_not_there_is_not_asked_for_again() {
    for (tag, text) in [("absent", None), ("damaged", Some("{not json"))] {
        let world = World::new(tag, |file| {
            if let Some(text) = text {
                std::fs::write(file, text).unwrap();
            }
        });
        assert!(world.evaluator.retry_bundled.is_none(), "{tag}");
    }
}
