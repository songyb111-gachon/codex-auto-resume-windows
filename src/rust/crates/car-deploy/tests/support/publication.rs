use super::*;
use crate::records::*;

#[test]
fn a_successor_discards_only_unpublished_bytes() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(PENDING, "standard running on 1");
    tmp.put(&format!("{PENDING}.writing"), "standard running on 2");
    tmp.put("other.writing", "foreign");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    assert!(!tmp.path(&format!("{PENDING}.writing")).exists());
    assert_eq!(
        fs::read(tmp.path(PENDING)).unwrap(),
        b"standard running on 1"
    );
    assert_eq!(fs::read(tmp.path("other.writing")).unwrap(), b"foreign");
    store
        .save(
            &Pending::new(Origin::First, false, false, "3", None),
            Choice::Set,
        )
        .unwrap();
}

use crate::records::backup::*;
use crate::records::journal::*;
use crate::records::left::*;
use crate::records::pick::*;
use crate::request::Edition;

const WHEN: &str = "2026-12-29T10:01:02+09:00";
const STAMP: &str = "20261229100102";
const COPY: &str = "state.v6-backup-20261229T010102Z.sqlite";

fn journal(copied: bool) -> Journal {
    Journal::new(
        Stamp::parse(STAMP).unwrap(),
        &[Tree::App, Tree::Runtime],
        WHEN,
        copied,
    )
    .unwrap()
}

#[test]
fn script_json_and_both_opaque_copies_match_on_disk() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put("source.ps1", SCRIPT);
    tmp.put("CodexAutoResumeSettings.exe", b"\0\xff\x10");
    tmp.put(&format!(r"{SETTINGS}\one\two"), b"\0binary");
    let result = tmp.script(
        r#"
# Use the scratch root passed to both writers, including its short spelling.
$OwnedHome=$env:TEMP
function Get-Date { '2026-12-29T10:01:02+09:00' }
function Get-StateForm {param($state,[switch]$Change) if($Change){4294967295L}else{6}}
$PickRecordName='pick'
$PickUninstallerName='kept'
$e=@()
foreach ($name in 'app','runtime'){
    $dst=Join-Path $OwnedHome $name
    $e+=@{src=$name;dst=$dst;aside=$dst+'.old-20261229100102'}
}
Write-CopyJournal "$pwd\before" $OwnedHome $e
Write-CopyJournal "$pwd\after" $OwnedHome $e -Copied
Save-PickRecord $OwnedHome '0.6.29' $true @{} '' ([ref]$null)
Move-Item pick empty
$keys=@{'state.v6-backup-20261229T010102Z.sqlite|17|3'=$true}
Save-PickRecord $OwnedHome '0.6.29' $false $keys "$pwd\source.ps1" ([ref]$null) -FromSix
$script:MigrationKept=@()
Save-MigratedFile "$pwd\CodexAutoResumeSettings.exe"
Save-AdvancedSettings
Install-KeptUninstaller "$pwd\source.ps1"
$SignInLeftName='sign-in-left.txt'
Save-SignInLeft @('removed: login autostart value') "$pwd\config"
"#,
    );
    assert_eq!(result.trim(), "True");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let bytes = |key: &str| fs::read(tmp.path(key)).unwrap();
    for (stage, name) in [(false, "before"), (true, "after")] {
        store.publish_journal(&journal(stage)).unwrap();
        assert_eq!(bytes(JOURNAL), bytes(name));
        assert_eq!(store.journal().unwrap(), Some(journal(stage)));
    }
    let empty = Pick::new("0.6.29", true, vec![], None).unwrap();
    assert_eq!(empty.bytes().unwrap(), bytes("empty"));
    let pick = Pick::new(
        "0.6.29",
        false,
        vec![Backup::new(COPY, 17, 3).unwrap()],
        Some((6, u32::MAX)),
    )
    .unwrap();
    store.publish_pick(&pick, Some(SCRIPT.as_bytes())).unwrap();
    assert_eq!(bytes(PICK), bytes("pick"));
    assert_eq!(bytes(PICK_SCRIPT), bytes("kept"));
    assert_eq!(store.pick().unwrap(), Some(pick));
    store.retire_pick().unwrap();
    assert!(store.pick().unwrap().is_none());
    assert!(!tmp.path(PICK_SCRIPT).exists());
    assert_eq!(bytes(KEPT), SCRIPT.as_bytes());
    let kept = bytes(KEPT);
    let backup = RootFile::Dashboard.backup();
    let dashboard = bytes(&backup);
    let settings = bytes(r"config\advanced.migrating\one\two");
    let note = bytes(SIGN_IN);
    for path in [KEPT, &backup, SIGN_IN] {
        fs::remove_file(tmp.path(path)).unwrap();
    }
    fs::remove_dir_all(tmp.path(SETTINGS_BACKUP)).unwrap();
    let inventory = store.inventory().unwrap();
    assert_eq!(inventory.dashboard, Some(3));
    assert_eq!(inventory.uninstaller, None);
    assert!(inventory.settings && inventory.uninstall_folder);
    store.keep_uninstaller(SCRIPT.as_bytes()).unwrap();
    assert_eq!(store.kept(false).unwrap().unwrap(), kept);
    store
        .save_original(&inventory, RootFile::Dashboard)
        .unwrap();
    store.save_original(&inventory, RootFile::Icon).unwrap();
    store.save_settings(&inventory).unwrap();
    store.note_sign_in(&["removed: login autostart value"]);
    store.note_sign_in(&["removed: other"]);
    assert_eq!(bytes(SIGN_IN), note);
    assert_eq!(bytes(&backup), dashboard);
    assert_eq!(bytes(r"config\advanced.migrating\one\two"), settings);
    assert!(store.save_settings(&inventory).is_err());
    assert!(
        store
            .save_original(&inventory, RootFile::Dashboard)
            .is_err()
    );
    assert_eq!(
        store.migration().unwrap(),
        Migration {
            dashboard: Some(3),
            settings: true,
            ..Migration::default()
        }
    );
    assert_eq!(store.previous_sign_in(), Some(true));
    tmp.put(CONFIG, "");
    store.note_edition(Edition::Advanced);
    assert_eq!(bytes(EDITION), concat!("advanced", "\r\n").as_bytes());
    assert_eq!(store.previous_edition(), Some(Edition::Advanced));
    store.forget_notes();
    assert_eq!(store.previous_sign_in(), None);
    assert_eq!(store.previous_edition(), None);
}

