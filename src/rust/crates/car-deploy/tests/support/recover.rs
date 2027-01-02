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

/// An older version's watcher starts through this file. This one reads it nowhere, and a version put back needs it.
#[test]
fn the_launcher_a_python_version_left_goes_with_it_and_stays_where_it_is_put_back() {
    const LAUNCHER: &str = r"home\watcher-launcher.py";
    for setup in [0, 1] {
        let s = seed(false);
        s.put(LAUNCHER, b"launcher");
        let mut case = Case {
            recover: true,
            running: 1,
            setup,
            ..Default::default()
        };
        let answer = case.run_install(&s, ARGS, false);
        assert_eq!(answer.is_ok(), setup == 0, "{answer:?} {:?}", case.lines);
        assert_eq!(s.path(LAUNCHER).exists(), setup == 1, "{:?}", case.lines);
        assert!(!case.lines.iter().any(|line| line.contains("launcher")));
    }
}

/// What no installation needs any more, whoever left it.
pub(super) fn leftovers(s: &Scratch) -> Vec<String> {
    let mut found = Vec::new();
    for folder in ["home", r"home\config", r"home\uninstall"] {
        for entry in fs::read_dir(s.path(folder)).into_iter().flatten() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if [
                ".old-",
                ".retained",
                ".migrating",
                ".writing",
                ".restoring",
                ".accounts-",
            ]
            .iter()
            .any(|word| name.contains(word))
            {
                found.push(name);
            }
        }
    }
    found.sort();
    found
}

/// The person who asks for an update again is not told to ask a third time.
fn goes_on(s: &Scratch, fresh: bool, what: &str) -> Case {
    let mut case = Case {
        recover: true,
        goes_on: true,
        running: 1,
        problem: "later",
        ..Default::default()
    };
    let answer = case.run_install(s, flags(fresh), false);
    assert!(answer.is_ok(), "{what} {answer:?} {:?}", case.lines);
    consistent(s, fresh, false);
    let said = |m: M<'_>| {
        let text = m.line().text;
        case.lines.iter().filter(|line| **line == text).count()
    };
    assert_eq!(said(M::Title), 1, "{what} {:?}", case.lines);
    for not in [
        M::Restored,
        M::RetryInstaller,
        M::RegisteredAgain,
        M::FilesRestored,
    ] {
        assert_eq!(said(not), 0, "{what} {:?}", case.lines);
    }
    case
}

#[test]
fn one_run_puts_back_what_a_cut_left_and_installs() {
    for event in ["stop", "moved", "copied", "replaced", "exit", "deleted"] {
        let s = interrupt(false, event);
        let case = goes_on(&s, false, event);
        let back = M::Restoring(crate::output::Name("app")).line().text;
        assert_eq!(
            case.lines.contains(&back),
            !matches!(event, "stop" | "deleted"),
            "{event} {:?}",
            case.lines
        );
        assert_eq!(leftovers(&s), [""; 0], "{event}");
    }
    goes_on(&interrupt(true, "copied"), true, "first");
}

/// The cut had stopped the watcher and nothing else is left of it. Where this run then finds a reason to install nothing,
/// the version that is back has its watcher back as well, by its own setup.
#[test]
fn a_refusal_after_the_put_back_leaves_the_installed_watcher_running() {
    for event in ["moved", "replaced"] {
        let s = interrupt(false, event);
        // The archive loses a program while the version before is put back, as a security program takes one.
        let taken = s.path(r"payload\app\bin\CodexAutoResume.exe");
        let guard = crate::points::observe(move |action, _| {
            if action == "reversed" && taken.exists() {
                fs::remove_file(&taken).unwrap();
            }
            Ok(())
        });
        let mut case = Case {
            recover: true,
            goes_on: true,
            running: 1,
            ..Default::default()
        };
        let answer = case.run_install(&s, flags(false), false);
        drop(guard);
        assert!(answer.is_err(), "{event} {answer:?}");
        assert_eq!(case.running, 0, "{event} {:?} {:?}", case.calls, case.lines);
        assert!(
            case.lines.contains(&M::StartedAgain.line().text),
            "{event} {:?}",
            case.lines
        );
        assert_eq!(
            fs::read(mapped(&s, "home", MANIFEST)).unwrap(),
            OLD,
            "{event}"
        );
        for name in [PHASE, records::PENDING, records::journal::JOURNAL] {
            assert!(!mapped(&s, "home", name).exists(), "{event} {name}");
        }
    }
}

