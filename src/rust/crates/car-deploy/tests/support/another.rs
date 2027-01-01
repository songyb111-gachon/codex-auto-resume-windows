//! A run that was cut short and then another one: another version, the other edition, another way in, other options.
//! Whoever comes next settles what was left and does what was asked of it, in one run.
use super::*;
use crate::home::tests::forward::uninstall;
use answers::cut;
use recover::leftovers;

const NEWER: &[u8] = br#"{"version":"1.3.0"}"#;
const ROUTES: [&str; 3] = ["first", "update", "change"];

/// Every recorded point of the three routes, a few at a time: a disk is waited for at each of them.
fn everywhere(each: impl Fn(&'static str, Phase, Checkpoint) + Sync) {
    let cuts: Vec<_> = ROUTES
        .into_iter()
        .flat_map(|route| INSTALL.0.iter().map(move |step| (route, step.phase)))
        .flat_map(|(route, phase)| {
            [Checkpoint::Intent, Checkpoint::Completed].map(|point| (route, phase, point))
        })
        .collect();
    std::thread::scope(|threads| {
        for n in 0..6 {
            let (cuts, each) = (&cuts, &each);
            threads.spawn(move || {
                for &(route, phase, point) in cuts.iter().skip(n).step_by(6) {
                    each(route, phase, point);
                }
            });
        }
    });
}

fn asked(route: &str) -> &'static [&'static str] {
    match route {
        "first" => &[],
        "update" => &["-DesktopShortcut"],
        _ => ARGS,
    }
}

/// `seed` changes the edition. The plain update is of the edition that is there.
fn start(route: &str) -> Scratch {
    let s = seed(route == "first");
    if route == "update" {
        fs::remove_dir_all(s.path(&format!(r"home\app\src\{ADVANCED_PACKAGE}"))).unwrap();
    }
    s
}

fn cut_at(route: &str, phase: Phase, point: Checkpoint) -> Scratch {
    let s = start(route);
    cut(
        &s,
        &mut scenario(route == "first"),
        asked(route),
        phase,
        point,
    );
    s
}

fn accepted(phase: Phase, point: Checkpoint) -> bool {
    matches!(phase, Phase::Committing | Phase::Checking | Phase::Complete)
        || (phase, point) == (Phase::SetupAccepted, Checkpoint::Completed)
}

fn next(s: &Scratch, args: &[&str], handed: bool) -> (Result<(), i32>, Case) {
    let mut case = Case {
        recover: true,
        goes_on: true,
        running: 1,
        problem: if handed { "handed" } else { "later" },
        ..Default::default()
    };
    let answer = case.run_install(s, args, false);
    (answer.map(|_| ()).map_err(|stop| stop.code), case)
}

fn advanced(s: &Scratch, place: &str) -> bool {
    s.path(&format!(r"{place}\app\src\{ADVANCED_PACKAGE}\__init__.py"))
        .exists()
}

/// One whole installation of that version, the person's own files, and nothing that waits.
fn whole(s: &Scratch, route: &str, manifest: &[u8], what: &str) {
    let get = |name: &str| fs::read(mapped(s, "home", name)).unwrap_or_default();
    let old = manifest == OLD;
    assert_eq!(get(MANIFEST), manifest, "{what}");
    assert_eq!(
        fs::read(s.path("registration")).unwrap(),
        manifest,
        "{what}"
    );
    for (name, before, after) in [
        (REQUIRED[0], &b"old core"[..], &b"content"[..]),
        (REQUIRED[1], b"old runtime", b"content"),
        (REQUIRED[4], b"old", b"content"),
        (REQUIRED[5], b"old", b"content"),
        (DLL, b"old", b"new"),
        (records::KEPT, b"old installer", b"this installer"),
    ] {
        assert_eq!(get(name), if old { before } else { after }, "{what} {name}");
    }
    for name in [PHASE, JOURNAL, records::pick::PICK] {
        assert!(!mapped(s, "home", name).exists(), "{what} {name}");
    }
    assert_eq!(leftovers(s), [""; 0], "{what}");
    assert_eq!(
        fs::read(s.path("untouched")).unwrap(),
        b"not part of the installation"
    );
    if route != "first" {
        assert_eq!(get(r"config\keep"), b"data", "{what}");
        let settings = format!(r"{}\advanced.sqlite", records::backup::SETTINGS);
        assert_eq!(get(&settings), b"history", "{what}");
    }
}

