use super::*;

pub(super) fn cut(s: &Scratch, case: &mut Case, args: &[&str], phase: Phase, point: Checkpoint) {
    let path = mapped(s, "home", PHASE);
    let flag = Rc::new(Cell::new(false));
    let seen = flag.clone();
    let _guard = crate::points::observe(move |action, name| {
        if action == "published" && name == PHASE {
            let p = Coordinator::read(&fs::read(&path).unwrap())
                .unwrap()
                .progress;
            if p.phase == phase && p.checkpoint == point {
                seen.set(true);
                return Err(Unreadable::Denied);
            }
        }
        Ok(())
    });
    case.run_install(s, args, false).unwrap_err();
    assert!(flag.get(), "{:?}", case.lines);
}

#[test]
fn off_is_durable_before_pending() {
    for point in [Checkpoint::Intent, Checkpoint::Completed] {
        let s = seed(true);
        cut(
            &s,
            &mut scenario(true),
            &["-SkipStartup"],
            Phase::IntentRecorded,
            point,
        );
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, &["-Silent"], false).unwrap();
        assert!(
            case.calls.iter().any(|r| matches!(
                r,
                Role::Setup {
                    skip_startup: true,
                    ..
                }
            )),
            "{:?}",
            case.calls
        );
    }
}

#[test]
fn an_answer_given_before_a_cut_is_not_asked_of_a_silent_retry() {
    for (note, on) in [("off", true), ("off", false), ("on", false), ("on", true)] {
        for point in [Checkpoint::Intent, Checkpoint::Completed] {
            let s = seed(true);
            s.put(r"home\config\sign-in-left.txt", note);
            let mut first = scenario(true);
            first.answered = true;
            let args: &[&str] = if on { &[] } else { &["-SkipStartup"] };
            cut(&s, &mut first, args, Phase::Verified, point);
            let mut case = Case {
                recover: true,
                running: 1,
                ..Default::default()
            };
            let answer = case.run_install(&s, &["-Silent"], false);
            assert!(answer.is_ok(), "{note} {on} {answer:?} {:?}", case.lines);
            assert!(
                case.calls
                    .iter()
                    .any(|r| matches!(r, Role::Setup { skip_startup, .. } if *skip_startup != on))
            );
        }
    }
}

#[test]
fn accepted_setup_needs_current_watchership() {
    for phase in [
        Phase::SetupAccepted,
        Phase::Committing,
        Phase::Checking,
        Phase::Complete,
    ] {
        for status in [1, 2, 0] {
            let s = seed(false);
            let mut original = scenario(false);
            original.setup = 0;
            cut(&s, &mut original, ARGS, phase, Checkpoint::Completed);
            let mut case = Case {
                recover: true,
                running: status,
                ..Default::default()
            };
            let result = case.run_install(&s, ARGS, false).unwrap();
            assert!(
                case.calls.contains(&Role::WatcherRunning),
                "{phase:?} {result:?}"
            );
            assert_eq!(
                records::pending(&Folder::open(&s.path("home")).unwrap(), "1.2.0").unwrap(),
                if status == 0 {
                    records::State::Clear
                } else {
                    records::State::OwedStart
                }
            );
        }
    }
}

/// The cut lies between the record of the request to stop and the request, or there was no watcher then: one that
/// runs now has not been asked, and waiting for it alone would refuse every later run.
#[test]
fn a_watcher_nobody_asked_to_stop_does_not_refuse_the_next_run() {
    for asked in [false, true] {
        let s = seed(false);
        if asked {
            s.put(WATCHING, "");
        }
        let mut first = Case {
            running: 1,
            ..Default::default()
        };
        cut(&s, &mut first, ARGS, Phase::Quiescing, Checkpoint::Intent);
        s.put(WATCHING, "");
        let mut case = Case {
            recover: true,
            running: 0,
            ..Default::default()
        };
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.restored, "{asked} {:?}", case.lines);
        assert_eq!(case.calls.contains(&Role::Stop), asked, "{:?}", case.calls);
        assert!(!mapped(&s, "home", PHASE).exists());
    }
}

