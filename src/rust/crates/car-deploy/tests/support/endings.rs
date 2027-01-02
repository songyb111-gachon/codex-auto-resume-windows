//! What a failed run leaves behind and what it says last.
#[path = "blocked.rs"]
mod blocked;
#[path = "reopened.rs"]
mod reopened;
use super::recover::{consistent, interrupt};
use super::*;
use crate::output::Location;

fn said(case: &Case, message: M<'_>) -> usize {
    let text = message.line().text;
    case.lines.iter().filter(|line| **line == text).count()
}
fn again() -> Case {
    Case {
        recover: true,
        running: 1,
        ..Default::default()
    }
}
/// A plain older installation, with a Dashboard window that is open where asked.
fn older(interactive: bool) -> (Scratch, Case) {
    let s = seed(false);
    let case = Case {
        interactive,
        running: 1,
        ..Default::default()
    };
    (s, case)
}
fn held(path: &Path) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .unwrap()
}
fn link(at: &Path, to: &Path) {
    let done = Command::new(car_platform::setup::system_cmd().unwrap())
        .creation_flags(0x08000000)
        .args(["/d", "/c", "mklink", "/J"])
        .args([at, to])
        .output()
        .unwrap();
    assert!(done.status.success());
}

#[test]
fn a_failed_setup_names_what_comes_back_and_what_came_back() {
    for legacy in [false, true] {
        let (s, mut case) = older(false);
        if legacy {
            fs::remove_file(mapped(&s, "home", REQUIRED[0])).unwrap();
        }
        case.setup = 1;
        case.run_install(&s, ARGS, false).unwrap_err();
        let (says, not) = if legacy {
            (M::RestoreLegacy, M::RestorePrevious)
        } else {
            (M::RestorePrevious, M::RestoreLegacy)
        };
        assert_eq!(said(&case, says), 1, "{:?}", case.lines);
        for other in [not, M::SetupFailed, M::Interrupted] {
            assert_eq!(said(&case, other), 0, "{:?}", case.lines);
        }
        let mut case = again();
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.restored, "{:?}", case.lines);
        let files = if legacy {
            M::LegacyRestored
        } else {
            M::FilesRestored
        };
        assert_eq!(said(&case, files), 1, "{:?}", case.lines);
        assert_eq!(case.lines.last(), Some(&M::Restored.line().text));
    }
}

#[test]
fn an_update_that_stops_after_the_copy_says_that_the_old_one_comes_back() {
    let (s, mut case) = older(false);
    let guard = crate::points::observe(|action, _| {
        if action == "replaced" {
            return Err(Unreadable::Denied);
        }
        Ok(())
    });
    case.run_install(&s, ARGS, false).unwrap_err();
    drop(guard);
    assert_eq!(said(&case, M::Interrupted), 1, "{:?}", case.lines);
    let mut case = again();
    case.run_install(&s, ARGS, false).unwrap_err();
    assert_eq!(case.lines.last(), Some(&M::Restored.line().text));

    // Nothing was set up yet when the copy itself stopped.
    let s = interrupt(false, "copied");
    let mut case = again();
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(case.restored);
    assert_eq!(said(&case, M::OldIntact), 1, "{:?}", case.lines);
    assert_eq!(case.lines.last(), Some(&M::RetryInstaller.line().text));
}

/// Nobody can say whose the home is, so the cut update stays as it is, and is told as that. The next run settles it.
#[test]
fn a_core_that_cannot_be_asked_after_a_cut_leaves_what_is_there_and_says_so() {
    for claim in [ClaimReply::Refused(216), ClaimReply::NoAnswer(1)] {
        let s = interrupt(false, "copied");
        let mut case = Case {
            claim: Some(claim),
            ..again()
        };
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(!case.restored, "{:?}", case.lines);
        assert_eq!(said(&case, M::RetrySetup), 1, "{:?}", case.lines);
        for not in [M::Unchanged, M::Unclaimed, M::RetryInstaller] {
            assert_eq!(said(&case, not), 0, "{:?}", case.lines);
        }
        let mut case = again();
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.restored, "{:?}", case.lines);
    }
}