fn nothing_waits(s: &Scratch, what: &str) {
    for name in [records::PENDING, records::TAG] {
        assert!(!mapped(s, "home", name).exists(), "{what} {name}");
    }
}

struct Retry {
    name: &'static str,
    args: &'static [&'static str],
    newer: bool,
    advanced: bool,
    handed: bool,
}
const RETRIES: [Retry; 6] = [
    Retry {
        name: "a later version",
        args: &["-AllowEditionChange"],
        newer: true,
        advanced: false,
        handed: false,
    },
    Retry {
        name: "the other edition",
        args: &["-AllowEditionChange"],
        newer: false,
        advanced: true,
        handed: false,
    },
    Retry {
        name: "the other edition unasked",
        args: &[],
        newer: false,
        advanced: true,
        handed: false,
    },
    Retry {
        name: "another way in",
        args: &["-AllowEditionChange", "-DeleteSavedAccounts"],
        newer: false,
        advanced: false,
        handed: true,
    },
    Retry {
        name: "another shortcut",
        args: &["-AllowEditionChange", "-NoDesktopShortcut"],
        newer: false,
        advanced: false,
        handed: false,
    },
    Retry {
        name: "another plugin",
        args: &["-AllowEditionChange", "-PluginName", "custom"],
        newer: false,
        advanced: false,
        handed: false,
    },
];

/// What is asked after a cut is done whatever the cut run had been, or refused as it is refused of the version that stands.
#[test]
fn another_run_settles_every_cut_and_does_what_it_was_asked() {
    everywhere(|route, phase, point| {
        for retry in &RETRIES {
            let what = format!("{route} {phase:?} {point:?} {}", retry.name);
            let s = cut_at(route, phase, point);
            if retry.newer {
                s.put(&format!(r"payload\{MANIFEST}"), NEWER);
            }
            if retry.advanced {
                s.put(
                    &format!(r"payload\app\src\{ADVANCED_PACKAGE}\__init__.py"),
                    b"module",
                );
            }
            let gone = !s.path(r"home\accounts\scratch").exists()
                && !fs::read_dir(s.path("home")).unwrap().any(|entry| {
                    let name = entry.unwrap().file_name().into_string().unwrap();
                    name.starts_with(".accounts-")
                });
            let (answer, case) = next(&s, retry.args, retry.handed);
            let what = format!("{what} {:?}", case.lines);
            let accepted = accepted(phase, point);
            // What stands when this run is looked at: its edition is what a change is asked about.
            let stands = match route {
                _ if accepted => Some((NEW, false)),
                "first" => None,
                "update" => Some((OLD, false)),
                _ => Some((OLD, true)),
            };
            if let Some((manifest, was)) = stands
                && was != retry.advanced
                && !retry.args.contains(&"-AllowEditionChange")
            {
                assert_eq!(answer, Err(14), "{what}");
                whole(&s, route, manifest, &what);
                assert_eq!(advanced(&s, "home"), was, "{what}");
                // Its plugin may still have to be registered: the line says so to the run that repairs it.
                if !accepted {
                    nothing_waits(&s, &what);
                }
                // Before that nothing had asked a watcher to stop.
                if phase != Phase::Verified {
                    assert_eq!(case.running, 0, "{what} {:?}", case.calls);
                }
            } else {
                assert_eq!(answer, Ok(()), "{what}");
                let manifest = if retry.newer { NEWER } else { NEW };
                whole(&s, route, manifest, &what);
                nothing_waits(&s, &what);
                assert_eq!(advanced(&s, "home"), retry.advanced, "{what}");
            }
            if route != "first" {
                // Only this run's own approval deletes them, and only for a change that is one now.
                let deletes =
                    retry.args.contains(&"-DeleteSavedAccounts") && stands == Some((OLD, true));
                assert_eq!(
                    s.path(r"home\accounts\scratch").exists(),
                    !gone && !deletes,
                    "{what}"
                );
            }
        }
    });
}

