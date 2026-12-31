use super::*;
use crate::removal::{Left, purge};
use std::os::windows::fs::OpenOptionsExt;

fn sweep(tmp: &Scratch) -> Answer<Vec<Left>> {
    let home = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&home, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    purge(&proof, &home)
}

#[test]
fn purge_remainder_checks_the_marker_type_size_and_whole_name() {
    let s = Scratch::new();
    s.put(OWNER, "");
    s.put(CONFIG, "");
    s.put(r"logs\.owned-by-codex-auto-resume", "");
    s.put(r"accounts\.owned-by-codex-auto-resume", "");
    let mine = [
        r"config\state.v5-backup-20250229T121314Z.sqlite",
        r"config\state.v7-backup-20240229T121314Z.sqlite",
        r"config\settings.unreadable-20241231T250000Z.json",
        r"config\failure-seen.abcdefg.tmp",
        r"config\state.sqlite.displaced-0123456789ABCDEF0123456789ABCDEF",
        r"config\compatibility.json.unavailable",
        r"config\.state-4294967296-1.tmp",
        r"config\usage-checks\early.notes",
        r"config\usage-checks\2-18446744073709551616.tmp",
        // The installation's own settings folder, not the sources of the other edition.
        concat!(r"config\advanced", r"\mine"),
        r"config\advanced.rust-2026010112131\mine",
        r"logs\numbers.log.1.mine",
        r"logs\errors.log\mine",
        r"accounts2\mine.dat",
    ];
    let ours = [
        r"config\state.v5-backup-20240229T121314Z.sqlite",
        r"config\settings.unreadable-20241231T120000Z-99.json",
        r"config\state.sqlite",
        r"config\usage-answers.sqlite-wal",
        r"config\state.sqlite.restore-0123456789abcdef0123456789abcdef.writing",
        r"config\state.sqlite.displaced-0123456789abcdef0123456789abcdef",
        r"config\failure-seen.a1b2c3d4.tmp",
        r"config\settings.json",
        r"config\.state-4294967295-1.tmp-journal",
        r"config\usage-checks\2-18446744073709551615.tmp",
        r"config\usage-checks\early.lock",
        r"config\advanced.rust-20260101121314\data",
        r"config\advanced.migrating\data",
        r"config\advanced.migrating.writing\data",
        r"logs\numbers.log.1",
        r"logs\launcher.log",
        r"accounts\one.dat",
    ];
    for name in mine.into_iter().chain(ours) {
        s.put(name, "bytes");
    }
    assert_eq!(sweep(&s), Ok(vec![]));
    for name in mine {
        assert_eq!(fs::read(s.path(name)).unwrap(), b"bytes", "{name}");
    }
    for name in ours {
        assert!(!s.path(name).exists(), "{name}");
    }
    assert!(s.path(CONFIG).exists());
    assert!(!s.path("accounts").exists());
}

#[test]
fn a_held_log_and_a_backup_are_both_named_and_retryable() {
    let s = Scratch::new();
    s.put(OWNER, "");
    s.put(CONFIG, "");
    s.put(r"logs\.owned-by-codex-auto-resume", "");
    let held = [r"logs\errors.log.1", r"config\advanced.migrating\settings"];
    let files = held.map(|name| {
        s.put(name, "busy");
        fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(s.path(name))
            .unwrap()
    });
    let left = sweep(&s).unwrap();
    for name in [held[0], r"config\advanced.migrating"] {
        assert!(left.iter().any(|p| p.path == s.path(name)), "{left:?}");
    }
    assert!(s.path(CONFIG).is_file());
    drop(files);
    assert_eq!(sweep(&s), Ok(vec![]));
    for dir in ["logs", "config"] {
        assert!(!s.path(dir).exists());
    }
}

#[test]
fn folders_without_their_markers_do_not_belong_to_a_purge() {
    let s = Scratch::new();
    s.put(OWNER, "");
    for name in [
        r"config\settings.json",
        r"logs\errors.log",
        r"accounts\saved.dat",
    ] {
        s.put(name, "mine");
        assert_eq!(sweep(&s), Ok(vec![]));
        assert!(s.path(name).is_file());
    }
}
