use super::*;
use crate::outcome::SetupResult;
use crate::plan::{Checkpoint, INSTALL, Phase, REMOVE};
use crate::records::journal::*;
use crate::records::left::{EDITION, SIGN_IN};
use crate::records::phase::*;
use crate::records::pick::*;
use crate::records::*;
use crate::request::{Desktop, Edition, Operation, Removal};

const WHEN: &str = "2026-01-01T12:13:14+09:00";

fn begin(folder: &Folder, store: &Store, removal: bool) -> Coordinator {
    let old = Release {
        edition: Edition::Advanced,
        version: "0.6.29".into(),
    };
    let new = Release {
        edition: Edition::Standard,
        version: "0.6.30-beta".into(),
    };
    Coordinator::begin(Intent {
        transaction: 17,
        user: car_platform::kernel::user_sid().unwrap(),
        created: folder.directory_id().unwrap().1,
        request: "a".repeat(64),
        home: folder.identity().unwrap(),
        source: Some(old),
        target: if removal { None } else { Some(new) },
        operation: if removal {
            Operation::Remove(Removal::Keep)
        } else {
            Operation::ToStandard {
                delete_accounts: true,
            }
        },
        desktop: Desktop::Preserve,
        skip_startup: true,
        answered: true,
        running: true,
        stamp: Stamp::parse("20260101121314").unwrap(),
        inventory: store.inventory().unwrap(),
    })
    .unwrap()
}

#[test]
fn each_phase_is_durable_before_the_next_and_old_sweepers_keep_the_journal() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put("app\\file", "original");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    for removal in [false, true] {
        let mut record = begin(&folder, &store, removal);
        let plan = if removal { REMOVE } else { INSTALL };
        let mut skip = record.clone();
        skip.progress.phase = plan.0[1].phase;
        assert!(store.checkpoint(&skip).is_err());
        for action in plan.0 {
            record.progress.phase = action.phase;
            record.progress.checkpoint = Checkpoint::Intent;
            store.checkpoint(&record).unwrap();
            assert_eq!(store.coordinator().unwrap(), Some(record.clone()));
            assert!(store.finish().is_err());
            record.progress.checkpoint = Checkpoint::Completed;
            match action.phase {
                Phase::MovePlanned | Phase::TreesCopied => {
                    assert_eq!(store.checkpoint(&record), Err(Fault::Damaged));
                    let journal = Journal::new(
                        record.intent.stamp,
                        &[Tree::App],
                        WHEN,
                        action.phase == Phase::TreesCopied,
                    )
                    .unwrap();
                    store.publish_journal(&journal).unwrap();
                    assert!(store.retire_journal().is_err());
                }
                Phase::SetupStarting => {
                    assert!(record.bytes().is_err());
                    record.progress.child = Some(Child {
                        pid: 13,
                        created: 147,
                    });
                }
                Phase::SetupAccepted => {
                    record.progress.child = None;
                    assert!(record.bytes().is_err());
                    record.progress.result = Some(SetupResult::LeftStopped);
                }
                Phase::Committing => {
                    store.retire_journal().unwrap();
                }
                _ => {}
            }
            store.checkpoint(&record).unwrap();
            let resumed = Store::new(&proof, &folder).unwrap();
            assert_eq!(resumed.coordinator().unwrap(), Some(record.clone()));
            let mut changed = record.clone();
            changed.intent.answered = false;
            assert!(resumed.checkpoint(&changed).is_err());
        }
        record.progress.registration_due = true;
        store.checkpoint(&record).unwrap();
        assert!(store.finish().is_err());
        record.progress.registration_due = false;
        store.checkpoint(&record).unwrap();
        store.finish().unwrap();
        assert!(store.coordinator().unwrap().is_none());
    }
}

