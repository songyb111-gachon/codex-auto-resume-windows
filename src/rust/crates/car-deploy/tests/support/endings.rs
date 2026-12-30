//! What a failed run leaves behind and what it says last.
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
