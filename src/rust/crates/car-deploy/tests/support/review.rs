use super::*;
use crate::records::*;
use std::os::windows::fs::OpenOptionsExt;

const SETUP: &str = r#"
$OwnedHome=$PSScriptRoot
$AppDir=Join-Path $OwnedHome 'app'
$pendingPath=Join-Path $OwnedHome '.codex-auto-resume-installing'
$installTag=Join-Path $AppDir '.codex-auto-resume-installing'
$SkipStartup=$false
"#;

pub(super) fn hold(tmp: &Scratch, name: &str) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(tmp.path(name))
        .unwrap()
}

#[test]
fn identical_retry_never_replaces_either_half_of_the_pair() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let publish =
        format!("{SETUP}\nSave-PendingInstall -From first -Running $false -Version '1.2' -Fresh");
    tmp.script(&publish);
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let first = Pending::new(Origin::First, false, false, "1.2", None);
    let before = folder.file_stamp(Path::new(PENDING)).unwrap();
    let choice = Choice::New.bytes(before.0);
    assert_eq!(fs::read(tmp.path(CHOICE)).unwrap(), choice);
    // Both records are readable but cannot be replaced, retired or truncated.
    let _line = hold(&tmp, PENDING);
    let _choice = hold(&tmp, CHOICE);
    tmp.script(&publish);
    store.save(&first, Choice::New).unwrap();
    assert_eq!(folder.file_stamp(Path::new(PENDING)).unwrap(), before);
    assert_eq!(fs::read(tmp.path(CHOICE)).unwrap(), choice);
    assert_eq!(
        pending(&folder, ""),
        Ok(State::Interrupted(first, Some(Choice::New)))
    );
    for name in [PENDING, CHOICE] {
        assert!(!tmp.path(&format!("{name}.writing")).exists());
    }
}

#[test]
fn publication_retries_after_a_cut_even_with_the_same_store() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let temp = format!("{PENDING}.writing");
    tmp.put(&temp, "partial");
    tmp.script(&format!(
        "{SETUP}\nSave-PendingInstall -From standard -Running $true -Version '1.2'"
    ));
    let expected = fs::read(tmp.path(PENDING)).unwrap();
    let next = Pending::new(
        Origin::Existing(crate::request::Edition::Standard),
        true,
        false,
        "1.2",
        None,
    );
    tmp.put(&temp, "not our temporary");
    assert!(store.save(&next, Choice::Set).is_err());
    assert_eq!(fs::read(tmp.path(&temp)).unwrap(), b"not our temporary");
    fs::remove_file(tmp.path(&temp)).unwrap();
    for cut in 0..=expected.len() {
        tmp.put(PENDING, "standard stopped off 1");
        let failed = folder
            .temporary(Path::new(PENDING))
            .unwrap()
            .flush(&expected[..cut])
            .unwrap();
        assert!(tmp.path(&temp).exists());
        drop(failed);
        store.save(&next, Choice::Set).unwrap();
        assert_eq!(fs::read(tmp.path(PENDING)).unwrap(), expected);
        assert!(!tmp.path(&temp).exists());
    }
    fs::create_dir(tmp.path(&temp)).unwrap();
    assert!(store.save(&next, Choice::Set).is_err());
    assert!(tmp.path(&temp).is_dir());
    assert_eq!(fs::read(tmp.path(PENDING)).unwrap(), expected);
    tmp.put("foreign.writing", "owned elsewhere");
    assert!(folder.publish(Path::new("foreign"), b"no", true).is_err());
    assert_eq!(
        fs::read(tmp.path("foreign.writing")).unwrap(),
        b"owned elsewhere"
    );
}

#[test]
fn a_second_name_of_another_file_is_not_our_temporary() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put("other", "keep");
    let temp = tmp.path(&format!("{PENDING}.writing"));
    fs::hard_link(tmp.path("other"), &temp).unwrap();
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    assert!(Store::new(&proof, &folder).is_err());
    assert_eq!(fs::read(temp).unwrap(), b"keep");
    assert_eq!(fs::read(tmp.path("other")).unwrap(), b"keep");
}