/// A removal needs nothing of an installation that was cut short, and the next installation finds nothing of either.
#[test]
fn a_removal_takes_away_what_any_cut_left() {
    everywhere(|route, phase, point| {
        for purge in [false, true] {
            let what = format!("{route} {phase:?} {point:?} {purge}");
            let s = cut_at(route, phase, point);
            let args: &[&str] = if purge {
                &["-Uninstall", "-Purge"]
            } else {
                &["-Uninstall"]
            };
            let (code, lines, s) = uninstall::of_what_stands(s, args, "");
            let what = format!("{what} {lines:?}");
            assert_eq!(code, 0, "{what}");
            let home = s.path("home");
            for entry in fs::read_dir(&home).into_iter().flatten() {
                let name = entry.unwrap().file_name().into_string().unwrap();
                assert!(
                    matches!(
                        name.as_str(),
                        "config" | "accounts" | "logs" | ".setup-claim"
                    ),
                    "{name} {what}"
                );
            }
            if route == "first" {
                continue;
            }
            assert_eq!(
                fs::read(home.join(r"config\keep")).unwrap(),
                b"data",
                "{what}"
            );
            let asked = route == "change" && accepted(phase, point);
            if !asked && !purge {
                assert!(home.join(r"accounts\scratch").exists(), "{what}");
            }
            let (answer, case) = next(&s, &[], false);
            let what = format!("{what} {:?}", case.lines);
            assert_eq!(answer, Ok(()), "{what}");
            whole(&s, "first", NEW, &what);
            nothing_waits(&s, &what);
        }
    });
}

const LATER: &[u8] = b"CAR 2 3 0\nabc";
const LATER_JOURNAL: &[u8] = br#"{"version": 2, "trees": []}"#;
/// The names of a run at the moment these cuts are made.
const ASIDE: &str = "old-20260101121314";

/// A record of a later version, or a damaged one, decides nothing: the other files and the trees do.
#[test]
fn a_record_that_cannot_be_read_ends_in_no_installation_that_cannot_go_on() {
    everywhere(|route, phase, point| {
        for (record, journal) in [
            (Some(LATER), None),
            (Some(&b"CAR"[..]), None),
            (None, Some(LATER_JOURNAL)),
            (Some(LATER), Some(&b"{"[..])),
        ] {
            let what = format!("{route} {phase:?} {point:?} {record:?} {journal:?}");
            let s = cut_at(route, phase, point);
            for (name, bytes) in [(PHASE, record), (JOURNAL, journal)] {
                if let Some(bytes) = bytes
                    && mapped(&s, "home", name).exists()
                {
                    s.put(&format!(r"home\{name}"), bytes);
                }
            }
            let before = s.path(r"home\accounts\scratch").exists();
            let (answer, case) = next(&s, asked(route), false);
            let what = format!("{what} {:?}", case.lines);
            assert_eq!(answer, Ok(()), "{what}");
            // The journal nobody could read is kept beside what it may have spoken of.
            let kept = format!("{JOURNAL}.retained-");
            for name in leftovers(&s) {
                assert!(
                    record.is_some() && journal.is_some() && name.starts_with(&kept),
                    "{name} {what}"
                );
                fs::remove_file(mapped(&s, "home", &name)).unwrap();
            }
            whole(&s, route, NEW, &what);
            // The same run goes on from what its setup had answered, which was that no watcher was seen yet.
            let owed = case
                .lines
                .iter()
                .any(|line| line.contains("could not be confirmed"));
            assert!(
                !owed || (record.is_none() && accepted(phase, point)),
                "{what}"
            );
            if !owed {
                nothing_waits(&s, &what);
            }
            if route == "update" {
                assert!(
                    before && s.path(r"home\accounts\scratch").exists(),
                    "{what}"
                );
            }
        }
    });
}