/// A start that was owed before this run is paid by the version put back, or stays owed where that cannot be told.
#[test]
fn early_rollback_preserves_inherited_start() {
    for (phase, setup) in [
        (Phase::IntentRecorded, 0),
        (Phase::IntentRecorded, 2),
        (Phase::Quiescing, 0),
        (Phase::Quiescing, 2),
    ] {
        let s = seed(false);
        s.put(
            &format!(r"home\{}", records::PENDING),
            "advanced running off 1.1.0",
        );
        let mut original = Case {
            running: 1,
            ..Default::default()
        };
        cut(&s, &mut original, ARGS, phase, Checkpoint::Completed);
        let mut case = Case {
            recover: true,
            running: 1,
            setup,
            ..Default::default()
        };
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(case.restored);
        assert_eq!(case.running, i32::from(setup == 2));
        assert!(case.calls.iter().any(|role| matches!(
            role,
            Role::Setup {
                skip_startup: true,
                ..
            }
        )));
        assert_eq!(
            records::pending(&Folder::open(&s.path("home")).unwrap(), "1.1.0").unwrap(),
            if setup == 2 {
                records::State::OwedStart
            } else {
                records::State::Clear
            }
        );
    }
}

/// A forward run that asks for a removal, and a deletion asked for in a folder of somebody else's.
#[test]
fn what_an_installation_does_not_settle_leaves_every_byte_in_place() {
    for mode in ["remove", "sid"] {
        let s = seed(false);
        cut(
            &s,
            &mut scenario(false),
            ARGS,
            Phase::SetupAccepted,
            Checkpoint::Completed,
        );
        if mode == "sid" {
            let path = mapped(&s, "home", PHASE);
            let mut record = Coordinator::read(&fs::read(&path).unwrap()).unwrap();
            record.intent.user = "S-1-5-21-1-2-3-4".into();
            fs::write(path, record.bytes().unwrap()).unwrap();
        }
        s.put(r"home\config\advanced.migrating.writing\private", "keep");
        let before = collect(&s.path("home"));
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        let args: &[&str] = if mode == "remove" {
            &["-Uninstall"]
        } else {
            ARGS
        };
        assert!(case.run_install(&s, args, false).is_err(), "{mode}");
        // Who may not delete there is told that, and how to go on without.
        let moved = M::MovedHome(crate::output::Version("1.2.0"), Edition::Standard);
        assert_eq!(
            case.lines.contains(&moved.line().text),
            mode == "sid",
            "{:?}",
            case.lines
        );
        assert!(case.calls.is_empty());
        assert_eq!(collect(&s.path("home")), before);
    }
}

#[test]
fn a_recreated_home_is_not_the_same_installation() {
    let s = seed(false);
    cut(
        &s,
        &mut scenario(false),
        ARGS,
        Phase::SetupAccepted,
        Checkpoint::Completed,
    );
    let original = s.path("home");
    fs::rename(&original, s.path("original")).unwrap();
    fs::create_dir(&original).unwrap();
    let folder = Folder::open(&original).unwrap();
    let mut phase = Coordinator::read(&fs::read(mapped(&s, "original", PHASE)).unwrap()).unwrap();
    // Model reuse of a file index without changing the original creation time.
    phase.intent.home = folder.identity().unwrap();
    s.put(&format!(r"home\{PHASE}"), phase.bytes().unwrap());
    s.put(&format!(r"home\{OWNER}"), records::owner::MARK);
    let before = collect(&original);
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    assert!(case.run_install(&s, ARGS, false).is_err());
    assert_eq!(before, collect(&original));
    assert!(case.lines.iter().any(|l| l.contains("1.2.0")));
}

