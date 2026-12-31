//! A check asks where the capability stands before every question to GitHub, and a save leaves a whole file or none.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::policy::Policy;
use crate::registry;
use crate::report::github::{Answer, Call, RunError};

/// The capability, on until gh has answered `off_after` calls; `paused` never.
struct Standing {
    asked: Arc<AtomicUsize>,
    off_after: usize,
}

impl Runtime for Standing {
    fn policy(&self) -> Result<Policy, String> {
        Ok(crate::policy::none())
    }
    fn state_of(&self, _: &str) -> Result<Option<ArmingState>, String> {
        let on = self.asked.load(Ordering::SeqCst) < self.off_after;
        Ok(Some(if on {
            ArmingState::Armed
        } else {
            ArmingState::Off
        }))
    }
    fn stored_state(&self, _: &str) -> Result<Option<ArmingState>, String> {
        Ok(None)
    }
    fn trip(&self, _: &str, _: OffReason) {}
    fn note(&self, _: &CapabilityDef, _: &str, _: f64) -> Result<(), String> {
        Ok(())
    }
}

/// gh signed in as the report's login, with nothing of it on GitHub yet.
struct Gh(Arc<AtomicUsize>);

impl Runner for Gh {
    fn run(&self, call: &Call) -> Result<Answer, RunError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let words = call.argv[1..].join(" ");
        Ok(if words.starts_with("auth") {
            (0, String::new(), String::new())
        } else if words.contains(" user ") {
            (0, "ExampleUser".into(), String::new())
        } else if words.contains("/pulls") || words.ends_with(github::COMMUNITY) {
            (0, "[]".into(), String::new())
        } else {
            (1, String::new(), "gh: Not Found (HTTP 404)".into())
        })
    }
}

struct Nobody;

impl Facts for Nobody {
    fn product_version(&self) -> String {
        "0".into()
    }
    fn windows_version(&self) -> Option<String> {
        None
    }
}

impl CodexHome for Nobody {
    fn home(&self, _: &Paths) -> Result<PathBuf, String> {
        Err("unasked".into())
    }
}

impl Tokens for Nobody {
    fn hex(&self, count: usize) -> String {
        "0".repeat(count * 2)
    }
}

impl HomeMutex for Nobody {
    fn take(&self) -> Result<bool, crate::report::seam::Busy> {
        Ok(false)
    }
    fn give(&self) {}
}

fn flow(home: &Path, asked: &Arc<AtomicUsize>) -> Arc<Flow> {
    let home = home.to_str().unwrap();
    let os = car_config::Os::here(false, Arc::new(car_control::host::Probe));
    let paths = Paths::new(Some(home), home, &|_| None, os).unwrap();
    // Paused where it cannot be read, and until it is turned on: a store of its own that is on.
    car_store::session::Store::open(
        Path::new(&paths.state_dir),
        Arc::new(car_control::host::Probe),
    )
    .and_then(|store| store.set_enabled(true, 1.0))
    .unwrap();
    let config = Config {
        runner: Arc::new(Gh(Arc::clone(asked))),
        find: Some(Arc::new(|| Some("gh.exe".into()))),
        make_mutex: Box::new(|_| Box::new(Nobody)),
        sleep: Arc::new(|_| ()),
        clock: Arc::new(|| 0.0),
        product_version: None,
        windows: None,
        codex_home: None,
        view: None,
        watcher: Arc::new(|| None),
        facts: Arc::new(Nobody),
        homes: Arc::new(Nobody),
        os: Arc::new(car_codex::system::PolicyOs),
        local_clock: Arc::new(car_platform::localclock::Crt),
        tokens: Arc::new(Nobody),
        unsafe_extra: Vec::new(),
        #[cfg(feature = "proxy-test")]
        patched: None,
    };
    Flow::new(paths, config)
}

#[test]
fn a_check_asks_github_nothing_more_once_the_capability_is_off() {
    let home = std::env::temp_dir().join(format!("car-report-off-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let definition = registry::shipped(false)
        .unwrap()
        .get("compat_report")
        .unwrap()
        .clone();
    let build = Build {
        raw: "{}".into(),
        document: car_machine::compat::loads(r#"{"codex_version":"codex-cli 0.158.0"}"#).unwrap(),
        login: "ExampleUser".into(),
        sha256: "0".repeat(64),
    };
    for off_after in [0, 1, 2, 5] {
        let asked = Arc::new(AtomicUsize::new(0));
        let flow = flow(&home, &asked);
        let runtime: Arc<dyn Runtime> = Arc::new(Standing {
            asked: Arc::clone(&asked),
            off_after,
        });
        let status = flow
            .check(&runtime, &definition, &build, &Arc::default())
            .unwrap();
        let status = status.into_object().unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), off_after, "{status:?}");
        assert_eq!(status["refusal"], Value::from("not_on"), "{off_after}");
    }
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_save_that_stops_part_way_leaves_nothing_and_can_be_tried_again() {
    let folder = std::env::temp_dir().join(format!("car-report-save-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("report.json");
    let full = || std::io::Error::from(std::io::ErrorKind::StorageFull);
    let stopped = whole_or_none(&file, |handle| {
        std::io::Write::write_all(handle, b"{\"half")?;
        Err(full())
    });
    assert!(stopped.is_err());
    assert!(
        !file.exists(),
        "half a report under the name that was chosen"
    );
    whole_or_none(&file, |handle| std::io::Write::write_all(handle, b"{}")).unwrap();
    let again = whole_or_none(&file, |_| Err(full())).unwrap_err();
    assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(
        std::fs::read(&file).unwrap(),
        b"{}",
        "never one that was there"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}