#[test]
fn a_removal_by_a_version_without_the_record_leaves_nothing_to_go_back_to() {
    everywhere(|route, phase, point| {
        let s = cut_at(route, phase, point);
        let home = s.path("home");
        for entry in fs::read_dir(&home).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if matches!(name, "config" | "accounts" | PHASE) {
                continue;
            }
            if path.is_dir() {
                fs::remove_dir_all(path).unwrap();
            } else {
                fs::remove_file(path).unwrap();
            }
        }
        let (answer, case) = next(&s, asked(route), false);
        let what = format!("{route} {phase:?} {point:?} {:?}", case.lines);
        assert_eq!(answer, Ok(()), "{what}");
        whole(&s, route, NEW, &what);
        nothing_waits(&s, &what);
    });
}

/// An installer without the record came after the cut, began a move of its own and was cut short as well.
#[test]
fn a_journal_of_another_run_is_the_one_that_counts() {
    for phase in [Phase::Verified, Phase::Quiescing] {
        let s = cut_at("change", phase, Checkpoint::Completed);
        let home = s.path("home");
        for tree in ["app", "runtime"] {
            fs::rename(
                home.join(tree),
                home.join(format!("{tree}.old-20260202020202")),
            )
            .unwrap();
        }
        let plan = records::journal::Journal::new(
            Stamp::parse("20260202020202").unwrap(),
            &[records::journal::Tree::App, records::journal::Tree::Runtime],
            WHEN,
            false,
        )
        .unwrap();
        s.put(
            &format!(r"home\{JOURNAL}"),
            plan.bytes(home.to_str().unwrap()).unwrap(),
        );
        s.put(
            &format!(r"home\{}", records::PENDING),
            "advanced running off 1.1.0",
        );
        let (answer, case) = next(&s, ARGS, false);
        assert_eq!(answer, Ok(()), "{phase:?} {:?}", case.lines);
        whole(&s, "change", NEW, "another journal");
        nothing_waits(&s, "another journal");
    }
}

/// What a power loss or a security program took of the files a cut run had moved or written.
#[test]
fn files_that_are_gone_or_torn_do_not_keep_the_next_run_from_installing() {
    for args in [ARGS, &["-AllowEditionChange"][..]] {
        for (phase, harm) in [
            (Phase::Copying, "torn"),
            (Phase::RootsReplacing, "torn"),
            (Phase::SetupStarting, "torn root"),
            (Phase::TreesMoving, "app"),
            (Phase::Copying, "runtime"),
            (Phase::SetupStarting, "app"),
            (Phase::SetupStarting, "journal"),
            (Phase::SetupStarting, "pending"),
        ] {
            let s = cut_at("change", phase, Checkpoint::Completed);
            match harm {
                "torn" => s.put(r"home\app\extra", [0; 3]),
                "torn root" => s.put(&format!(r"home\{}", REQUIRED[4]), [0; 7]),
                "journal" => fs::remove_file(mapped(&s, "home", JOURNAL)).unwrap(),
                "pending" => s.put(&format!(r"home\{}", records::PENDING), [0; 20]),
                tree => fs::remove_dir_all(mapped(&s, "home", &format!("{tree}.{ASIDE}"))).unwrap(),
            }
            let (answer, case) = next(&s, args, false);
            let what = format!("{phase:?} {harm} {args:?} {:?}", case.lines);
            assert_eq!(answer, Ok(()), "{what}");
            // The other tree of a version that lost one is swept by the next run.
            let other = format!("{}.{ASIDE}", if harm == "app" { "runtime" } else { "app" });
            let _ = fs::remove_dir_all(mapped(&s, "home", &other));
            whole(&s, "change", NEW, &what);
            nothing_waits(&s, &what);
        }
    }
}

/// An answer given to the cut run is the default of another one, and no more than that.
#[test]
fn the_answer_before_the_cut_is_the_default_of_another_archive_too() {
    for (phase, point) in [
        (Phase::Verified, Checkpoint::Intent),
        (Phase::Verified, Checkpoint::Completed),
        (Phase::IntentRecorded, Checkpoint::Intent),
        (Phase::Copying, Checkpoint::Completed),
    ] {
        for answered in [false, true] {
            let s = seed(true);
            cut(&s, &mut scenario(true), &["-SkipStartup"], phase, point);
            s.put(&format!(r"payload\{MANIFEST}"), NEWER);
            let mut case = Case {
                recover: true,
                goes_on: true,
                running: 1,
                answered,
                ..Default::default()
            };
            case.run_install(&s, &["-Silent"], false).unwrap();
            assert!(
                case.calls.iter().any(
                    |role| matches!(role, Role::Setup { skip_startup, .. } if *skip_startup != answered)
                ),
                "{phase:?} {point:?} {answered} {:?}",
                case.calls
            );
        }
    }
}

