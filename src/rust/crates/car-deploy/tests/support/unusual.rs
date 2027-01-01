//! What an installation meets that no ordinary one does: a folder that is held, a file that was lost before, a clock that
//! was set back.
use super::recover::{consistent, interrupt};
use super::*;
use std::os::windows::fs::OpenOptionsExt;

fn next(goes_on: bool) -> Case {
    Case {
        recover: true,
        goes_on,
        running: 1,
        ..Default::default()
    }
}
/// The folder itself, open for reading and writing and for no renaming.
fn pinned(path: &Path) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .custom_flags(0x02000000)
        .open(path)
        .unwrap()
}

/// The first program folder has been renamed when the second refuses. What this run moved it puts back before it ends,
/// while the second is held still, and starts the watcher it had stopped.
#[test]
fn a_second_folder_that_is_held_is_undone_before_the_run_ends() {
    let s = seed(false);
    s.put(WATCHING, "");
    let held = pinned(&s.path(r"home\runtime"));
    let mut case = next(true);
    let mut stop = case.run_install(&s, ARGS, false).unwrap_err();
    assert!(!s.path(r"home\app").exists(), "{stop:?} {:?}", case.lines);
    assert_eq!(stop.recovery, Some(Recovery::UndoCopy));
    assert!(crate::entry::settles(
        &Folder::open(&s.path("home")).unwrap(),
        &stop,
        31
    ));
    let mut settling = next(false);
    settling.reopen = stop.reopen.take();
    settling.run_install(&s, ARGS, false).unwrap_err();
    assert!(settling.restored, "{:?}", settling.lines);
    consistent(&s, false, true);
    assert!(settling.calls.iter().any(|role| matches!(
        role,
        Role::Setup {
            stopped: false,
            keep: true,
            ..
        }
    )));
    drop(held);
    let mut later = next(true);
    later.problem = "later";
    later.run_install(&s, ARGS, false).unwrap();
    consistent(&s, false, false);
}

