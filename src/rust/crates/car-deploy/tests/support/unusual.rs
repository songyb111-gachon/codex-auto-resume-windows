//! What an installation meets that no ordinary one does: a folder that is held, a file that was lost before, a clock that
//! was set back.
use super::recover::consistent;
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
