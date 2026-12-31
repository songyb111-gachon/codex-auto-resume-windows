use super::*;

pub(super) fn interrupt(fresh: bool, after: &'static str) -> Scratch {
    let s = seed(fresh);
    let guard = crate::points::observe(move |action, _| {
        if action == after {
            return Err(Unreadable::Denied);
        }
        Ok(())
    });
    assert!(
        scenario(fresh)
            .run_install(&s, flags(fresh), false)
            .is_err(),
        "{after}"
    );
    drop(guard);
    s
}
pub(super) fn recovered(s: &Scratch, fresh: bool) -> Case {
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    let answer = case.run_install(s, flags(fresh), false);
    assert!(
        answer.is_ok() || case.restored,
        "{answer:?} {:?}",
        case.lines
    );
    if let Ok(success) = answer {
        use crate::outcome::{Success, Watcher};
        let confirmed = match success {
            Success::Fresh { confirmed } => confirmed,
            Success::Existing(_, status) => {
                matches!(status, Watcher::Running | Watcher::StartedAgain)
            }
        };
        assert_eq!(case.running == 0, confirmed, "{success:?} {:?}", case.calls);
    }
    consistent(s, fresh, case.restored);
    case
}
pub(super) fn consistent(s: &Scratch, fresh: bool, old: bool) {
    assert!(!old || !fresh);
    let get = |p: &str| fs::read(mapped(s, "home", p)).unwrap();
    assert_eq!(get(MANIFEST), if old { OLD } else { NEW });
    assert_eq!(fs::read(s.path("registration")).unwrap(), get(MANIFEST));
    assert_eq!(
        get(REQUIRED[0]),
        if old {
            b"old core" as &[u8]
        } else {
            b"content"
        }
    );
    assert_eq!(
        get(REQUIRED[1]),
        if old {
            b"old runtime" as &[u8]
        } else {
            b"content"
        }
    );
    for path in &REQUIRED[4..] {
        assert_eq!(get(path), if old { b"old" as &[u8] } else { b"content" });
    }
    assert_eq!(
        get(records::KEPT),
        if old {
            b"old installer" as &[u8]
        } else {
            b"this installer"
        }
    );
    assert_eq!(get(DLL), if old { b"old" } else { b"new" });
    assert_eq!(s.path(r"home\accounts\scratch").exists(), old);
    for name in [PHASE, JOURNAL, records::TAG] {
        assert!(!mapped(s, "home", name).exists(), "{name}");
    }
    if !fresh {
        assert_eq!(get(r"config\keep"), b"data");
        assert_eq!(
            get(&format!(r"{}\advanced.sqlite", records::backup::SETTINGS)),
            b"history"
        );
        assert_eq!(s.path(r"home\config\sign-in-left.txt").exists(), old);
        if old {
            assert_eq!(get(r"config\sign-in-left.txt"), b"off");
        }
        assert_eq!(fs::read(s.path("disabled")).unwrap(), [1]);
    }
}
#[test]
fn recover_boundaries() {
    for (event, old) in [
        ("moved", true),
        ("copied", true),
        ("replaced", true),
        ("exit", true),
        ("deleted", false),
        ("shortcut", false),
    ] {
        let s = interrupt(false, event);
        assert_eq!(recovered(&s, false).restored, old, "{event}");
    }
    recovered(&interrupt(true, "copied"), true);
}

/// After a cut the older version's own installer may be used, and finish: it knows nothing of this one's record.
/// What that record planned is over. It neither stops the next installation nor decides anything in it.
#[test]
fn another_installation_after_a_cut_ends_what_the_record_says() {
    for event in [
        "stop", "moved", "copied", "replaced", "exit", "staged", "shortcut",
    ] {
        let s = interrupt(false, event);
        for entry in fs::read_dir(s.path("home")).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            if name == "app" || name == "runtime" || name.contains(".old-") {
                if path.is_dir() {
                    fs::remove_dir_all(path).unwrap();
                } else {
                    fs::remove_file(path).unwrap();
                }
            } else if name.ends_with(".migrating")
                || [JOURNAL, records::PENDING, records::CHOICE].contains(&name.as_str())
            {
                fs::remove_file(path).unwrap();
            }
        }
        let _ = fs::remove_file(mapped(&s, "home", &format!("{}.migrating", records::KEPT)));
        s.put(&format!(r"home\{MANIFEST}"), OLD);
        for name in REQUIRED[..4].iter().chain(WATCHER.iter()) {
            s.put(&format!(r"home\{name}"), "older again");
        }
        s.put(&format!(r"home\{DLL}"), "older again");
        let mut case = Case {
            recover: true,
            running: 1,
            problem: "later",
            ..Default::default()
        };
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_ok(), "{event} {answer:?} {:?}", case.lines);
        assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
        assert!(!mapped(&s, "home", PHASE).exists());
        // Their deletion was approved for a change that is over.
        let kept = s.path(r"home\accounts\scratch").exists();
        assert_eq!(kept, event != "shortcut", "{event}");
        assert!(
            !case.lines.contains(&M::AccountsDeleted.line().text),
            "{event}"
        );
    }
}

