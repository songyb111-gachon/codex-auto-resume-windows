//! The advanced edition takes back what it still has to send only once the version that replaces it has been seen to run.
use super::recover::{consistent, leftovers};
use super::worker::WAITING;
use super::*;
use crate::outcome::{Failure as F, Outcome};

fn advanced() -> Scratch {
    let s = seed(false);
    s.put(
        r"home\app\scripts\bootstrap.ps1",
        "$words = 'prepare-change', 'edition'",
    );
    s.put(WAITING, "Go on with the list");
    s
}
fn leaving(problem: &'static str) -> Case {
    Case {
        problem,
        ..scenario(false)
    }
}
fn settling(stop: Stop, problem: &'static str) -> Case {
    Case {
        recover: true,
        running: 1,
        unstarted: stop.unstarted,
        reopen: stop.reopen,
        problem,
        ..Default::default()
    }
}

/// Nothing of it is gone where the copy stops, where this PC does not let the new core run, and where the edition itself
/// refuses. It is installed as before with its watcher running, and the reason is the last thing that is said.
#[test]
fn what_waits_is_still_there_where_the_new_version_does_not_take_over() {
    let refused = Unstarted::Refused(225);
    let mute = Unstarted::NoAnswer(-1073741790);
    for (what, unstarted, cut) in [
        ("held", None, Some("copy")),
        ("full", None, Some("file")),
        ("gone", None, Some("first start")),
        ("refused", Some(refused), None),
        ("mute", Some(mute), None),
        ("refuses itself", None, None),
    ] {
        let s = advanced();
        let problem = match what {
            "refuses itself" => what,
            _ => "asks itself",
        };
        let mut case = Case {
            unstarted,
            ..leaving(problem)
        };
        let guard = crate::points::observe(move |action, _| match cut == Some(action) {
            true => Err(Unreadable::System(112)),
            false => Ok(()),
        });
        let stop = case.run_install(&s, ARGS, false).unwrap_err();
        drop(guard);
        assert_eq!(stop.recovery, Some(Recovery::UndoCopy), "{what}");
        assert_eq!(
            case.calls.contains(&Role::PrepareChange),
            what == "refuses itself",
            "{what} {:?}",
            case.calls
        );
        let reason = stop.unstarted;
        assert_eq!(reason.is_some(), cut.is_none(), "{what}");
        let mut settled = settling(stop, problem);
        settled.run_install(&s, ARGS, false).unwrap_err();
        assert!(settled.restored, "{what} {:?}", settled.lines);
        assert!(s.path(WAITING).is_file(), "{what}");
        assert_eq!(settled.running, 0, "{what} {:?}", settled.calls);
        consistent(&s, false, true);
        assert_eq!(leftovers(&s), [""; 0], "{what}");
        let last = reason.map_or(F::CopyRestored, |why| {
            why.failure(crate::outcome::Stage::Existing)
        });
        let last: Vec<_> = Outcome::Failed(last)
            .last()
            .into_iter()
            .map(|m| m.line().text)
            .collect();
        assert!(settled.lines.ends_with(&last), "{what} {:?}", settled.lines);
    }
}

/// From the first move to the start of setup, whatever the cut comes before. The edition that is back has what it waited
/// for, unless it had taken that back itself. A run that goes on asks it once more, and setup finds nothing waiting.
#[test]
fn a_cut_anywhere_in_the_change_is_settled_with_the_waiting_message_or_after_it_was_taken_back() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::clone(&log);
    let guard = crate::points::observe(move |action, name| {
        events.borrow_mut().push(format!("{action}:{name}"));
        Ok(())
    });
    let s = advanced();
    leaving("asks itself").run_install(&s, ARGS, false).unwrap();
    drop(guard);
    let events = log.take();
    let at = |what: &str| events.iter().position(|e| e.starts_with(what)).unwrap();
    let (moved, settled, launched) = (at("moved:"), at("taken back:"), at("launch:"));
    assert!(at("first start:") < at("settle:") && at("copied:") < at("first start:"));
    assert!(moved < settled && settled < launched);
    for (index, event) in (moved..).zip(&events[moved..=launched]) {
        for goes_on in [false, true] {
            let what = format!("{index} {event} {goes_on}");
            let s = advanced();
            let mut next = 0;
            let guard = crate::points::observe(move |_, _| {
                next += 1;
                match next > index {
                    true => Err(Unreadable::Denied),
                    false => Ok(()),
                }
            });
            leaving("asks itself")
                .run_install(&s, ARGS, false)
                .unwrap_err();
            drop(guard);
            let mut case = Case {
                recover: true,
                goes_on,
                running: 1,
                problem: "asks itself",
                ..Default::default()
            };
            let answer = case.run_install(&s, ARGS, false);
            assert_eq!(
                answer.is_ok(),
                goes_on,
                "{what} {answer:?} {:?}",
                case.lines
            );
            consistent(&s, false, !goes_on);
            let asked = case.calls.contains(&Role::PrepareChange);
            assert_eq!(asked, goes_on, "{what} {:?}", case.calls);
            let waits = !goes_on && index < settled;
            assert_eq!(s.path(WAITING).exists(), waits, "{what}");
        }
    }
}