/// The Codex app is in the way only of what it holds.
#[test]
fn only_a_held_file_asks_for_the_codex_app_to_be_closed() {
    for (fault, closes) in [
        (Unreadable::Denied, true),
        (Unreadable::System(32), true),
        (Unreadable::Invalid, false),
        (Unreadable::System(112), false),
    ] {
        let s = interrupt(false, "copied");
        let guard = crate::points::observe(move |action, _| match action {
            "undo checkpoint" => Err(fault),
            _ => Ok(()),
        });
        let mut case = again();
        case.run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        let told = |m| said(&case, m);
        assert_eq!(
            (told(M::RetryInstaller), told(M::RetrySetup)),
            (usize::from(closes), usize::from(!closes)),
            "{fault:?} {:?}",
            case.lines
        );
    }
}

#[test]
fn an_unregistered_old_version_is_the_last_word() {
    let s = interrupt(false, "exit");
    let mut case = again();
    case.setup = 1;
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(!case.restored);
    assert_eq!(case.lines.last(), Some(&M::NotRegistered.line().text));
}

#[test]
fn a_linked_program_folder_is_named_and_never_followed() {
    for (tree, recover) in [
        ("app", false),
        ("runtime", false),
        ("app", true),
        ("runtime", true),
    ] {
        let s = if recover {
            interrupt(false, "exit")
        } else {
            seed(false)
        };
        let there = Scratch::new();
        let path = s.path(&format!(r"home\{tree}"));
        fs::rename(&path, there.path(tree)).unwrap();
        link(&path, &there.path(tree));
        let before = collect(&there.0);
        let mut case = Case {
            recover,
            running: 1,
            ..Default::default()
        };
        let stop = case.run_install(&s, ARGS, false).unwrap_err();
        assert_eq!(stop.code, 1);
        let home = s.path("home");
        for message in [
            M::Unresolved(crate::output::Name("installed")),
            M::Link(Location(path.to_str().unwrap())),
            M::MoveBack(Location(home.to_str().unwrap())),
        ] {
            assert_eq!(said(&case, message), 1, "{tree} {:?}", case.lines);
        }
        assert_eq!(collect(&there.0), before);
        assert!(case.calls.is_empty());
    }
}

#[test]
fn a_folder_that_is_somebodys_names_their_files() {
    let s = seed(true);
    s.put(r"home\app\mine\letter.txt", b"mine");
    s.put(r"home\uninstall\notes.txt", b"mine");
    s.put(r"home\App.old-letters\one", b"mine");
    s.put(r"home\elsewhere\one", b"mine");
    fs::create_dir_all(s.path(r"home\runtime\empty")).unwrap();
    let before = collect(&s.path("home"));
    let names = ["app", "App.old-letters", r"uninstall\notes.txt"];
    let mut case = scenario(true);
    case.claim = Some(ClaimReply::Foreign(names.map(String::from).to_vec()));
    case.run_install(&s, &[], false).unwrap_err();
    let told = case.lines.clone();
    let at = told
        .iter()
        .position(|l| *l == M::Unclaimed.line().text)
        .unwrap();
    let want = [
        M::Path(Location(s.path("home").to_str().unwrap()))
            .line()
            .text,
        "         app".into(),
        "         App.old-letters".into(),
        r"         uninstall\notes.txt".into(),
        M::WouldMove.line().text,
    ];
    assert_eq!(told[at + 1..at + 6], want);
    assert_eq!(collect(&s.path("home")), before);
    // The check made here once the core has claimed the folder finds the same.
    let mut case = scenario(true);
    case.run_install(&s, &[], false).unwrap_err();
    assert_eq!(
        case.lines.iter().filter(|l| told.contains(l)).count(),
        told.len(),
        "{:?}",
        case.lines
    );
    let shown = Scratch::new().script(&format!(
        "{}\nGet-NotOurs -Root '{}'",
        part("function Get-NotOurs", "function Write-NotOurs"),
        s.path("home").display()
    ));
    assert_eq!(shown.lines().collect::<Vec<_>>(), names);
}