#[test]
fn regained_obligation_survives_pending_retirement_before_untagging() {
    let s = seed(false);
    let mut original = scenario(false);
    original.setup = 0;
    cut(&s, &mut original, ARGS, Phase::Complete, Checkpoint::Intent);
    fs::remove_file(mapped(&s, "home", records::PENDING)).unwrap();
    assert!(mapped(&s, "home", records::TAG).exists());
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap();
    assert_eq!(
        records::pending(&Folder::open(&s.path("home")).unwrap(), "1.2.0").unwrap(),
        records::State::OwedStart
    );
}

#[test]
fn both_verified_boundaries_keep_the_first_answer() {
    for recover in [true, false] {
        for point in [Checkpoint::Intent, Checkpoint::Completed] {
            let s = seed(true);
            cut(
                &s,
                &mut scenario(true),
                &["-SkipStartup"],
                Phase::Verified,
                point,
            );
            let mut case = Case {
                recover,
                running: 1,
                ..Default::default()
            };
            case.run_install(&s, &["-Silent"], false).unwrap();
            assert_eq!(fs::read(s.path("disabled")).unwrap(), [1]);
        }
    }
}

#[test]
fn later_members_are_kept_before_and_after_staging() {
    for staged in [false, true] {
        let s = seed(false);
        let dir = if staged {
            let path = mapped(&s, "home", PHASE);
            let _guard = crate::points::observe(move |action, name| {
                if action == "published"
                    && name == PHASE
                    && Coordinator::read(&fs::read(&path).unwrap())
                        .unwrap()
                        .progress
                        .evidence
                        .is_some_and(|e| e.staged)
                {
                    return Err(Unreadable::Denied);
                }
                Ok(())
            });
            scenario(false).run_install(&s, ARGS, false).unwrap_err();
            format!(r"home\.accounts-{:032x}", 31)
        } else {
            cut(
                &s,
                &mut scenario(false),
                ARGS,
                Phase::SetupAccepted,
                Checkpoint::Completed,
            );
            r"home\accounts".into()
        };
        let new = format!(r"{dir}\extra");
        s.put(&new, b"later");
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, ARGS, false).unwrap();
        // It stays where accounts are kept, and what was approved is gone.
        assert_eq!(fs::read(s.path(r"home\accounts\extra")).unwrap(), b"later");
        assert_eq!(s.path(r"home\accounts\scratch").exists(), !staged);
        assert!(!case.lines.contains(&M::AccountsDeleted.line().text));
        assert!(case.lines.iter().any(|l| l.contains("accounts")));
    }
}

fn another_owner(s: &Scratch) {
    let path = mapped(s, "home", PHASE);
    let mut record = Coordinator::read(&fs::read(&path).unwrap()).unwrap();
    record.intent.user = "S-1-5-21-1-2-3-4".into();
    fs::write(path, record.bytes().unwrap()).unwrap();
}

#[test]
fn moved_verified_homes_start_with_fresh_questions() {
    for recover in [true, false] {
        let s = seed(true);
        cut(
            &s,
            &mut scenario(true),
            &["-SkipStartup"],
            Phase::Verified,
            Checkpoint::Completed,
        );
        another_owner(&s);
        let mut case = Case {
            recover,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, &[], false).unwrap();
        assert_eq!(fs::read(s.path("disabled")).unwrap(), [0]);
    }
}