#[test]
fn only_explicit_false_marks_an_existing_target_partial() {
    let tmp = Scratch::new();
    let home = tmp.0.to_str().unwrap();
    let encoded = String::from_utf8(journal(false).bytes(home).unwrap()).unwrap();
    let historical = encoded.replace("    \"copied\":  false,\r\n", "");
    let old = Journal::read(historical.as_bytes(), home).unwrap();
    assert_eq!(old.copied(), None);
    assert!(old.bytes(home).is_err());
    let folder = tmp.folder();
    let recovery = |j: &Journal| j.recovery(&folder, Tree::App).unwrap();
    assert_eq!(recovery(&old), Recovery::NoAside);
    fs::create_dir(tmp.path(&old.aside(Tree::App))).unwrap();
    assert_eq!(recovery(&old), Recovery::Restore);
    fs::create_dir(tmp.path("app")).unwrap();
    assert_eq!(recovery(&old), Recovery::PreserveBoth);
    assert_eq!(recovery(&journal(true)), Recovery::PreserveBoth);
    assert_eq!(recovery(&journal(false)), Recovery::ReplacePartial);
    for bad in [
        encoded.replace("false", "null"),
        encoded.replace("false", "false,\"copied\":true"),
        encoded.replace("runtime", "app"),
        encoded.replace("app.old-", r"..\\app.old-"),
        encoded.replace(STAMP, "2026"),
        encoded.replace("\"version\":  1", "\"version\":  0"),
    ] {
        assert_eq!(Journal::read(bad.as_bytes(), home), Err(Fault::Damaged));
    }
    assert_eq!(
        Journal::read(br#"{"version":2}"#, home),
        Err(Fault::Newer(2))
    );
    assert_eq!(
        Journal::read(encoded.as_bytes(), r"D:\another"),
        Err(Fault::Damaged)
    );
}

#[test]
fn historical_picks_and_counter_wrap_preserve_intervening_writes() {
    let now = [Backup::new(COPY, 17, 3).unwrap()];
    let before = Pick::new("1", false, now.to_vec(), Some((6, 4))).unwrap();
    assert!(before.was_running("1"));
    assert!(!before.was_running("2"));
    assert!(before.candidate("1", &now, 6).unwrap().is_none());
    assert!(before.candidate("1", &now, 4).is_err());
    let changed = [Backup::new(COPY, 18, 3).unwrap()];
    assert_eq!(
        before.candidate("1", &changed, 4).unwrap(),
        Some(&changed[0])
    );
    assert_eq!(
        before.restore("1", &changed, 4, 6, 5, false),
        Ok(Restore::Eligible)
    );
    assert_eq!(
        before.restore("1", &changed, 4, 6, 5, true),
        Ok(Restore::KeepWithWarning)
    );
    assert_eq!(
        before.restore("1", &changed, 4, 6, 6, false),
        Ok(Restore::KeepWithWarning)
    );
    let old = br#"{"installed":"1","stopped":false,"before":[]}"#;
    let beta = br#"{"installed":"1","stopped":false,"before":[],"change":4294967296}"#;
    for raw in [old.as_slice(), beta] {
        let record = Pick::read(raw).unwrap();
        assert_eq!(
            record.restore("1", &now, 4, 6, 0, false),
            Ok(Restore::KeepWithWarning)
        );
        assert_eq!(Pick::read(&record.bytes().unwrap()).unwrap(), record);
        for end in 0..raw.len() {
            assert!(Pick::read(&raw[..end]).is_err());
        }
    }
    let wrap = Pick::new("1", false, vec![], Some((6, u32::MAX))).unwrap();
    assert_eq!(
        wrap.restore("1", &now, 4, 6, 0, false),
        Ok(Restore::Eligible)
    );
    assert_eq!(Pick::read(br#"{"form":7}"#), Err(Fault::Newer(7)));
}

#[test]
fn every_json_cut_loses_only_optional_trailing_whitespace() {
    let root = r"D:\it's & ours";
    let j = journal(true);
    let bytes = j.bytes(root).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains(r"it\u0027s \u0026"));
    for end in 0..bytes.len() {
        let read = Journal::read(&bytes[..end], root);
        if end + 2 >= bytes.len() {
            assert_eq!(read, Ok(j.clone()));
        } else {
            assert_eq!(read, Err(Fault::Damaged), "{end}");
        }
    }
    let pick = Pick::new(
        "0.6.30-beta",
        true,
        vec![Backup::new(COPY, 17, 3).unwrap()],
        Some((6, 17)),
    )
    .unwrap()
    .bytes()
    .unwrap();
    for end in 0..pick.len() {
        assert_eq!(Pick::read(&pick[..end]), Err(Fault::Damaged));
    }
}

#[test]
fn inventory_includes_only_recognized_names_and_original_lengths() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(CONFIG, "");
    tmp.put(RootFile::Icon.name(), [1, 2, 3, 4, 5]);
    tmp.put(&format!("config\\{COPY}"), "abc");
    tmp.put("config\\advanced.migrating.writing\\inner\\partial", "cut");
    tmp.put("config\\other.writing", "other");
    let j = journal(false);
    for tree in [Tree::App, Tree::Runtime] {
        for suffix in ["", "-new", ".sweep", "-bad"] {
            fs::create_dir(tmp.path(&format!("{}{suffix}", j.aside(tree)))).unwrap();
        }
    }
    let icon = format!("{}.old-{STAMP}", RootFile::Icon.name());
    tmp.put(&icon, "old");
    tmp.put(&format!("{icon}.sweep"), "foreign");
    fs::create_dir(tmp.path("app")).unwrap();
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    assert!(!tmp.path(r"config\advanced.migrating.writing").exists());
    assert!(tmp.path(r"config\other.writing").exists());
    let original = store.inventory().unwrap();
    assert_eq!(original.asides.len(), 7);
    assert_eq!(original.asides.iter().filter(|a| a.claimed(&j)).count(), 2);
    assert!(original.moves(j.stamp(), WHEN).is_err());
    let next = Stamp::parse("20261229100103").unwrap();
    assert_eq!(
        original.moves(next, WHEN).unwrap().unwrap().trees(),
        [Tree::App]
    );
    assert!(!original.uninstall_folder);
    store.keep_uninstaller(b"script").unwrap();
    assert_eq!(store.kept(false).unwrap().unwrap(), b"script");
    // A pick's own list has no hidden file, so a later one never takes a hidden file for its copy.
    let hidden = r"config\state.v5-backup-20991231T000000Z.sqlite";
    tmp.put(hidden, "older");
    let mark = std::process::Command::new(r"C:\Windows\System32\attrib.exe")
        .arg("+h")
        .arg(tmp.path(hidden))
        .creation_flags(0x0800_0000)
        .status();
    assert!(mark.unwrap().success());
    let copies = store.state_backups().unwrap();
    assert_eq!(copies.len(), 1);
    let key = tmp.script(&format!(
        r#"
$f=Get-Item -LiteralPath "$pwd\config\{COPY}"
$f.Name+'|'+$f.LastWriteTimeUtc.Ticks+'|'+$f.Length
"#
    ));
    assert_eq!(copies[0].key(), key.trim());
    for file in [RootFile::Dashboard, RootFile::Icon, RootFile::Uninstaller] {
        let bytes = b"an opaque original";
        for end in 0..=bytes.len() {
            tmp.put(&file.backup(), &bytes[..end]);
            let result = store.original_copy(file, bytes.len() as u64);
            assert_eq!(result.is_ok(), end == bytes.len());
        }
    }
}

#[test]
fn optional_notes_cannot_infer_a_choice_from_a_warning() {
    assert_eq!(removed(&[]), None);
    assert_eq!(removed(&["removed: other"]), Some(false));
    assert_eq!(removed(&["removed: login autostart value"]), Some(true));
    for warning in [
        "kept the login autostart value",
        "warning: Cannot read the current user's Run key",
    ] {
        assert_eq!(removed(&["removed: other", warning]), None);
    }
    for bytes in [b"on\r\n".as_slice(), b"off\r\n"] {
        for end in 0..bytes.len() {
            assert_eq!(sign_in(&bytes[..end]).is_ok(), end + 2 >= bytes.len());
        }
    }
    for bytes in [
        b"standard\r\n".as_slice(),
        concat!("advanced", "\r\n").as_bytes(),
    ] {
        for end in 0..bytes.len() {
            assert_eq!(edition(&bytes[..end]).is_ok(), end + 2 >= bytes.len());
        }
    }
}

#[test]
fn headers_and_completed_backups_match_the_script() {
    use crate::records::state::Header;
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let state = r"config\state.sqlite";
    let mut bytes = [0; 512];
    bytes[..15].copy_from_slice(b"SQLite format 3");
    bytes[16..20].copy_from_slice(&[2, 0, 1, 1]);
    bytes[24..28].copy_from_slice(&u32::MAX.to_be_bytes());
    bytes[31] = 1;
    bytes[63] = 6;
    bytes[68..72].copy_from_slice(&[67, 65, 6, 5]);
    tmp.put(state, bytes);
    for end in 0..bytes.len() {
        let result = Header::read(&bytes[..end.min(72)], end as u64, true);
        assert_eq!(result, Err(Fault::Damaged), "{end}");
    }
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let answer = tmp.script(
        r#"
Get-StateForm "$pwd\config\state.sqlite"
Get-StateForm "$pwd\config\state.sqlite" -Change
"#,
    );
    let header = Header::read(&bytes[..72], 512, true).unwrap();
    assert_eq!(
        answer,
        format!("{}\n{}\n", header.form, header.change.unwrap())
    );
    let pick = store.prepare_pick("1", false, true).unwrap();
    store.publish_pick(&pick, None).unwrap();
    let copy = format!(r"config\{COPY}");
    tmp.put(&copy, &bytes[..511]);
    let mut changed = bytes;
    changed[63] = 5;
    changed[24..28].fill(0);
    tmp.put(state, changed);
    assert_eq!(store.review_pick("2"), Ok(None));
    assert_eq!(store.review_pick("1"), Err(Fault::Damaged));
    tmp.put(&copy, bytes);
    let decision = || store.review_pick("1").unwrap().unwrap().1;
    assert_eq!(decision(), Restore::Eligible);
    tmp.put(&format!("{state}-wal"), "");
    assert_eq!(decision(), Restore::KeepWithWarning);
    changed[63] = 7;
    tmp.put(state, changed);
    assert_eq!(store.prepare_pick("1", false, false), Err(Fault::Newer(7)));
}

#[test]
fn only_the_original_directory_can_recover_a_marker() {
    use crate::records::owner::{MARK, Surviving};
    let tmp = Scratch::new();
    tmp.put(CONFIG, "legacy marker");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    assert!(store.remember_marker(Surviving::Logs).unwrap().is_none());
    let answer=tmp.script(r#"
$OwnedHome=$pwd.Path
Write-RemovalFile 'marker' 'Created by codex-auto-resume. Deleting this file makes `uninstall` skip this directory.'
"#);
    assert_eq!(answer.trim(), "True");
    store.mark_root().unwrap();
    assert_eq!(
        fs::read(tmp.path(OWNER)).unwrap(),
        fs::read(tmp.path("marker")).unwrap()
    );
    let marked = || store.remember_marker(Surviving::Config).unwrap().unwrap();
    let original = marked();
    fs::remove_file(tmp.path(CONFIG)).unwrap();
    store.restore_marker(original).unwrap();
    assert_eq!(fs::read(tmp.path(CONFIG)).unwrap(), MARK);
    let before = marked();
    fs::rename(tmp.path("config"), tmp.path("aside")).unwrap();
    fs::create_dir(tmp.path("config")).unwrap();
    assert_eq!(store.restore_marker(before), Err(Fault::Damaged));
    assert!(!tmp.path(CONFIG).exists());
}

#[test]
fn repeated_fresh_or_keep_preserves_the_exact_provisional_publication() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let answer = tmp.script(
        r#"
$OwnedHome=$PSScriptRoot
$AppDir=Join-Path $OwnedHome 'app'
$pendingPath=Join-Path $OwnedHome '.codex-auto-resume-installing'
$SkipStartup=$false
Save-PendingInstall -From first -Running $false -Version '' -Fresh
$time=[IO.File]::GetLastWriteTimeUtc($pendingPath)
Save-PendingInstall -From first -Running $false -Version '' -Fresh
$time -eq [IO.File]::GetLastWriteTimeUtc($pendingPath)
"#,
    );
    assert_eq!(answer.trim(), "True");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    let first = Pending::new(Origin::First, false, false, "", None);
    for choice in [Choice::New, Choice::Keep] {
        if choice == Choice::Keep {
            store.save(&first, choice).unwrap();
        }
        let stamp = folder.file_stamp(Path::new(PENDING)).unwrap();
        let side = fs::read(tmp.path(CHOICE)).unwrap();
        assert_eq!(Choice::read(&side, stamp.0), Some(choice));
        store.save(&first, choice).unwrap();
        assert_eq!(folder.file_stamp(Path::new(PENDING)).unwrap(), stamp);
        assert_eq!(fs::read(tmp.path(CHOICE)).unwrap(), side);
    }
}