/// A program of the home was still running, so nothing was removed: what was cut short goes on as if nobody had asked.
#[test]
fn a_refused_removal_leaves_what_was_cut_short_as_it_was() {
    for route in ROUTES {
        let s = cut_at(route, Phase::Copying, Checkpoint::Completed);
        let record = fs::read(mapped(&s, "home", PHASE)).unwrap();
        let (code, lines, s) = uninstall::of_what_stands(s, &["-Uninstall", "-Purge"], "host");
        assert_ne!(code, 0, "{route} {lines:?}");
        assert_eq!(fs::read(mapped(&s, "home", PHASE)).unwrap(), record);
        let (answer, case) = next(&s, asked(route), false);
        assert_eq!(answer, Ok(()), "{route} {:?}", case.lines);
        whole(&s, route, NEW, route);
        nothing_waits(&s, route);
    }
}

/// The previous version was on its way back when that run was cut short as well.
#[test]
fn another_archive_goes_on_from_a_cut_on_the_way_back() {
    for second in [
        "undo checkpoint:Reversing",
        "reversed:app.old-20260101121314.sweep",
        "reversed:runtime.old-20260101121314.sweep",
        "reversed:app",
        "reversed:runtime",
        "root restored:CodexAutoResumeSettings.exe",
        "old setup:exit",
        "undo checkpoint:Registered",
    ] {
        let s = seed(false);
        let i = trace(false).iter().position(|v| v == "exit:setup").unwrap();
        stop_at(&s, false, i, "exit:setup");
        stop_at(&s, false, 0, second);
        s.put(&format!(r"payload\{MANIFEST}"), NEWER);
        let (answer, case) = next(&s, ARGS, false);
        assert_eq!(answer, Ok(()), "{second} {:?}", case.lines);
        whole(&s, "change", NEWER, second);
        nothing_waits(&s, second);
    }
}

/// The way in reads the home before this run settles anything there, and is held to that and to nothing later.
#[test]
fn what_the_way_in_had_read_is_what_stood_before_the_cut_was_settled() {
    for (told, good) in [("1.2.0", true), ("1.1.0", false)] {
        let s = cut_at("update", Phase::SetupStarting, Checkpoint::Completed);
        let before = collect(&s.path("home"));
        s.put(&format!(r"payload\{MANIFEST}"), NEWER);
        let mut case = Case {
            recover: true,
            goes_on: true,
            running: 1,
            problem: "later",
            told: Some(told),
            ..Default::default()
        };
        let answer = case.run_install(&s, &[], false);
        assert_eq!(answer.is_ok(), good, "{told} {:?}", case.lines);
        if good {
            whole(&s, "update", NEWER, told);
        } else {
            assert_eq!(collect(&s.path("home")), before);
        }
    }
}

#[test]
fn a_removal_does_not_read_a_choice_of_another_version_that_is_damaged() {
    for bytes in [&b"{"[..], b"{\"version\": 2}"] {
        let s = cut_at("update", Phase::Copying, Checkpoint::Completed);
        s.put(&format!(r"home\{}", records::pick::PICK), bytes);
        let (code, lines, s) = uninstall::of_what_stands(s, &["-Uninstall"], "");
        assert_eq!(code, 0, "{lines:?}");
        assert!(!mapped(&s, "home", records::pick::PICK).exists());
        assert!(s.path(r"home\accounts\scratch").exists());
    }
}

/// Set aside for a deletion that was approved with the change, and not deleted yet.
#[test]
fn a_removal_that_keeps_the_data_keeps_accounts_that_waited_for_their_deletion() {
    let s = recover::interrupt(false, "staged");
    assert!(!s.path(r"home\accounts\scratch").exists());
    let (code, lines, s) = uninstall::of_what_stands(s, &["-Uninstall"], "");
    assert_eq!(code, 0, "{lines:?}");
    assert!(s.path(r"home\accounts\scratch").exists(), "{lines:?}");
}