#[test]
fn a_moved_installation_is_repaired_or_installed_again() {
    for mode in ["mixed", "complete", "renamed"] {
        let s = seed(false);
        cut(
            &s,
            &mut scenario(false),
            ARGS,
            Phase::SetupAccepted,
            Checkpoint::Completed,
        );
        if mode == "renamed" {
            let dir = s.path("home");
            fs::rename(&dir, s.path("renamed")).unwrap();
            // A journal with its previous absolute root, identities unchanged.
            let path = s.path("renamed").join(JOURNAL);
            let j = Journal::read(&fs::read(&path).unwrap(), dir.to_str().unwrap()).unwrap();
            fs::write(&path, j.bytes(s.path("renamed").to_str().unwrap()).unwrap()).unwrap();
            fs::rename(s.path("renamed"), dir).unwrap();
        } else {
            another_owner(&s);
        }
        if mode == "mixed" {
            s.put(&format!(r"home\{}", REQUIRED[1]), "old runtime");
        }
        let before = collect(&s.path("home"));
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        // An approval to delete is never taken over.
        case.run_install(&s, ARGS, false).unwrap_err();
        assert_eq!(collect(&s.path("home")), before);
        assert!(
            case.lines
                .iter()
                .any(|l| l.contains("moved") && l.contains("backup"))
        );
        let result = case.run_install(&s, &[], false);
        {
            assert!(result.is_ok(), "{mode} {result:?} {:?}", case.lines);
            if mode == "mixed" {
                assert!(collect(&s.path("home")).iter().any(|(p, data)| {
                    p.to_string_lossy().contains("runtime.retained-") && data == b"old runtime"
                }));
            }
            assert!(s.path(r"home\accounts\scratch").exists());
            assert!(
                collect(&s.path("home"))
                    .iter()
                    .any(|(p, _)| p.to_string_lossy().contains(&format!("{PHASE}.retained")))
            );
            assert_eq!(fs::read(s.path("disabled")).unwrap(), [0]);
        }
    }
}
#[test]
fn a_moved_or_picked_home_is_installed_from_every_interruption() {
    let asked = &ARGS[..1];
    for phase in crate::plan::INSTALL.0.iter().map(|step| step.phase) {
        for point in [Checkpoint::Intent, Checkpoint::Completed] {
            for (pick, other) in [(false, true), (true, true), (true, false)] {
                let few = matches!(phase, Phase::Verified | Phase::RootsReplacing);
                if pick && other && !few {
                    continue;
                }
                let what = format!("{phase:?} {point:?} {pick} {other}");
                let s = seed(false);
                cut(&s, &mut scenario(false), asked, phase, point);
                if other {
                    another_owner(&s);
                }
                if pick {
                    let pick = crate::records::pick::Pick::new("1.1.0", true, vec![], None);
                    let name = format!(r"home\{}", crate::records::pick::PICK);
                    s.put(&name, pick.unwrap().bytes().unwrap());
                }
                // Putting the old version back, and settling a pick of its own, each
                // end a run. What they say is to run it again, and that has to do.
                let mut restored = 0;
                for problem in ["", "later", "later"] {
                    let mut case = Case {
                        recover: true,
                        running: 1,
                        problem,
                        ..Default::default()
                    };
                    let answer = case.run_install(&s, asked, false);
                    if case.restored {
                        restored += 1;
                        assert!(restored <= 1 + usize::from(pick), "{what}");
                        continue;
                    }
                    assert!(answer.is_ok(), "{what} {answer:?} {:?}", case.lines);
                    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
                    assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
                    assert!(s.path(r"home\accounts\scratch").exists(), "{what}");
                    assert_eq!(fs::read(settings_db(&s)).unwrap(), b"history");
                    restored = 9;
                    break;
                }
                assert_eq!(restored, 9, "{what}: never installed");
            }
        }
    }
}