#[test]
fn an_unreadable_python_elsewhere_does_not_stop_a_recovery() {
    let s = interrupt(false, "exit");
    let mut case = again();
    case.problem = "python";
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(case.restored, "{:?}", case.lines);
    consistent(&s, false, true);
    // The watcher itself has to be known.
    let s = interrupt(false, "exit");
    let mut case = again();
    case.problem = "host";
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(!case.restored);
    intact(&s, false);
}

#[test]
fn a_copy_that_cannot_be_removed_never_fails_a_finished_update() {
    for name in [
        r"CodexAutoResumeSettings.exe.migrating",
        r"uninstall\install.ps1.migrating",
        r"app.old-20260101121314\bin\codex-auto-resume.exe",
    ] {
        let (s, mut case) = older(false);
        let path = s.path(&format!(r"home\{name}"));
        let files = Rc::new(RefCell::new(None));
        let kept = Rc::clone(&files);
        let watched = path.clone();
        let guard = crate::points::observe(move |action, _| {
            if action == "exit" {
                *kept.borrow_mut() = Some(held(&watched));
            }
            Ok(())
        });
        let answer = case.run_install(&s, ARGS, false);
        drop(guard);
        assert!(answer.is_ok(), "{name} {answer:?} {:?}", case.lines);
        assert!(path.exists(), "{name}");
        assert!(!mapped(&s, "home", PHASE).exists(), "{name}");
        consistent(&s, false, false);
        // Once nothing holds it, the next run takes it and is an ordinary repair.
        drop(files.borrow_mut().take());
        for recover in [true, false] {
            let mut case = Case {
                recover,
                running: 1,
                problem: "later",
                ..Default::default()
            };
            let answer = case.run_install(&s, &["-SkipStartup"], false);
            assert!(answer.is_ok(), "{name} {answer:?} {:?}", case.lines);
            assert_eq!(said(&case, M::Repaired), 1, "{:?}", case.lines);
            assert!(!path.exists(), "{name} {recover}");
        }
        assert_eq!(fs::read(settings_db(&s)).unwrap(), b"history");
    }
}