/// The process is gone at that point: nothing of it runs any more, only what the next run does counts.
#[test]
fn a_second_run_leaves_no_copy_behind_wherever_the_first_was_cut() {
    for fresh in [false, true] {
        let mut seen = std::collections::BTreeSet::new();
        for event in trace(fresh) {
            let step = event.split(':').next().unwrap().to_owned();
            // One file, one record in the making stands for all; the kill at each is another test's.
            let one = matches!(
                step.as_str(),
                "file" | "copy" | "directory" | "created" | "flushed"
            );
            if !seen.insert(if one { step } else { event.clone() }) {
                continue;
            }
            let s = seed(fresh);
            let at = event.clone();
            let guard = crate::points::observe(move |action, name| {
                if format!("{action}:{name}") == at {
                    std::panic::resume_unwind(Box::new(()));
                }
                Ok(())
            });
            let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = scenario(fresh).run_install(&s, flags(fresh), false);
            }));
            assert!(cut.is_err(), "{event}");
            drop(guard);
            goes_on(&s, fresh, &event);
            assert_eq!(leftovers(&s), [""; 0], "{event}");
        }
    }
}

/// A program of the half-made version may still run in its tree. What stays has the name every sweep takes.
#[test]
fn a_tree_that_is_held_stays_under_a_name_the_next_sweep_takes() {
    let s = interrupt(false, "copied");
    let held = Rc::new(RefCell::new(None));
    let (keep, home) = (Rc::clone(&held), s.path("home"));
    let guard = crate::points::observe(move |action, name| {
        if action == "reversed" && name.contains("app.old-") {
            let file = fs::OpenOptions::new()
                .read(true)
                .share_mode(3)
                .open(home.join(name).join("extra"));
            *keep.borrow_mut() = Some(file.unwrap());
        }
        Ok(())
    });
    goes_on(&s, false, "held");
    drop(guard);
    assert_eq!(leftovers(&s), ["app.old-20260101121314.sweep"]);
    assert!(held.borrow_mut().take().is_some());
    goes_on(&s, false, "again");
    assert_eq!(leftovers(&s), [""; 0]);
}

/// After a cut the older version's own installer may be used, and finish: it knows nothing of this one's record.
/// What that record planned is over. It neither stops the next installation nor decides anything in it.
#[test]
fn another_installation_after_a_cut_ends_what_the_record_says() {
    for event in [
        "stop", "moved", "copied", "replaced", "exit", "swept", "staged", "shortcut",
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
/// The installers before this one named the two folders as the home had been given to them, and the home in full.
#[test]
fn an_older_installers_journal_names_the_folders_by_a_short_name() {
    let s = interrupt(false, "copied");
    let Some(short) = car_platform::setup::short_path(&s.0).filter(|p| *p != s.0) else {
        return; // this volume keeps no short names
    };
    let quoted = |path: &Path| path.to_str().unwrap().replace('\\', "\\\\");
    let at = mapped(&s, "home", JOURNAL);
    let whole = fs::read_to_string(&at).unwrap();
    let named = whole.replace(&quoted(&s.0), &quoted(&short)).replace(
        &format!("\"home\":  \"{}", quoted(&short)),
        &format!("\"home\":  \"{}", quoted(&s.0)),
    );
    assert!(named != whole && named.contains(&quoted(&s.0)));
    let home = s.path("home");
    let read = |text: &str| Journal::read(text.as_bytes(), home.to_str().unwrap());
    assert_eq!(read(&named).unwrap(), read(&whole).unwrap());
    let other = named.replace(r#"\\runtime""#, r#"\\logs""#);
    assert!(named != other && read(&other).is_err());
    fs::write(&at, named).unwrap();
    fs::remove_file(mapped(&s, "home", PHASE)).unwrap();
    assert!(recovered(&s, false).restored);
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
        ("exit:setup", "reversed:app.old-20260101121314.sweep"),
        ("exit:setup", "reversed:runtime.old-20260101121314.sweep"),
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