#[test]
fn another_spelling_of_the_folder_is_not_another_folder() {
    let s = seed(false);
    cut(
        &s,
        &mut scenario(false),
        ARGS,
        Phase::TreesMoving,
        Checkpoint::Completed,
    );
    let path = s.path("home");
    let journal = fs::read(path.join(JOURNAL)).unwrap();
    let typed = path.to_str().unwrap();
    for spelling in [
        typed.to_uppercase(),
        typed.to_lowercase(),
        format!(r"\\?\{typed}"),
    ] {
        assert!(!Journal::previous_root(&journal, &spelling).unwrap());
        assert!(Journal::read(&journal, &spelling).is_ok(), "{spelling}");
    }
    // The record as well: the whole recovery under the upper-case spelling.
    let mut case = Case {
        recover: true,
        running: 1,
        problem: "upper",
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(case.restored, "{:?}", case.lines);
}

#[test]
fn changing_observations_are_not_request_choices() {
    let first = Origin::Script {
        expected: None,
        updating: true,
        confirmation: Some("first"),
    };
    let later = Origin::Script {
        expected: Some(crate::request::ExpectedHome {
            edition: None,
            version: "",
            manifest: None,
            pending: Some("published"),
        }),
        updating: true,
        confirmation: None,
    };
    let flags = crate::request::Request::switches(&first, &[]).unwrap();
    assert_eq!(flags.binding(&first), flags.binding(&later));
}

#[test]
fn retained_paths_are_named_and_left_untouched() {
    let s = seed(false);
    s.put(r"home\personal.retained-notes", b"unrelated");
    let names = [
        r"config\state.sqlite.restore-7.writing",
        r"config\state.sqlite.displaced-0",
        ".codex-auto-resume-installing.writing.retained.3",
    ];
    for name in names {
        s.put(&format!(r"home\{name}"), b"untouched");
    }
    let mut case = scenario(false);
    case.run_install(&s, ARGS, false).unwrap();
    assert!(
        !case
            .lines
            .iter()
            .any(|l| l.contains("personal.retained-notes"))
    );
    for name in names {
        assert!(case.lines.iter().any(|l| l.contains(name)), "{name}");
        assert_eq!(fs::read(mapped(&s, "home", name)).unwrap(), b"untouched");
    }
}

#[test]
fn a_rename_remains_detectable_after_the_journal_was_put_aside() {
    let source = seed(false);
    cut(
        &source,
        &mut scenario(false),
        ARGS,
        Phase::SetupAccepted,
        Checkpoint::Completed,
    );
    let dest = Scratch::new();
    fs::rename(source.path("home"), dest.path("home")).unwrap();
    fs::rename(source.path("payload"), dest.path("payload")).unwrap();
    fs::rename(mapped(&dest, "home", JOURNAL), dest.path("saved")).unwrap();
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    let answer = case.run_install(&dest, &[], false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    assert!(dest.path(r"home\accounts\scratch").exists());
}

#[test]
fn an_account_saved_after_an_empty_approval_is_reported() {
    let s = seed(false);
    fs::rename(s.path(r"home\accounts"), s.path("original")).unwrap();
    cut(
        &s,
        &mut scenario(false),
        ARGS,
        Phase::SetupAccepted,
        Checkpoint::Completed,
    );
    s.put(r"home\accounts\later", b"mine");
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap();
    assert_eq!(fs::read(s.path(r"home\accounts\later")).unwrap(), b"mine");
    assert!(
        case.lines
            .iter()
            .any(|l| l.contains("accounts") && l.contains("kept"))
    );
}

/// The whole update beside a watcher that does not end within its minute: it is left running, and what comes after the
/// installation is told that the start of the new one is owed.
#[test]
fn an_update_beside_a_watcher_that_goes_on_owes_the_start_of_the_new_one() {
    use crate::outcome::{Success, Watcher};
    let s = Scratch::new();
    prepare(&s, "update");
    s.put(WATCHING, "");
    let mut case = Case::default();
    let answer = case.run_install(&s, &[], false);
    assert!(
        matches!(answer, Ok(Success::Existing(_, Watcher::PreviousFinishing))),
        "{answer:?} {:?}",
        case.lines
    );
    assert!(case.lines.contains(&M::PreviousRunning.line().text));
    assert!(s.path(WATCHING).exists());
    assert_eq!(
        records::pending(&Folder::open(&s.path("home")).unwrap(), "1.2.0").unwrap(),
        records::State::OwedStart
    );
}
