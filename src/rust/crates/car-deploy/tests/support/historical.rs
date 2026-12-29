//! Stable .27 and .28 share the .29/.30 move reader. Their scripts have
//! no pending, removal or pick reader. .29 prereleases first wrote a bare
//! pending line, then allowed -new. Only final .29 and later know all suffixes.
use super::*;
use crate::records::journal::*;
use crate::records::pick::*;
use crate::records::*;
use crate::request::Edition;

#[test]
fn every_published_pending_shape_matches_the_writer() {
    let tmp = Scratch::new();
    let mut wanted = Vec::new();
    let mut body = String::from(
        r#"
$OwnedHome=$PSScriptRoot
$AppDir=Join-Path $OwnedHome 'app'
$pendingPath=Join-Path $OwnedHome '.codex-auto-resume-installing'
"#,
    );
    for (origin, name) in [
        (Origin::First, "first"),
        (Origin::Returning, "first-advanced"),
        (Origin::Existing(Edition::Standard), "standard"),
        (Origin::Existing(Edition::Advanced), "advanced"),
    ] {
        for skip in [true, false] {
            for (commit, flags) in [
                (None, ""),
                (Some(Choice::New), "-Fresh -CommitChoice"),
                (Some(Choice::Keep), "-Keep -CommitChoice"),
                (Some(Choice::Set), "-CommitChoice"),
            ] {
                let version = if skip { "" } else { "0.6.27" };
                let pending = Pending::new(origin, true, skip, version, commit);
                wanted.push(String::from_utf8(pending.bytes()).unwrap());
                body.push_str(&format!(
                    r#"
$SkipStartup={dollar}{skip}
Save-PendingInstall -From {name} -Running $true -Version '{version}' {flags}
[IO.File]::ReadAllText($pendingPath)
"#,
                    dollar = "$"
                ));
            }
        }
    }
    let lines = tmp.script(&body);
    assert_eq!(lines.lines().collect::<Vec<_>>(), wanted);
    for line in lines.lines() {
        assert_eq!(
            Pending::read(line.as_bytes()).unwrap().bytes(),
            line.as_bytes()
        );
    }
}

#[test]
fn shipped_readers_accept_the_bytes_written_in_rust() {
    let tmp = Scratch::new();
    let stamp = Stamp::parse("20251230000000").unwrap();
    let root = tmp.0.to_str().unwrap();
    let mut journal = String::new();
    for copied in [false, true] {
        let j = Journal::new(stamp, &[Tree::App], "2025-12-30T00:00:00+09:00", copied).unwrap();
        journal = String::from_utf8(j.bytes(root).unwrap()).unwrap();
        tmp.put(if copied { "done" } else { "incomplete" }, &journal);
    }
    let old = journal.replace("    \"copied\":  true,\r\n", "");
    tmp.put("old", &old);
    for end in 0..old.len() {
        assert_eq!(
            Journal::read(&old.as_bytes()[..end], root).is_ok(),
            end + 2 >= old.len()
        );
    }
    tmp.put(r"app\new", "partial");
    tmp.put(r"app.old-20251230000000\original", "complete");
    let pick = Pick::new("0.6.29", false, vec![], Some((6, 1))).unwrap();
    tmp.put(PICK, pick.bytes().unwrap());
    let actual = tmp.script(
        r#"
function Warn {}
function Step {}
function Remove-OwnedItem { $script:attempts++; return $false }
foreach ($name in 'old','incomplete','done') {
    $script:attempts=0
    $held=Restore-InterruptedCopy "$pwd\$name" $pwd.Path
    "$($held.Count) $script:attempts"
}
$PickRecord='.codex-auto-resume-pick.json'
Restore-PickedState -Root $pwd.Path -Installed '0.6.29' -WasRunning
"#,
    );
    assert_eq!(actual, "1 0\n1 1\n1 0\nTrue\n");
    assert!(tmp.path(r"app.old-20251230000000\original").exists());
}

#[test]
fn interrupted_claims_and_opaque_copies_never_supply_a_verified_script() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    for end in 0..TOKEN.len() {
        tmp.put(".setup-claim", &TOKEN[..end]);
        assert_eq!(folder.take_claim().unwrap(), None);
        assert!(!tmp.path(".setup-claim").exists());
    }
    let original = b"<#\r\n    Installer\r\n#>\r\n";
    for (name, pick) in [(KEPT, false), (PICK_SCRIPT, true)] {
        for end in 0..=original.len() {
            tmp.put(name, &original[..end]);
            assert_eq!(
                store.matches_script(pick, original).unwrap(),
                end == original.len()
            );
        }
    }
    // These historical markers are presence-only. Even an empty root
    // marker does not prove a previously unmarked data folder belongs here.
    for end in 0..owner::MARK.len() {
        tmp.put(OWNER, &owner::MARK[..end]);
        store.mark_root().unwrap();
        assert_eq!(fs::read(tmp.path(OWNER)).unwrap(), &owner::MARK[..end]);
        assert!(!marked(&folder, Data::Config).unwrap());
    }
}
