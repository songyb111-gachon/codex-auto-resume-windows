//! Exit at a publication or effect, without unwinding any guards. The parent
//! owns the scratch directory and runs a fresh transaction on the same files.
use super::*;
use std::process::Stdio;

const CUT: &str = "CAR_DEPLOY_TEST_REMOVE_CUT";

#[test]
fn crash_worker() {
    let Ok(input) = std::env::var(CUT) else {
        return;
    };
    let (kind, cut) = input.split_once(' ').unwrap();
    let mut f = fixture();
    f.mode = "old-core";
    let wanted = cut.to_owned();
    let _observe = crate::points::observe(move |action, name| {
        if format!("{action}:{name}") == wanted {
            std::process::exit(74);
        }
        Ok(())
    });
    let args: &[&str] = if kind == "keep" {
        &["-Uninstall"]
    } else {
        &["-Uninstall", "-Purge"]
    };
    panic!("missed cut {cut}, exit {}", f.execute(args));
}

#[test]
fn every_removal_checkpoint_can_lose_the_worker_and_resume() {
    let mut cuts = vec![];
    for step in REMOVE.0 {
        for checkpoint in [Checkpoint::Intent, Checkpoint::Completed] {
            cuts.push(format!("{:?}:{checkpoint:?}", step.phase));
        }
    }
    for (action, name) in [
        ("created", PHASE),
        ("flushed", PHASE),
        ("stop", "watcher"),
        ("unregistered", "engine"),
        ("published", REMOVING),
        ("retired tree", "runtime"),
        ("retired tree", "app"),
        ("retired tree", "runtimes"),
        ("removed", "entry"),
        ("retired", records::KEPT),
        ("retired", REMOVING),
        ("retired", OWNER),
    ] {
        cuts.push(format!("{action}:{name}"));
    }
    for kind in ["keep", "purge"] {
        for cut in &cuts {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "home::tests::forward::uninstall::cuts::crash_worker",
                    "--nocapture",
                ])
                .env(CUT, format!("{kind} {cut}"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .creation_flags(0x08000000)
                .spawn()
                .unwrap();
            let start = std::time::Instant::now();
            let status = loop {
                if let Some(status) = child.try_wait().unwrap() {
                    break status;
                }
                if start.elapsed() > Duration::from_secs(90) {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("no answer {kind} {cut}");
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            assert_eq!(status.code(), Some(74), "{kind} {cut}");
            let s =
                Scratch(car_platform::setup::temp().join(format!("car-deploy-{}-0", child.id())));
            let mut f = Fixture {
                s,
                mode: "old-core",
                reg: FakeRegistry::new(),
                transcript: Transcript::default(),
                attempts: vec![],
                commands: vec![],
                confirmation: None,
                archive: false,
            };
            if !f.s.path(SCRIPT_PATH).exists() {
                f.archive = true;
            }
            if f.s.path(WINDOW).exists()
                && !cut.starts_with("retired:")
                && !cut.starts_with("FinishRemoval")
                && cut != "removed:entry"
                && cut != "RemoveEntry:Completed"
            {
                f.seed("standard", "home");
            }
            let args: &[&str] = if kind == "keep" {
                &["-Uninstall", "-Silent"]
            } else {
                &["-Uninstall", "-Purge"]
            };
            assert_eq!(f.execute(args), 0, "{kind} {cut}: {:?}", f.transcript.lines);
            assert!(
                addremove::read(&f.reg, "standard").unwrap().is_none(),
                "{kind} {cut}"
            );
            f.gone(&[RECORD, NOTE, MARK, WINDOW, SCRIPT_PATH, CORE_PATH]);
            if kind == "keep" {
                f.stays(&[STATE, r"home\accounts\a.dat"]);
            } else {
                f.gone(&["home"]);
            }
        }
    }
}
