//! The new core's first start at its final place, on a PC that does not let it run.
use super::*;
use crate::outcome::{Failure as F, Outcome};

/// Every name in the folder with its size, and what a program folder holds.
fn trees(s: &Scratch) -> Vec<String> {
    fn walk(at: &Path, into: &mut Vec<String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, into);
            } else {
                into.push(format!("{} {}", path.display(), hash(&path)));
            }
        }
    }
    let mut all = Vec::new();
    for name in ["app", "runtime"] {
        walk(&mapped(s, "home", name), &mut all);
    }
    all.sort();
    all
}
fn hash(path: &Path) -> String {
    car_machine::hash::hex(&car_machine::hash::sha256(&fs::read(path).unwrap()))
}

fn stopped(s: &Scratch, fresh: bool, why: Unstarted) -> Case {
    let mut case = scenario(fresh);
    case.unstarted = Some(why);
    let stop = case.run_install(s, flags(fresh), false).unwrap_err();
    assert_eq!(stop.unstarted, Some(why));
    assert_eq!(stop.recovery, Some(Recovery::UndoCopy));
    assert!(stop.fault.is_none());
    // Not a word of it yet: what the refusal says is true only once the files are back.
    assert!(!case.lines.iter().any(|line| line.contains("[x]")));
    let mut settling = Case {
        recover: true,
        running: 1,
        unstarted: Some(why),
        reopen: stop.reopen,
        ..Default::default()
    };
    let answer = settling.run_install(s, flags(fresh), false);
    assert!(answer.is_err() && settling.restored, "{answer:?}");
    settling
}

fn last(why: Unstarted, stage: crate::outcome::Stage) -> Vec<String> {
    Outcome::Failed(F::EngineStart(why.why(), stage))
        .last()
        .into_iter()
        .map(|m| m.line().text)
        .collect()
}

/// The installed version is whole again, set up by its own programs from its own folder with its watcher running, and
/// the last lines are the ones that have always been said where the new core could not run.
#[test]
fn a_new_core_that_cannot_run_leaves_the_installed_version_as_it_was() {
    for why in [Unstarted::Refused(225), Unstarted::NoAnswer(-1073741790)] {
        let s = seed(false);
        let before = trees(&s);
        let settled = stopped(&s, false, why);
        assert_eq!(trees(&s), before);
        assert!(
            matches!(
                settled
                    .calls
                    .iter()
                    .rev()
                    .find(|role| matches!(role, Role::Setup { .. })),
                Some(Role::Setup { stopped: false, .. })
            ),
            "{:?}",
            settled.calls
        );
        assert!(settled.lines.contains(&M::StartedAgain.line().text));
        let said = last(why, crate::outcome::Stage::Existing);
        assert!(said[1].contains("goes on"), "{said:?}");
        assert!(settled.lines.ends_with(&said), "{:?}", settled.lines);
        for name in [PHASE, records::PENDING, records::journal::JOURNAL] {
            assert!(!mapped(&s, "home", name).exists(), "{name}");
        }
    }
}

/// One that was ended after three minutes without a word is as little a version to go on with as one that was refused.
#[test]
fn a_new_core_that_never_answers_leaves_the_installed_version_as_it_was() {
    let s = seed(false);
    let before = trees(&s);
    let mut case = scenario(false);
    case.problem = "never answers";
    let stop = case.run_install(&s, flags(false), false).unwrap_err();
    assert_eq!(stop.recovery, Some(Recovery::UndoCopy));
    assert_eq!(
        stop.fault,
        Some(crate::records::Fault::Unreadable(Unreadable::TimedOut))
    );
    assert_ne!(trees(&s), before);
    let mut settling = Case {
        recover: true,
        running: 1,
        reopen: stop.reopen,
        ..Default::default()
    };
    let answer = settling.run_install(&s, flags(false), false);
    assert!(answer.is_err() && settling.restored, "{answer:?}");
    assert_eq!(trees(&s), before);
    let lines = &settling.lines;
    assert!(lines.contains(&M::StartedAgain.line().text), "{lines:?}");
    assert!(!mapped(&s, "home", PHASE).exists());
}

/// A first installation leaves none of its programs behind, and ends there instead of beginning again.
#[test]
fn a_first_installation_whose_core_cannot_run_takes_its_files_away() {
    let s = seed(true);
    let why = Unstarted::Refused(5);
    let settled = stopped(&s, true, why);
    assert!(trees(&s).is_empty(), "{:?}", trees(&s));
    let said = last(why, crate::outcome::Stage::First);
    assert!(said[1].contains("Nothing was installed"), "{said:?}");
    assert!(settled.lines.ends_with(&said), "{:?}", settled.lines);
    assert!(
        !settled
            .calls
            .iter()
            .any(|role| matches!(role, Role::Setup { .. }))
    );
    // The next one begins from nothing and is not in the way of itself.
    let mut again = scenario(true);
    again.problem = "later";
    again.recover = true;
    again.goes_on = true;
    let answer = again.run_install(&s, flags(true), false);
    assert!(answer.is_ok(), "{answer:?} {:?}", again.lines);
}