#[test]
fn an_untagged_manifest_supersedes_an_oversized_line() {
    let tmp = Scratch::new();
    tmp.put(PENDING, "x".repeat(4097));
    tmp.put(r"app\.codex-plugin\plugin.json", "{}");
    let answer = tmp.script(&format!(
        "{SETUP}\n$null -eq (Get-PendingInstall $OwnedHome)\nTest-OwedStart '1'"
    ));
    assert_eq!(answer, "True\nFalse\n");
    assert_eq!(pending(&tmp.folder(), "1"), Ok(State::Clear));
    assert_eq!(pending(&tmp.folder(), ""), Ok(State::Clear));
    tmp.put(TAG, "");
    assert_eq!(pending(&tmp.folder(), "1"), Err(Fault::Damaged));
}

#[test]
fn the_tag_is_a_leaf_even_with_content() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(PENDING, "standard running on 1");
    tmp.put(TAG, "x");
    tmp.put(r"app\.codex-plugin\plugin.json", "{}");
    let answer = tmp.script(&format!(
        "{SETUP}\nSet-InstallTag\n(Get-PendingInstall $OwnedHome).Record"
    ));
    assert_eq!(answer, "standard running on 1\n");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let record = Pending::read(answer.trim().as_bytes()).unwrap();
    assert_eq!(
        pending(&folder, "1"),
        Ok(State::Interrupted(record.clone(), None))
    );
    store.save(&record, Choice::Set).unwrap();
    assert_eq!(fs::read(tmp.path(TAG)).unwrap(), b"x");
}

#[test]
fn keep_leaves_an_ordinary_note_alone_without_reading_it() {
    use crate::request::Removal;
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(REMOVING, "purge");
    let answer = tmp.script(&format!(
        r#"{SETUP}
Write-RemovalFile $RemovalNote 'replacement'
[IO.File]::ReadAllText((Join-Path $OwnedHome $RemovalNote)).Trim() -ceq 'purge'
"#
    ));
    assert_eq!(answer, "True\nTrue\n");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    store.removing(Removal::Keep).unwrap();
    assert_eq!(fs::read(tmp.path(REMOVING)).unwrap(), b"purge");
    for text in ["purge", "  purge\r\n", "\u{feff}purge\n"] {
        assert_eq!(removal(text.as_bytes()), Ok(Removal::Purge));
    }
    tmp.put(REMOVING, "x".repeat(4097));
    store.removing(Removal::Keep).unwrap();
    assert_eq!(fs::read(tmp.path(REMOVING)).unwrap(), vec![b'x'; 4097]);
}

#[test]
fn the_retained_sign_in_is_independent_of_a_pending_answer() {
    use crate::request::Origin::Script;
    use crate::request::{Answers, Archive, Asked, Edition, ObservedHome, Previous, Request};
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let start = SCRIPT
        .find("    if (-not $upgrade -and -not $SkipStartup -and -not $script:SignInAnswered)")
        .unwrap();
    let rule = &SCRIPT[start..];
    let rule = &rule[..rule.find("\n    }").unwrap() + 6];
    for note in ["off", "on", "bad"] {
        tmp.put(left::SIGN_IN, format!("{note}\r\n"));
        let saved = store.previous_sign_in();
        assert_eq!(
            saved,
            match note {
                "off" => Some(false),
                "on" => Some(true),
                _ => None,
            }
        );
        let lines = tmp.script(&format!(
            r#"{SETUP}
$SignInLeftName='sign-in-left.txt'
function Step {{}}
foreach ($case in 'fresh','pending-on','pending-off','upgrade'){{
    $upgrade=$case -eq 'upgrade'
    $pending=$null
    if ($case -like 'pending-*') {{ $pending=@{{ Skip=($case -eq 'pending-off') }} }}
    foreach ($script:SignInAnswered in $false,$true){{
        foreach ($skip in $false,$true){{
            $SkipStartup=$skip
{rule}
            [int]$SkipStartup
        }}
    }}
}}
"#
        ));
        let mut expected = lines.lines();
        for case in ["fresh", "pending-on", "pending-off", "upgrade"] {
            for answered in [false, true] {
                for skip in [false, true] {
                    let now = ObservedHome {
                        sign_in_left: saved,
                        edition: (case == "upgrade").then_some(Edition::Standard),
                        resume: case.starts_with("pending-").then_some(Previous::First {
                            skip_startup: case == "pending-off",
                        }),
                        ..Default::default()
                    };
                    let args: &[&str] = if skip { &["-SkipStartup"] } else { &[] };
                    let Asked::Transaction(request) = Request::parse(
                        Script {
                            expected: None,
                            updating: false,
                            confirmation: None,
                        },
                        args,
                        Archive {
                            edition: Edition::Standard,
                            version: "2",
                        },
                        &now,
                        Answers {
                            sign_in_answered: answered,
                            ..Default::default()
                        },
                    )
                    .unwrap()
                    .after_checks(|_| Ok(()))
                    .unwrap() else {
                        panic!()
                    };
                    let actual = request.skip_startup();
                    let script = expected.next().unwrap() == "1";
                    assert_eq!(
                        actual, script,
                        "{note} {case} answered={answered} skip={skip}"
                    );
                }
            }
        }
        assert_eq!(expected.next(), None);
    }
}