#[test]
fn each_private_record_cut_or_changed_byte_is_detected() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put("codex-auto-resume.ico.old-20251121000000-new", "old");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let mut record = begin(&folder, &store, false);
    record.progress.registration_due = true;
    record.progress.conversion_possible = true;
    record.progress.pending = true;
    record.progress.tagged = true;
    record.progress.stop_requested = true;
    record.progress.owed_start = true;
    record.progress.deletion_due = true;
    record.progress.migration.icon = Some(0);
    record.progress.pick = Some(Pick::new("0.6.29", false, vec![], Some((6, 3))).unwrap());
    let mut bytes = record.bytes().unwrap();
    assert_eq!(Coordinator::read(&bytes), Ok(record.clone()));
    for end in 0..bytes.len() {
        assert!(Coordinator::read(&bytes[..end]).is_err(), "{end}");
        bytes[end] ^= 1;
        assert!(Coordinator::read(&bytes).is_err(), "{end}");
        bytes[end] ^= 1;
    }
    assert_eq!(Coordinator::read(b"CAR 2 future\n"), Err(Fault::Newer(2)));
    let pending = Pending::new(
        Origin::Existing(Edition::Advanced),
        true,
        true,
        "0.6.29",
        None,
    );
    assert!(record.intent.matches_pending(&pending));
    let bytes = pending.bytes();
    for end in 0..bytes.len() {
        if let Ok(cut) = Pending::read(&bytes[..end]) {
            assert!(!record.intent.matches_pending(&cut));
            assert!(!cut.owed("0.6.29"));
        }
    }
    record.intent.home = "00000000-0000000000000000".into();
    tmp.put(PHASE, record.bytes().unwrap());
    assert_eq!(store.coordinator(), Err(Fault::Damaged));
    assert!(store.checkpoint(&record).is_err());
}

#[test]
fn cuts_across_publication_leave_one_owner_per_temporary() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let first = Store::new(&proof, &folder).unwrap();
    let stable = begin(&folder, &first, false);
    first.checkpoint(&stable).unwrap();
    let mut next = stable.clone();
    next.progress.checkpoint = Checkpoint::Completed;
    let targets = [
        OWNER,
        CONFIG,
        r"logs\.owned-by-codex-auto-resume",
        PENDING,
        CHOICE,
        TAG,
        REMOVING,
        PHASE,
        JOURNAL,
        PICK,
        PICK_SCRIPT,
        KEPT,
        SIGN_IN,
        EDITION,
        "CodexAutoResumeSettings.exe.migrating",
        "codex-auto-resume.ico.migrating",
        r"uninstall\install.ps1.migrating",
    ];
    for name in targets {
        tmp.put(&format!("{name}.writing"), "cut");
    }
    tmp.put(&format!("{PHASE}.writing"), next.bytes().unwrap());
    tmp.put(PICK_SCRIPT, "unreferenced");
    let successor = Store::new(&proof, &folder).unwrap();
    assert_eq!(successor.coordinator().unwrap(), Some(stable));
    for name in targets {
        assert!(!tmp.path(&format!("{name}.writing")).exists(), "{name}");
    }
    assert_eq!(successor.kept(true), Ok(None));
    successor.checkpoint(&next).unwrap();
    let again = Store::new(&proof, &folder).unwrap();
    assert_eq!(again.coordinator().unwrap(), Some(next));
    tmp.put(PICK, "bad");
    tmp.put(PICK_SCRIPT, "recoverable");
    assert_eq!(again.pick(), Err(Fault::Damaged));
    assert!(
        Store::new(&proof, &folder)
            .unwrap()
            .kept(true)
            .unwrap()
            .is_some()
    );
    tmp.put(PHASE, "CAR 3 future\n");
    tmp.put(&format!("{PHASE}.writing"), "leave for new version");
    assert!(matches!(Store::new(&proof, &folder), Err(Fault::Newer(3))));
    assert!(tmp.path(&format!("{PHASE}.writing")).exists());
}

/// A cut in the very write of this record leaves its beginning, or nothing but the room for it. What begins otherwise is
/// not known, and stays.
#[test]
fn a_record_cut_while_it_was_written_leaves_nothing_behind() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let whole = begin(&folder, &store, false).bytes().unwrap();
    for (bytes, stays) in [
        (&whole[..], false),
        (&whole[..40], false),
        (b"", false),
        (&[0; 700], false),
        (b"CAR 2 later", true),
        (b"a person's own", true),
    ] {
        tmp.put(&format!("{PHASE}.writing"), bytes);
        Store::new(&proof, &folder).unwrap();
        let kept: Vec<_> = std::fs::read_dir(&tmp.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().contains(".writing"))
            .collect();
        assert_eq!(kept.len(), usize::from(stays), "{kept:?}");
        for path in kept {
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn an_unreadable_journal_is_not_absent_or_corrupt() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    assert_eq!(store.journal(), Ok(None));
    tmp.put(JOURNAL, "partial");
    let held = fs::OpenOptions::new()
        .write(true)
        .share_mode(0)
        .open(tmp.path(JOURNAL))
        .unwrap();
    // Deny reads of the bytes as well as a second open.
    held.lock().unwrap();
    let answer = store.journal();
    assert!(matches!(answer, Err(Fault::Unreadable(_))), "{answer:?}");
    drop(held);
    assert_eq!(store.journal(), Err(Fault::Damaged));
    tmp.put(JOURNAL, r#"{"version":42}"#);
    assert_eq!(store.journal(), Err(Fault::Newer(42)));
}
