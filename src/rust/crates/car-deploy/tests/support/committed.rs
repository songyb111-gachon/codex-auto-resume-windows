//! What an installation cannot take back waits until the new setup has been accepted, and a file that cannot be written or
//! put back is never told as done.
use super::recover::{consistent, interrupt, recovered};
use super::*;
use std::cell::Cell;

fn held(path: &Path, share: u32) -> fs::File {
    let mut open = fs::OpenOptions::new();
    open.read(true).share_mode(share).open(path).unwrap()
}
fn again() -> Case {
    Case {
        recover: true,
        running: 1,
        ..Default::default()
    }
}

#[test]
fn the_plugin_and_the_saved_accounts_change_only_after_the_new_setup_is_accepted() {
    let all = trace(false);
    let at = |key: &str| {
        all.iter()
            .position(|k| k == key)
            .unwrap_or_else(|| panic!("{key}"))
    };
    let accepted = at("exit:setup");
    assert!(accepted < at("deleted:accounts"));
    assert!(accepted < at("add:plugin"));
    // A first installation has nothing to go back to, and its watcher starts with the plugin in place.
    let all = trace(true);
    let first = |key: &str| all.iter().position(|k| k == key).unwrap();
    assert!(first("add:plugin") < first("exit:setup"));
    // Stopped right there, an update has changed neither.
    let s = interrupt(false, "exit");
    assert!(s.path(r"home\accounts\scratch").is_file());
    let added = Rc::new(Cell::new(0));
    let count = Rc::clone(&added);
    let guard = crate::points::observe(move |action, _| {
        count.set(count.get() + i32::from(action == "add"));
        Ok(())
    });
    let mut case = again();
    case.run_install(&s, ARGS, false).unwrap_err();
    drop(guard);
    assert!(case.restored);
    assert_eq!(added.get(), 0, "the version put back has its plugin");
    assert!(s.path(r"home\accounts\scratch").is_file());
}

/// The settings window of an earlier removal is held open. The copy is not whole without it.
#[test]
fn a_first_copy_ends_where_the_window_cannot_be_put_in_place() {
    for name in &REQUIRED[4..] {
        let s = seed(true);
        s.put(&format!(r"home\{name}"), b"held");
        let open = held(&mapped(&s, "home", name), 1);
        let mut case = scenario(true);
        case.run_install(&s, &[], false).unwrap_err();
        assert!(case.calls.is_empty(), "{name} {:?}", case.calls);
        assert!(!case.lines.contains(&M::InPlace.line().text), "{name}");
        assert_eq!(fs::read(mapped(&s, "home", name)).unwrap(), b"held");
        drop(open);
        let mut case = again();
        case.goes_on = true;
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_ok(), "{name} {answer:?} {:?}", case.lines);
        assert_eq!(fs::read(mapped(&s, "home", name)).unwrap(), b"content");
    }
}

#[test]
fn a_root_file_that_cannot_be_kept_is_not_replaced_and_one_that_cannot_go_back_is_said() {
    for name in &REQUIRED[4..] {
        // Nobody may read it, so there is no copy of it, and it stays.
        let s = seed(false);
        let open = held(&mapped(&s, "home", name), 0);
        let mut case = scenario(false);
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(!case.calls.iter().any(|r| matches!(r, Role::Setup { .. })));
        drop(open);
        assert_eq!(fs::read(mapped(&s, "home", name)).unwrap(), b"old");
        let mut case = again();
        let answer = case.run_install(&s, ARGS, false);
        assert!(answer.is_ok() || case.restored, "{name} {:?}", case.lines);

        // The kept one is held when it has to go back.
        let s = interrupt(false, "exit");
        let kept = format!("{name}.migrating");
        assert_eq!(fs::read(mapped(&s, "home", &kept)).unwrap(), b"old");
        let open = held(&mapped(&s, "home", &kept), 0);
        let mut case = again();
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(!case.restored, "{name} {:?}", case.lines);
        for done in [M::Restored, M::OldIntact] {
            assert!(!case.lines.contains(&done.line().text), "{name}");
        }
        assert!(mapped(&s, "home", PHASE).exists());
        drop(open);
        assert_eq!(fs::read(mapped(&s, "home", &kept)).unwrap(), b"old");
        assert!(recovered(&s, false).restored);
    }
}

/// Cut during the health check. The person has paused it or turned the start off since, and a run that goes on sets
/// nothing of that up again.
#[test]
fn a_run_that_goes_on_after_the_health_check_leaves_the_persons_state() {
    for phase in [Phase::Committing, Phase::Checking, Phase::Complete] {
        for point in [Checkpoint::Intent, Checkpoint::Completed] {
            let s = seed(true);
            super::answers::cut(&s, &mut scenario(true), &[], phase, point);
            let mut case = again();
            case.run_install(&s, &["-Silent"], false).unwrap();
            assert!(
                !case
                    .calls
                    .iter()
                    .any(|r| matches!(r, Role::Setup { keep: false, .. })),
                "{phase:?} {point:?} {:?}",
                case.calls
            );
        }
    }
}

/// Whether Codex takes plugins is known before the home is claimed and before a file moves.
#[test]
fn a_codex_without_plugins_stops_it_before_anything_is_touched() {
    for fresh in [true, false] {
        let s = seed(fresh);
        let before = collect(&s.path("home"));
        let mut case = Case {
            problem: "no plugins",
            ..Default::default()
        };
        case.run_install(&s, flags(fresh), false).unwrap_err();
        assert_eq!(
            case.lines.last(),
            Some(&M::NoPluginSupport.line().text),
            "{:?}",
            case.lines
        );
        assert!(case.calls.is_empty() && case.phases.is_empty());
        assert_eq!(collect(&s.path("home")), before);
    }
}

/// Half a program is no installation, and the next run finds none.
#[test]
fn a_first_copy_that_fails_leaves_no_half_program() {
    for event in ["directory", "file", "copied"] {
        let s = seed(true);
        let _hook = crate::points::observe(move |action, _| {
            if action == event {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        let mut case = again();
        let stop = case.run_install(&s, flags(true), false).unwrap_err();
        drop(_hook);
        assert_eq!(stop.recovery, Some(Recovery::UndoCopy), "{event}");
        let mut settling = Case {
            problem: "said",
            ..again()
        };
        settling.run_install(&s, flags(true), false).unwrap_err();
        for tree in ["app", "runtime"] {
            assert!(!mapped(&s, "home", tree).exists(), "{event} {tree}");
        }
        let words = |case: &Case| case.lines.iter().any(|line| line.contains("[x]"));
        assert!(words(&case) && !words(&settling), "{:?}", settling.lines);
        let mut next = again();
        next.goes_on = true;
        next.run_install(&s, flags(true), false).unwrap();
        consistent(&s, true, false);
    }
}