#[test]
fn future_records_can_add_fields_but_cannot_repeat_even_an_escaped_key() {
    use crate::records::{journal::Journal, pick::Pick};
    assert_eq!(
        Pick::read(br#"{"form":7,"new":{"key":1}}"#),
        Err(Fault::Newer(7))
    );
    for bytes in [
        br#"{"version":1,"vers\u0069on":2}"#.as_slice(),
        br#"{"version":2,"new":{"key":1,"key":2}}"#,
    ] {
        assert_eq!(Journal::read(bytes, "home"), Err(Fault::Damaged));
    }
}

#[test]
fn an_occupied_choice_temporary_does_not_erase_the_provisional_answer() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let foreign = format!("{CHOICE}.writing");
    tmp.put(&foreign, "unrelated");
    let first = Pending::new(Origin::First, false, true, "1.2", None);
    store.save(&first, Choice::Set).unwrap();
    assert_eq!(fs::read(tmp.path(&foreign)).unwrap(), b"unrelated");
    assert_eq!(
        pending(&folder, ""),
        Ok(State::Interrupted(first, Some(Choice::Set)))
    );
}

#[test]
fn reopening_preserves_unidentified_siblings() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let _ = Store::new(&proof, &folder).unwrap();
    let name = format!("{PENDING}.writing");
    tmp.put(&name, b"other program");
    tmp.put(r"config\advanced.migrating.writing\personal", b"private");
    let _ = Store::new(&proof, &folder).unwrap();
    let retained = |dir: &Path, base: &str| {
        let paths: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&format!("{base}.retained-"))
            })
            .collect();
        assert_eq!(paths.len(), 1);
        paths[0].clone()
    };
    assert_eq!(fs::read(retained(&tmp.0, &name)).unwrap(), b"other program");
    let tree = retained(&tmp.path("config"), "advanced.migrating.writing");
    assert_eq!(fs::read(tree.join("personal")).unwrap(), b"private");
}

/// A finished installation stands over a line that an earlier one left. A new line that cannot be written marks nothing,
/// so the old one does not come true again.
#[test]
fn a_line_that_cannot_be_written_never_makes_a_stale_one_true() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(PENDING, "first stopped off 0.6.27");
    tmp.put(r"app\.codex-plugin\plugin.json", "{}");
    let folder = tmp.folder();
    assert_eq!(pending(&folder, ""), Ok(State::Clear));
    let lock = tmp.lock();
    let locked = lock.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let record = Pending::read(b"standard running on 0.6.28").unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(tmp.path(PENDING))
        .unwrap();
    assert!(store.save(&record, Choice::Set).is_err());
    drop(held);
    assert!(!tmp.path(TAG).exists());
    assert_eq!(pending(&folder, ""), Ok(State::Clear));
}