/// Windows gives a folder with a long name a second, short one (`RUNNER~1`), and a variable may hold either. The
/// home is the same one, whichever a run is given.
#[test]
fn a_home_is_recovered_by_its_short_name() {
    for (event, old) in [("moved", true), ("copied", true), ("shortcut", false)] {
        let s = interrupt(false, event);
        let Some(short) = car_platform::setup::short_path(&s.0).filter(|p| *p != s.0) else {
            return; // this volume keeps no short names
        };
        let named = std::mem::ManuallyDrop::new(Scratch(short));
        let case = recovered(&named, false);
        assert_eq!(case.restored, old, "{event} {:?}", case.lines);
    }
}
#[test]
fn unknown_never_clears_a_watcher() {
    let s = seed(false);
    let lock = s.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let folder = Folder::open(&s.path("home")).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(folder.path().to_str().unwrap()))
        .unwrap();
    let desk = Desk(
        s.0.clone(),
        Cell::default(),
        Cell::default(),
        Cell::default(),
        Cell::default(),
        "",
    );
    let site = windows::Installation {
        proof: &proof,
        catalog: &desk,
        clock: &desk,
        search: Search {
            installer: 1,
            starter: None,
            cache: None,
        },
    };
    for status in [None, Some(2), Some(3), Some(-1), Some(1)] {
        assert_eq!(site.watcher_ended(|| status).unwrap(), status == Some(1));
    }
}

#[test]
fn a_second_cut_during_recovery() {
    let events = trace(false);
    for (first, second) in [
        ("exit:setup", "undo checkpoint:Reversing"),
        ("exit:setup", "reversed:app.old-20260101121314-new"),
        ("exit:setup", "reversed:runtime.old-20260101121314-new"),
        ("exit:setup", "reversed:app"),
        ("exit:setup", "reversed:runtime"),
        ("exit:setup", "root restored:CodexAutoResumeSettings.exe"),
        ("exit:setup", "old setup:exit"),
        ("exit:setup", "undo checkpoint:Registered"),
        ("deleted:accounts", "settled:plugin"),
        ("shortcut:", "doctor:"),
    ] {
        let s = seed(false);
        let i = events.iter().position(|v| v == first).unwrap();
        stop_at(&s, false, i, first);
        stop_at(&s, false, 0, second);
        recovered(&s, false);
    }
}

#[test]
fn a_held_original_reverses_the_restoration_moves() {
    let s = interrupt(false, "exit");
    // Read and write sharing, no rename sharing on the directory itself.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .custom_flags(0x02000000)
        .open(s.path(r"home\runtime.old-20260101121314"))
        .unwrap();
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    let failure = case.run_install(&s, ARGS, false).unwrap_err();
    assert!(
        !case.restored && case.lines.contains(&M::RestoreFailed.line().text),
        "{failure:?} {:?}",
        case.lines
    );
    assert_eq!(failure.recovery, Some(Recovery::Partial));
    intact(&s, false);
    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
    assert_eq!(
        fs::read(mapped(&s, "home", REQUIRED[1])).unwrap(),
        b"content"
    );
    assert!(!case.lines.contains(&M::PreserveJournal.line().text));
    drop(held);
    assert!(recovered(&s, false).restored);
}

#[test]
fn registration_failure_is_retryable_and_an_uncertain_start_remains_due() {
    let s = interrupt(false, "exit");
    let mut case = Case {
        recover: true,
        running: 1,
        setup: 1,
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(!case.restored && case.lines.contains(&M::RegistrationFailed.line().text));
    assert!(!case.lines.contains(&M::PreserveJournal.line().text));
    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), OLD);
    assert!(mapped(&s, "home", PHASE).exists());
    case.setup = 2;
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(
        case.restored && case.lines.contains(&M::RestartUnconfirmed.line().text),
        "{:?}",
        case.lines
    );
    consistent(&s, false, true);
    assert_eq!(
        records::pending(&Folder::open(&s.path("home")).unwrap(), "1.1.0"),
        Ok(records::State::OwedStart)
    );
}

#[test]
fn new_accounts_survive_a_commit_retry() {
    for event in ["staged", "deleted"] {
        let s = interrupt(false, event);
        s.put(r"home\accounts\created-later", b"mine");
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, ARGS, false).unwrap();
        assert_eq!(
            fs::read(s.path(r"home\accounts\created-later")).unwrap(),
            b"mine"
        );
    }
}
