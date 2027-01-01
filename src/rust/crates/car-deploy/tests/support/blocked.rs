//! A program of ours that a security program takes away, or does not let start, at each point of an installation: what is
//! said, and which version is there afterwards.
use super::*;
use crate::outcome::{Failure as F, Outcome, Stage};

fn texts(failure: F<'_>) -> Vec<String> {
    let last = Outcome::Failed(failure).last();
    last.into_iter().map(|m| m.line().text).collect()
}
/// An older installation, of v0.6.26's form where asked.
fn installed(legacy: bool) -> (Scratch, Case) {
    let (s, case) = older(false);
    if legacy {
        fs::remove_file(mapped(&s, "home", REQUIRED[0])).unwrap();
    }
    (s, case)
}
/// The version that was installed is back, whole and set up, and the last word says so.
fn put_back(s: &Scratch, legacy: bool) {
    let mut case = again();
    case.run_install(s, ARGS, false).unwrap_err();
    assert!(case.restored, "{:?}", case.lines);
    assert_eq!(case.lines.last(), Some(&M::Restored.line().text));
    assert_eq!(said(&case, M::StartedAgain), 0, "nothing ran before");
    assert_eq!(fs::read(mapped(s, "home", MANIFEST)).unwrap(), OLD);
    assert_eq!(fs::read(s.path("registration")).unwrap(), OLD);
    assert_eq!(
        fs::read(mapped(s, "home", REQUIRED[1])).unwrap(),
        b"old runtime"
    );
    assert_eq!(mapped(s, "home", REQUIRED[0]).exists(), !legacy);
    for name in [PHASE, JOURNAL, records::PENDING, records::TAG] {
        assert!(!mapped(s, "home", name).exists(), "{name}");
    }
}
/// Takes `name` away the first time `moment` comes.
fn taken(s: &Scratch, moment: &'static str, name: &str) -> crate::points::Guard {
    let path = mapped(s, "home", name);
    crate::points::observe(move |action, _| {
        if action == moment && path.exists() {
            fs::remove_file(&path).unwrap();
        }
        Ok(())
    })
}

#[test]
fn a_core_that_does_not_answer_for_the_home_changes_nothing() {
    for fresh in [true, false] {
        for why in [
            Unstarted::Refused(2),
            Unstarted::Refused(5),
            Unstarted::NoAnswer(-1073741790),
        ] {
            let s = seed(fresh);
            let before = collect(&s.path("home"));
            let mut case = Case {
                running: 1,
                claim: Some(match why {
                    Unstarted::Refused(code) => ClaimReply::Refused(code),
                    Unstarted::NoAnswer(code) => ClaimReply::NoAnswer(code),
                    Unstarted::Unsettled => unreachable!("asked of no archive"),
                }),
                ..Default::default()
            };
            let stop = case.run_install(&s, flags(fresh), false).unwrap_err();
            assert_eq!(stop.code, 1);
            let stage = if fresh { Stage::First } else { Stage::Existing };
            let last = texts(why.failure(stage));
            assert!(case.lines.ends_with(&last), "{:?}", case.lines);
            assert!(!case.lines.contains(&M::Unclaimed.line().text));
            assert!(case.calls.is_empty(), "{:?}", case.calls);
            assert_eq!(collect(&s.path("home")), before);
            assert_eq!(s.path(r"home\app").exists(), !fresh);
        }
    }
}

#[test]
fn a_core_that_goes_after_the_copy_brings_the_installed_version_back() {
    for legacy in [false, true] {
        let (s, mut case) = installed(legacy);
        let guard = taken(&s, "replaced", REQUIRED[0]);
        case.run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        let last = texts(F::LostCore {
            restoring: true,
            upgrade: true,
        });
        assert!(last[1].contains("is put back now"), "{last:?}");
        let told = case.lines.windows(last.len()).any(|lines| lines == last);
        assert!(told, "{:?}", case.lines);
        assert!(!case.calls.iter().any(|r| matches!(r, Role::Setup { .. })));
        put_back(&s, legacy);
    }
}

#[test]
fn a_core_that_goes_where_no_older_one_is_left_promises_nothing_back() {
    for upgrade in [false, true] {
        let s = seed(true);
        if upgrade {
            // An update that was cut short, and both program folders have gone since.
            s.put(
                &format!(r"home\{}", records::PENDING),
                "standard stopped on 1.1.0",
            );
        }
        let guard = taken(&s, "replaced", REQUIRED[0]);
        let mut case = scenario(true);
        case.run_install(&s, &[], false).unwrap_err();
        drop(guard);
        let last = texts(F::LostCore {
            restoring: false,
            upgrade,
        });
        assert_eq!(last[1].contains("already been replaced"), upgrade);
        assert!(case.lines.ends_with(&last), "{:?}", case.lines);
        let mut case = again();
        case.goes_on = true;
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_ok(), "{upgrade} {answer:?} {:?}", case.lines);
        assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
    }
}

#[test]
fn a_core_that_is_refused_before_setup_brings_the_installed_version_back() {
    for legacy in [false, true] {
        for code in [2, 225] {
            let (s, mut case) = installed(legacy);
            case.refused = Some(code);
            case.run_install(&s, ARGS, false).unwrap_err();
            let why = crate::output::refusal(crate::output::Name("codex-auto-resume.exe"), code);
            let back = if legacy {
                M::RestoreLegacy
            } else {
                M::RestorePrevious
            };
            let last = [why, M::Unsigned, M::SigningLink, back].map(|m| m.line().text);
            assert!(case.lines.ends_with(&last), "{:?}", case.lines);
            assert_eq!(said(&case, M::AlreadyReplaced), 0);
            put_back(&s, legacy);
        }
    }
}

/// A file of the watcher that goes once everything is in place: named, with what that means, and never a success.
#[test]
fn a_watcher_file_that_goes_is_named_with_what_it_means() {
    for (moment, fresh) in [
        ("setup", true),
        ("setup", false),
        ("doctor", true),
        ("doctor", false),
    ] {
        let s = seed(fresh);
        let guard = taken(&s, moment, DLL);
        let mut case = Case {
            running: 1,
            setup: if fresh { 2 } else { 4 },
            ..Default::default()
        };
        case.run_install(&s, flags(fresh), false).unwrap_err();
        drop(guard);
        let at = crate::output::Location(DLL.strip_prefix(r"app\").unwrap());
        let (what, means) = if moment == "setup" {
            (M::MissingAfterSetup(at), M::CannotRun)
        } else {
            (M::MissingAfterDoctor(at), M::CannotWatch)
        };
        let from = crate::output::Detail("it was installed");
        let named = M::Incomplete(crate::output::Name("car_core.dll"), from);
        let last = match (moment, fresh) {
            ("doctor", _) => vec![M::Problems],
            (_, true) => vec![M::SetupFailed, M::NotWatching, M::RetrySetup],
            _ => vec![M::RestorePrevious],
        };
        for message in [what, named, means].into_iter().chain(last.iter().copied()) {
            assert_eq!(said(&case, message), 1, "{moment} {:?}", case.lines);
        }
        assert_eq!(
            case.lines.last(),
            last.last().map(|m| m.line().text).as_ref()
        );
        assert_eq!(said(&case, M::Updated) + said(&case, M::Running), 0);
    }
}
