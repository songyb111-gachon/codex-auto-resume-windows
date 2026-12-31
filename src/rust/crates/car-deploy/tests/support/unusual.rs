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