#[test]
fn a_dashboard_closed_for_an_update_opens_again_once_on_every_way_out() {
    for (after, old) in [("copied", true), ("exit", true), ("deleted", false)] {
        let (s, mut case) = older(true);
        let opened = Rc::new(Cell::new(0));
        let count = Rc::clone(&opened);
        let guard = crate::points::observe(move |action, _| {
            if action == "reopen" {
                count.set(count.get() + 1);
            }
            if action == after {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        let stop = case.run_install(&s, ARGS, false).unwrap_err();
        assert_eq!(opened.get(), 0, "{after}");
        drop(guard);
        let count = Rc::clone(&opened);
        let guard = crate::points::observe(move |action, _| {
            if action == "reopen" {
                count.set(count.get() + 1);
            }
            Ok(())
        });
        let mut case = again();
        case.reopen = stop.reopen;
        let answer = case.run_install(&s, ARGS, false);
        assert!(answer.is_ok() != old, "{after} {answer:?} {:?}", case.lines);
        assert_eq!(opened.get(), 1, "{after} {:?}", case.lines);
        assert_eq!(said(&case, M::ReopenedNew), usize::from(!old));
        assert_eq!(said(&case, M::Reopened), usize::from(old));
        drop(guard);
    }
}

#[test]
fn a_file_lost_after_setup_is_mended_by_the_next_run() {
    for name in REQUIRED.iter().chain(&WATCHER) {
        for (action, at) in [
            ("published", records::PENDING),
            ("deleted", "accounts"),
            ("settled", "plugin"),
            ("shortcut", ""),
            ("doctor", ""),
        ] {
            let s = seed(false);
            let path = mapped(&s, "home", name);
            let lose = path.clone();
            let record = mapped(&s, "home", PHASE);
            let guard = crate::points::observe(move |seen, what| {
                let accepted = || {
                    let bytes = fs::read(&record).unwrap();
                    Coordinator::read(&bytes).unwrap().progress.result.is_some()
                };
                if seen == action && what == at && accepted() {
                    fs::remove_file(&lose).unwrap();
                    return Err(Unreadable::Denied);
                }
                Ok(())
            });
            let answer = scenario(false).run_install(&s, ARGS, false);
            drop(guard);
            let finished = answer.is_ok();
            // A core that has gone by then is a warning of the health check.
            assert!(!finished || action == "doctor", "{name} {action}");
            assert!(!path.exists(), "{name} {action}");
            let mut case = again();
            let answer = case.run_install(&s, ARGS, false);
            assert!(
                answer.is_ok(),
                "{name} {action} {answer:?} {:?}",
                case.lines
            );
            // What the cut run had not started is started now.
            assert_eq!(case.running == 0, !finished, "{name} {action}");
            consistent(&s, false, false);
            assert!(!s.path(r"home\accounts\scratch").exists());
        }
    }
}

fn kept_new(s: &Scratch, case: &Case) {
    assert_eq!(said(case, M::KeptNew), 1, "{:?}", case.lines);
    assert_eq!(case.lines.last(), Some(&M::RepairAgain.line().text));
    for name in [PHASE, JOURNAL] {
        assert!(!mapped(s, "home", name).exists(), "{name}");
    }
    assert_eq!(fs::read(mapped(s, "home", MANIFEST)).unwrap(), NEW);
    assert_eq!(
        fs::read(mapped(s, "home", REQUIRED[0])).unwrap(),
        b"content"
    );
    assert!(!s.path(r"home\app.old-20260101121314").exists());
    assert!(
        !s.path(r"home\CodexAutoResumeSettings.exe.migrating")
            .exists()
    );
    assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
    assert!(s.path(r"home\accounts\scratch").exists());
    let mut case = again();
    let answer = case.run_install(s, &["-SkipStartup"], false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    assert_eq!(said(&case, M::Repaired), 1, "{:?}", case.lines);
    assert_eq!(case.running, 0, "the watcher runs again");
    assert_eq!(fs::read(s.path("registration")).unwrap(), NEW);
}

#[test]
fn a_new_watcher_that_does_not_stop_keeps_the_new_version_whole() {
    let s = interrupt(false, "exit");
    let mut case = again();
    case.problem = "held";
    case.running = 0;
    case.run_install(&s, ARGS, false).unwrap_err();
    assert_eq!(said(&case, M::NewWatcherHeld), 1, "{:?}", case.lines);
    assert!(case.kept);
    kept_new(&s, &case);
}

#[test]
fn a_state_that_cannot_be_converted_back_keeps_the_new_version_whole() {
    let s = interrupt(false, "exit");
    s.put(r"home\config\state.sqlite", older::state(6, 12));
    let mut case = again();
    case.problem = "duplicate";
    case.run_install(&s, ARGS, false).unwrap_err();
    assert_eq!(said(&case, M::OldReaderRefuses), 1, "{:?}", case.lines);
    assert!(case.kept);
    assert_eq!(
        fs::read(s.path(r"home\config\state.sqlite")).unwrap(),
        older::state(6, 12)
    );
    kept_new(&s, &case);
}

#[test]
fn a_cut_while_the_new_version_is_kept_never_returns_to_the_old_one() {
    let cut = |after: &'static str, what: &'static str| {
        let s = interrupt(false, "exit");
        let guard = crate::points::observe(move |action, name| {
            if action == after && name.contains(what) {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        let mut case = again();
        case.problem = "held";
        case.running = 0;
        assert!(case.run_install(&s, ARGS, false).is_err());
        drop(guard);
        assert!(!case.kept, "{after} {what}");
        let mut case = again();
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.kept && !case.restored, "{after} {:?}", case.lines);
        kept_new(&s, &case);
    };
    cut("undo checkpoint", "Kept");
    cut("published", records::PENDING);
    cut("retired", JOURNAL);
}

#[test]
fn an_account_the_old_watcher_wrote_before_it_stopped_is_deleted_too() {
    for cut in [false, true] {
        let (s, mut case) = older(false);
        let token = s.path(r"home\accounts\scratch");
        if cut {
            let record = mapped(&s, "home", PHASE);
            let guard = crate::points::observe(move |action, name| {
                if action == "published" && name == PHASE {
                    let saved = Coordinator::read(&fs::read(&record).unwrap()).unwrap();
                    assert_eq!(saved.progress.phase, Phase::Verified);
                    return Err(Unreadable::Denied);
                }
                Ok(())
            });
            case.run_install(&s, ARGS, false).unwrap_err();
            drop(guard);
            fs::write(&token, b"refreshed").unwrap();
            case = again();
        }
        let write = token.clone();
        let guard = crate::points::observe(move |action, _| {
            if action == "stop" {
                fs::write(&write, b"refreshed again").unwrap();
                fs::write(write.with_file_name("switch"), b"new").unwrap();
            }
            Ok(())
        });
        case.run_install(&s, ARGS, false).unwrap();
        drop(guard);
        assert_eq!(said(&case, M::AccountsDeleted), 1, "{:?}", case.lines);
        assert!(!token.exists());
    }
}

#[test]
fn a_deletion_of_accounts_that_lost_power_goes_on_with_the_rest() {
    let (s, mut case) = older(false);
    s.put(r"home\accounts\second", b"test");
    s.put(r"home\accounts\deep\third", b"test");
    let guard = crate::points::observe(|action, name| {
        if action == "retired member" && ["scratch", "second", r"deep\third"].contains(&name) {
            panic!("power");
        }
        Ok(())
    });
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        case.run_install(&s, ARGS, false).map(|_| ())
    }));
    drop(guard);
    assert!(cut.is_err());
    let staged = s.path(&format!(r"home\.accounts-{:032x}", 31));
    assert!(staged.exists() && !s.path(r"home\accounts").exists());
    let mut case = again();
    case.run_install(&s, ARGS, false).unwrap();
    assert_eq!(said(&case, M::AccountsDeleted), 1, "{:?}", case.lines);
    let left: Vec<_> = fs::read_dir(s.path("home"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("accounts"))
        .collect();
    assert_eq!(left, Vec::<String>::new());
}

#[test]
fn saved_accounts_that_could_not_be_deleted_are_deleted_by_the_next_setup() {
    let (s, mut case) = older(false);
    let token = s.path(r"home\accounts\scratch");
    let mut rights = fs::metadata(&token).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&token, rights).unwrap();
    case.run_install(&s, ARGS, false).unwrap();
    assert_eq!(said(&case, M::AccountsDeleted), 1, "{:?}", case.lines);
    let staged = |s: &Scratch| {
        fs::read_dir(s.path("home"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".accounts-")
            })
    };
    assert_eq!(staged(&s), None);

    let (s, mut case) = older(false);
    let kept = Rc::new(RefCell::new(None));
    let hold = Rc::clone(&kept);
    let home = s.path("home");
    let guard = crate::points::observe(move |action, _| {
        if action == "staged" {
            let folder = fs::read_dir(&home)
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| p.to_string_lossy().contains(".accounts-"))
                .unwrap();
            *hold.borrow_mut() = Some(held(&folder.join("scratch")));
        }
        Ok(())
    });
    case.run_install(&s, ARGS, false).unwrap();
    drop(guard);
    let left = staged(&s).unwrap();
    assert_eq!(
        said(&case, M::AccountsLeft(Location(left.to_str().unwrap()))),
        1,
        "{:?}",
        case.lines
    );
    s.put(r"home\accounts\later", b"mine");
    // Still held: said again, and the update is finished all the same.
    let mut case = again();
    case.problem = "later";
    case.run_install(&s, &["-SkipStartup"], false).unwrap();
    assert_eq!(
        said(&case, M::AccountsLeft(Location(left.to_str().unwrap()))),
        1
    );
    drop(kept.borrow_mut().take());
    let mut case = Case {
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, &["-SkipStartup"], false).unwrap();
    assert_eq!(said(&case, M::AccountsDeleted), 1, "{:?}", case.lines);
    assert_eq!(staged(&s), None);
    assert_eq!(fs::read(s.path(r"home\accounts\later")).unwrap(), b"mine");
}

/// The name alone says nothing about who put it there or what was approved.
#[test]
fn a_folder_named_like_staged_accounts_is_not_deleted_for_its_name() {
    let s = seed(false);
    let folder = r"home\.accounts-0123456789abcdef0123456789abcdef";
    s.put(&format!(r"{folder}\mine"), b"mine");
    let left = s.path(folder);
    for (switches, ends) in [(&[][..], false), (ARGS, true)] {
        let mut case = Case {
            running: 1,
            ..Default::default()
        };
        let answer = case.run_install(&s, switches, false);
        assert_eq!(answer.is_ok(), ends, "{answer:?} {:?}", case.lines);
        assert_eq!(
            said(&case, M::AccountsLeft(Location(left.to_str().unwrap()))),
            1,
            "{:?}",
            case.lines
        );
        assert_eq!(fs::read(left.join("mine")).unwrap(), b"mine");
    }
}

/// The accounts were to go with one change of edition, not with whatever came after it.
#[test]
fn accounts_stay_where_another_version_took_the_place_of_the_accepted_one() {
    let s = interrupt(false, "swept");
    s.put(&format!(r"home\{MANIFEST}"), br#"{"version":"1.1.5"}"#);
    let mut case = again();
    case.problem = "later";
    let answer = case.run_install(&s, ARGS, false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    assert_eq!(said(&case, M::AccountsDeleted), 0, "{:?}", case.lines);
    assert!(s.path(r"home\accounts\scratch").exists());
    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
}

#[test]
fn a_package_lost_after_setup_is_installed_again() {
    let s = interrupt(false, "deleted");
    let package = mapped(&s, "home", crate::home::PACKAGE);
    fs::remove_dir_all(&package).unwrap();
    let mut case = again();
    let answer = case.run_install(&s, ARGS, false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    assert!(package.join("__init__.py").exists());
    consistent(&s, false, false);
}

/// The installer before this one copies the settings first and writes its journal after. A cut in that copy leaves the
/// originals where they are, and a part of them beside.
#[test]
fn half_a_copy_of_the_settings_does_not_take_their_place() {
    let s = seed(false);
    fs::remove_file(mapped(&s, "home", REQUIRED[0])).unwrap();
    let database = settings_db(&s);
    let settings = database.parent().unwrap();
    let name = database.file_name().unwrap().to_str().unwrap();
    let copy = records::backup::SETTINGS_BACKUP;
    fs::write(settings.join("second"), b"two").unwrap();
    s.put(&format!(r"home\{copy}\{name}"), b"half");
    let mut case = again();
    let _ = case.run_install(&s, ARGS, false);
    assert_eq!(fs::read(settings.join("second")).unwrap(), b"two");
    assert_eq!(fs::read(&database).unwrap(), b"history");
    let copy = fs::read_dir(s.path(r"home\config"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().contains(".migrating.retained-"))
        .unwrap();
    assert_eq!(fs::read(copy.join(name)).unwrap(), b"half");
}