/// An installation whose version file was lost is repaired. A cut in that repair leaves the same loss behind, and
/// neither way out of it asks for the file.
#[test]
fn a_missing_version_file_stops_no_recovery() {
    for (event, goes_on) in ["moved", "copied", "replaced", "exit"]
        .into_iter()
        .flat_map(|event| [(event, true), (event, false)])
    {
        let s = seed(false);
        fs::remove_file(mapped(&s, "home", MANIFEST)).unwrap();
        let guard = crate::points::observe(move |action, _| {
            if action == event {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        scenario(false).run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        let mut case = next(goes_on);
        let answer = case.run_install(&s, ARGS, false);
        assert_eq!(
            answer.is_ok(),
            goes_on,
            "{event} {answer:?} {:?}",
            case.lines
        );
        intact(&s, false);
        if !goes_on {
            assert!(case.restored, "{event} {:?}", case.lines);
            assert!(!mapped(&s, "home", MANIFEST).exists(), "{event}");
            let core = fs::read(mapped(&s, "home", REQUIRED[0])).unwrap();
            assert_eq!(core, b"old core", "{event}");
            let mut later = next(true);
            later.problem = "later";
            later.run_install(&s, ARGS, false).unwrap();
        }
        consistent(&s, false, false);
    }
}

/// Everything of the installation's that a recovered home may not show any more, but for what was set aside for a person.
fn leftovers(s: &Scratch) -> Vec<String> {
    fs::read_dir(s.path("home"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| {
            !name.contains(".retained-")
                && [".migrating", ".old-", ".writing", ".codex-auto-resume-"]
                    .iter()
                    .any(|part| name.contains(part))
        })
        .collect()
}

/// A removal that keeps the settings was cut short, and the version is installed again: a new installation over files
/// that are still there. They are saved before they are replaced, as an update saves them.
#[test]
fn an_installation_over_a_half_removed_one_saves_what_it_replaces() {
    let note = format!(r"home\{REMOVING}");
    let half = || {
        let s = seed(false);
        s.put(
            &note,
            "An uninstall of Codex Auto Resume is under way here.\r\n",
        );
        s
    };
    let count = |event: &'static str| {
        let s = half();
        let guard = crate::points::observe(move |action, name| {
            if format!("{action}:{name}") == event {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        let mut case = scenario(false);
        case.setup = 0;
        case.run_install(&s, &[], false).unwrap_err();
        drop(guard);
        let record = Coordinator::read(&fs::read(s.path("home").join(PHASE)).unwrap()).unwrap();
        assert!(record.intent.source.is_none());
        let saved = s.path(r"home\CodexAutoResumeSettings.exe.migrating");
        assert_eq!(fs::read(saved).unwrap(), b"old", "{event}");
        let mut case = next(true);
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_ok(), "{event} {answer:?} {:?}", case.lines);
        for path in &REQUIRED[4..] {
            assert_eq!(fs::read(mapped(&s, "home", path)).unwrap(), b"content");
        }
        assert_eq!(leftovers(&s), [""; 0], "{event}");
        assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
    };
    count("replaced:CodexAutoResumeSettings.exe");
    count("exit:setup");
    let s = half();
    let mut case = scenario(false);
    case.setup = 0;
    case.run_install(&s, &[], false).unwrap();
    assert_eq!(leftovers(&s), [""; 0]);
}

/// Two runs in one second, or one after the clock was set back, with something left over from the first.
#[test]
fn a_second_that_an_earlier_run_has_used_is_not_used_again() {
    let s = seed(false);
    s.put(r"home\app.old-20260101121314\left", "earlier");
    s.put(r"home\runtime.old-20260101121313.sweep\left", "earlier");
    s.put(r"home\config\advanced.rust-20260101121312\left", "earlier");
    let guard = crate::points::observe(|action, _| {
        if action == "copied" {
            return Err(Unreadable::Denied);
        }
        Ok(())
    });
    scenario(false).run_install(&s, ARGS, false).unwrap_err();
    drop(guard);
    assert!(s.path(r"home\app.old-20260101121311").is_dir());
    let mut case = next(true);
    let answer = case.run_install(&s, ARGS, false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    consistent(&s, false, false);
    assert_eq!(leftovers(&s), [""; 0]);
    for tree in ["app", "runtime"] {
        assert!(!s.path(&format!(r"home\{tree}\left")).exists(), "{tree}");
    }
    let theirs = s.path(r"home\config\advanced.rust-20260101121312\left");
    assert_eq!(fs::read(theirs).unwrap(), b"earlier");
}

/// The journal of a folder that has since been given another name is written again for this one. A cut in that write
/// leaves a part of it, and the next run writes it once more.
#[test]
fn a_cut_while_a_journal_is_written_for_its_new_place_blocks_nothing() {
    for event in ["created", "flushed", "published"] {
        let s = interrupt(false, "copied");
        fs::remove_file(mapped(&s, "home", PHASE)).unwrap();
        let path = s.path("home").join(JOURNAL);
        let journal = fs::read_to_string(&path).unwrap();
        let here = s.path("home").to_str().unwrap().replace('\\', "\\\\");
        assert!(journal.contains(&here));
        fs::write(&path, journal.replace(&here, r"C:\\elsewhere")).unwrap();
        let guard = crate::points::observe(move |action, name| {
            if action == event && name == JOURNAL {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        next(true).run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        let mut case = next(true);
        case.problem = "later";
        let answer = case.run_install(&s, ARGS, false);
        assert!(answer.is_ok(), "{event} {answer:?} {:?}", case.lines);
        consistent(&s, false, false);
        assert_eq!(leftovers(&s), [""; 0], "{event}");
    }
}

#[test]
fn the_icon_that_the_new_version_writes_itself_is_no_foreign_change() {
    for content in ["icon", "another"] {
        let s = seed(false);
        s.put(r"payload\codex-auto-resume.ico", "icon");
        s.put(r"payload\app\assets\codex-auto-resume.ico", content);
        s.put(r"home\codex-auto-resume.ico", "older");
        let mut case = scenario(false);
        case.problem = "icon";
        let answer = case.run_install(&s, ARGS, false);
        assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
        let icon = fs::read_to_string(s.path(r"home\codex-auto-resume.ico")).unwrap();
        assert_eq!(icon, content);
        assert_eq!(leftovers(&s), [""; 0]);
    }
}

/// A version from before Add or remove programs comes back: the entry of the newer one goes, and nobody else's.
#[test]
fn the_entry_of_a_version_that_did_not_stay_goes_with_it() {
    use car_platform::addremove::key_path;
    use car_platform::registry::{Root, TYPE_SZ, Value as Stored};
    for kept in [false, true] {
        let s = seed(false);
        if !kept {
            fs::remove_dir_all(s.path(r"home\uninstall")).unwrap();
        }
        let guard = crate::points::observe(|action, _| {
            if action == "exit" {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        scenario(false).run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        let mut case = next(false);
        let home = s.path("home").canonicalize().unwrap();
        let home = home.to_str().unwrap().trim_start_matches(r"\\?\");
        let entry = |edition: &str, home: &str| {
            let script = format!(r"{home}\uninstall\install.ps1");
            let shown = format!(r#""{home}\CodexAutoResumeSettings.exe" "--uninstall" "{script}""#);
            let text = |value: String| Stored::Str(value);
            case.registry.seed(
                Root::CurrentUser,
                &key_path(edition),
                &[
                    ("InstallLocation", text(home.into()), TYPE_SZ),
                    ("UninstallString", text(shown), TYPE_SZ),
                ],
            );
        };
        entry("standard", home);
        entry("advanced", r"C:\another");
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.restored, "{:?}", case.lines);
        let left = case.registry.dump();
        let there = |edition: &str| left.contains_key(&format!("HKCU|{}", key_path(edition)));
        assert_eq!(there("standard"), kept);
        assert!(there("advanced"));
        assert_eq!(s.path(r"home\uninstall\install.ps1").exists(), kept);
    }
}

/// Two sessions of one person have two locks. The folder is one.
#[test]
fn another_session_that_works_on_the_same_folder_is_waited_for() {
    let s = seed(false);
    let before = collect(&s.path("home"));
    let there = crate::transaction::Installer::scratch(&format!(
        r"Local\car-deploy-test-session-{}",
        s.0.file_name().unwrap().to_str().unwrap()
    ));
    let turn = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let locked = there.enter(|_| Ok(())).unwrap();
            let home = Folder::open(&s.path("home")).unwrap();
            let alone = locked.alone(&home);
            turn.wait();
            turn.wait();
            assert!(alone.is_some());
        });
        turn.wait();
        let mut case = next(true);
        let stop = case.run_install(&s, ARGS, false);
        turn.wait();
        assert_eq!(stop.unwrap_err().code, 1);
        assert!(
            case.lines.contains(&M::Busy.line().text),
            "{:?}",
            case.lines
        );
        assert!(case.calls.is_empty());
    });
    assert_eq!(collect(&s.path("home")), before);
    next(true).run_install(&s, ARGS, false).unwrap();
    consistent(&s, false, false);
}

/// What a conversation still has under way is settled before the edition changes, so a refusal leaves the version that was
/// installed. That version is asked where it knows the question, the archive's core before anything moves otherwise.
#[test]
fn an_edition_change_that_cannot_be_prepared_moves_nothing() {
    for (refused, itself) in [(true, false), (false, false), (true, true), (false, true)] {
        let s = Scratch::new();
        prepare(&s, "update");
        s.put(&format!(r"home\app\src\{ADVANCED_PACKAGE}\__init__.py"), []);
        s.put(
            &format!(r"home\{}\advanced.sqlite", records::backup::SETTINGS),
            [],
        );
        if itself {
            // The installed version settles its own state where it knows how.
            s.put(
                r"home\app\scripts\bootstrap.ps1",
                "$words = 'prepare-change', 'edition'",
            );
        }
        let mut case = Case {
            problem: match (refused, itself) {
                (true, true) => "refuses itself",
                (false, true) => "asks itself",
                (true, false) => "unprepared",
                (false, false) => "",
            },
            // That refusal comes once the new version's files are in place, and they go again.
            recover: refused && itself,
            running: i32::from(refused && itself),
            ..Default::default()
        };
        let answer = case.run_install(&s, &["-AllowEditionChange"], false);
        assert_eq!(answer.is_err(), refused, "{:?}", case.lines);
        assert!(case.calls.contains(&Role::PrepareChange));
        assert_eq!(
            fs::read(mapped(&s, "home", MANIFEST)).unwrap(),
            if refused { OLD } else { NEW }
        );
        if refused && !itself {
            assert_eq!(case.calls, [Role::PrepareChange]);
            assert!(!case.lines.contains(&M::CopyFiles.line().text));
            assert!(!s.path(r"home\app.old-20260101121314").exists());
        }
    }
}
