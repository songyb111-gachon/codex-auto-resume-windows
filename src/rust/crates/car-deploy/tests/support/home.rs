#[path = "checkpoint.rs"]
mod checkpoint;
#[path = "codex.rs"]
mod codex;
#[path = "discovery.rs"]
mod discovery;
#[path = "forward.rs"]
mod forward;
#[path = "historical.rs"]
mod historical;
#[path = "inspection.rs"]
mod inspection;
#[path = "order.rs"]
mod order;
#[path = "publication.rs"]
mod publication;
#[path = "purge.rs"]
mod purge;
#[path = "removal.rs"]
mod removal;
#[path = "review.rs"]
mod review;
use super::*;
use crate::transaction::Installer;
use car_platform::deployment::Folder;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{fs, os::windows::process::CommandExt, path::PathBuf, process::Command};

/// The last script that installed by itself: what this installation is held to.
const SCRIPT: &str = include_str!("../../../../../../tests/data/last_script_installer.ps1");
/// The one an archive and an installation carry now.
const SHIPPED: &str = include_str!("../../../../../setup/rust/install.ps1");
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            car_platform::setup::temp().join(format!("car-deploy-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn put(&self, name: &str, bytes: impl AsRef<[u8]>) {
        let file = self.path(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    fn folder(&self) -> Folder {
        Folder::open(&self.0).unwrap()
    }
    fn lock(&self) -> Installer {
        Installer::scratch(&format!(
            r"Local\car-deploy-test-{}",
            self.0.file_name().unwrap().to_str().unwrap()
        ))
    }
    fn script(&self, body: &str) -> String {
        let mut source = String::from("$ErrorActionPreference='Stop'\n");
        for name in [
            "Resolve-Canonical",
            "Test-PathInside",
            "Test-InstallationLocation",
            "Test-OrdinaryFile",
            "Get-SetupClaim",
            "Test-InstalledHere",
            "Get-NotOurs",
            "Save-PendingInstall",
            "Get-PendingInstall",
            "Set-InstallTag",
            "Test-OwedStart",
            "Write-RemovalFile",
            "Get-PayloadTree",
            "Get-MissingWatcherFile",
            "Write-CopyJournal",
            "Test-FileFree",
            "Get-StateForm",
            "Restore-InterruptedCopy",
            "Restore-PickedState",
            "Save-MigratedFile",
            "Save-AdvancedSettings",
            "Install-KeptUninstaller",
            "Save-SignInLeft",
            "Get-SignInLeft",
            "Get-InstalledPluginSource",
            "Get-MarketplaceRoot",
            "Write-PluginNotUpdated",
            "Progress",
            "Invoke-Codex",
            "Quote-Argument",
            "Get-KeepStateSetup",
            "Start-StoppedWatcher",
            "Get-UpdateEventName",
            "Test-DashboardAnswered",
            "Test-DashboardUnsaved",
            "Close-OwnedDashboard",
            "Open-ClosedDashboard",
            "Get-OwnedMcpProcess",
            "Get-OwnedDashboardProcess",
            "Get-OwnedWatcherProcess",
            "Get-InstallationHolder",
            "Get-UninstallBlocker",
        ] {
            let start = SCRIPT.find(&format!("function {name} {{")).unwrap();
            let end = SCRIPT[start..].find("\n}").unwrap();
            source.push_str(&SCRIPT[start..start + end + 2]);
            source.push('\n');
        }
        source.push_str("$RemovalNote='.codex-auto-resume-removing'\n");
        let bootstrap = include_str!("../../../../../../scripts/bootstrap.ps1");
        let start = bootstrap.find("function Save-PickRecord {").unwrap();
        let end = bootstrap[start..].find("\n}").unwrap();
        source.push_str(&bootstrap[start..start + end + 2]);
        source.push('\n');
        source.push_str(body);
        self.put("compare.ps1", source);
        let exe = car_platform::setup::system_directory()
            .unwrap()
            .join(r"WindowsPowerShell\v1.0\powershell.exe");
        let mut cmd = Command::new(exe);
        for key in [
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "TEMP",
            "TMP",
            "CODEX_HOME",
        ] {
            cmd.env(key, &self.0);
        }
        let reply = cmd
            .creation_flags(0x08000000)
            .current_dir(&self.0)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(self.path("compare.ps1"))
            .output()
            .unwrap();
        assert!(
            reply.status.success(),
            "{}",
            String::from_utf8_lossy(&reply.stderr)
        );
        String::from_utf8(reply.stdout)
            .unwrap()
            .replace("\r\n", "\n")
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn ownership_functions_on_the_same_homes() {
    let tmp = Scratch::new();
    let mut expected = String::new();
    for (i, leaf) in [
        "other",
        "app\\foreign",
        "runtime\\bin\\other",
        "app.old-1\\x",
        "uninstall\\other",
        r"config\settings.json",
        r"config\.owned-by-codex-auto-resume",
        "runtime.json",
        OWNER,
        ".codex-auto-resume-installing",
        REMOVING,
        r"uninstall\install.ps1",
        r"uninstall\install.ps1.writing",
        r"runtimes\other",
    ]
    .iter()
    .enumerate()
    {
        let name = format!("case{i}");
        tmp.put(&format!(r"{name}\{leaf}"), "data");
        let folder = Folder::open(&tmp.path(&name)).unwrap();
        let allowed = location(folder.path(), Some(&folder), [Some(&tmp.0), None, None]).unwrap();
        expected.push_str(&format!(
            "{name} {allowed} {} {}\n",
            installed(&folder).unwrap(),
            free_to_replace(&folder).unwrap()
        ));
    }
    let said = tmp.script(
        r#"
foreach ($i in 0..13) {
    $name = "case$i"
    $root = Join-Path $PSScriptRoot $name
    $ok = Test-InstallationLocation $root
    $installed = Test-InstalledHere $root
    $free = @(Get-NotOurs $root).Count -eq 0
    Write-Output "$name $ok $installed $free"
}
"#,
    );
    assert_eq!(said.to_ascii_lowercase(), expected);
}

#[test]
fn claimed_is_not_permission_to_move_an_unclaimed_tree() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(r"app\person.txt", "keep");
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let home = tmp.folder();
    let core = || Authority::Core(tmp.0.to_str().unwrap());
    assert!(!installed(&home).unwrap());
    assert!(matches!(
        locked.verify(&home, core()),
        Err(Unreadable::Denied)
    ));
    assert!(locked.verify(&home, Authority::InterruptedRemoval).is_err());
    fs::remove_file(tmp.path(r"app\person.txt")).unwrap();
    let proof = locked.verify(&home, core()).unwrap();
    assert!(!marked(&home, Data::Config).unwrap());
    assert!(!proof.protect_moved(&home, &tmp.0).unwrap());
    let other = Scratch::new();
    assert!(proof.check(&other.folder()).is_err());
    assert!(
        locked
            .verify(&home, Authority::Core(other.0.to_str().unwrap()))
            .is_err()
    );
    tmp.put(REMOVING, "purge\r\n");
    assert!(locked.verify(&home, Authority::InterruptedRemoval).is_ok());
    tmp.put(
        r"uninstall\install.ps1",
        "<#\n    Installer for codex-auto-resume-windows.\n",
    );
    assert!(free_to_replace(&home).unwrap());
    for script in [SCRIPT, SHIPPED] {
        tmp.put(r"uninstall\install.ps1", script);
        assert!(free_to_replace(&home).unwrap());
    }
    tmp.put(
        r"uninstall\install.ps1",
        "<#\n    Installer for someone else.\n",
    );
    assert!(!free_to_replace(&home).unwrap());
}

/// The copy of the script a cut left behind is nobody's. A script of that name that ends before it says whose it is, is
/// somebody's.
#[test]
fn a_script_whose_writing_was_cut_is_told_from_one_that_is_kept() {
    for bytes in [&b""[..], b"<#\r\n    Instal"] {
        let tmp = Scratch::new();
        tmp.put(r"uninstall\install.ps1.writing", bytes);
        assert!(free_to_replace(&tmp.folder()).unwrap());
        tmp.put(r"uninstall\install.ps1", bytes);
        assert!(!free_to_replace(&tmp.folder()).unwrap());
    }
}

#[test]
fn token_is_spent_before_testing_either_answer() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    tmp.put(r"app\bin\codex-auto-resume.exe", "");
    let core = tmp.path(r"app\bin\codex-auto-resume.exe");
    let reply = format!(
        "answers: home, core, token\n{}\n{}\n{TOKEN}",
        tmp.0.display(),
        core.display()
    );
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let folder = tmp.folder();
    for wrong in [
        reply.replace("codex-auto-resume.exe", "other.exe"),
        reply.replace(TOKEN, "bad"),
        reply.replace(TOKEN, &TOKEN.to_uppercase()),
        reply.replace("\n", &format!("\n{}x", tmp.0.display())),
        reply.replace(&core.display().to_string(), ""),
        reply.replace(&format!("\n{}\n", tmp.0.display()), "\n\n"),
        "answers: home, core, token\n\n\n".to_owned(),
    ] {
        tmp.put(".setup-claim", TOKEN);
        assert!(locked.answer(&folder, &folder, &wrong).unwrap().is_none());
        assert!(!tmp.path(".setup-claim").exists());
    }
    for bytes in ["", "too short", TOKEN] {
        tmp.put(".setup-claim", bytes);
        let claim = locked.answer(&folder, &folder, &reply).unwrap();
        assert_eq!(claim.is_some(), bytes == TOKEN);
        if let Some(token) = claim {
            assert!(locked.verify(&folder, Authority::Answer(token)).is_ok());
        }
        assert!(!tmp.path(".setup-claim").exists());
        assert!(locked.answer(&folder, &folder, &reply).unwrap().is_none());
    }
    // What cannot be taken away is no answer, and no reason to stop.
    tmp.put(".setup-claim", TOKEN);
    let held = fs::File::open(tmp.path(".setup-claim")).unwrap();
    assert!(locked.answer(&folder, &folder, &reply).unwrap().is_none());
    drop(held);
    fs::remove_file(tmp.path(".setup-claim")).unwrap();
    fs::create_dir(tmp.path(".setup-claim")).unwrap();
    assert!(locked.answer(&folder, &folder, &reply).unwrap().is_none());
    fs::remove_dir(tmp.path(".setup-claim")).unwrap();
    let actual = tmp.script(
        r#"
$core=Join-Path $PSScriptRoot 'app\bin\codex-auto-resume.exe'
$file=Join-Path $PSScriptRoot '.setup-claim'
$t='0123456789abcdef0123456789abcdef'
foreach ($word in 'wrong',$t) {
    [IO.File]::WriteAllText($file,$t)
    [bool](Get-SetupClaim $PSScriptRoot $core $word $PSScriptRoot $core)
    Test-Path -LiteralPath $file
}
"#,
    );
    assert_eq!(actual, "False\nFalse\nTrue\nFalse\n");
}

#[test]
fn relocated_acl_keeps_three_inheritable_grants() {
    let tmp = Scratch::new();
    let profile = Scratch::new();
    tmp.put(OWNER, "");
    let home = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&home, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    assert!(proof.protect_moved(&home, &profile.0).unwrap());
    assert_eq!(
        tmp.script(
            r#"
$acl=Get-Acl -LiteralPath $PSScriptRoot
$sid=[Security.Principal.SecurityIdentifier]
$rules=$acl.GetAccessRules($true,$true,$sid)
$expected=@([Security.Principal.WindowsIdentity]::GetCurrent().User.Value,'S-1-5-18','S-1-5-32-544')
if (!$acl.AreAccessRulesProtected -or $rules.Count -ne 3) { throw 'not protected' }
foreach($rule in $rules){
    if ($rule.IdentityReference.Value -notin $expected -or $rule.IsInherited -or
        $rule.AccessControlType -ne 'Allow' -or $rule.FileSystemRights -ne 'FullControl' -or
        [int]$rule.InheritanceFlags -ne 3) { throw 'wrong grant' }
}
'protected'
"#
        ),
        "protected\n"
    );
}

#[test]
fn a_profile_home_keeps_its_inherited_permissions() {
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    let home = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&home, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    assert_eq!(
        proof.protect_moved(&home, tmp.0.parent().unwrap()),
        Ok(false)
    );
}

#[test]
fn containment_and_payload() {
    let tmp = Scratch::new();
    let folder = tmp.folder();
    let data = tmp.path("AppData");
    assert!(!location(&data.join("child"), None, [Some(&data), None, None]).unwrap());
    assert!(location(&tmp.path("AppData2"), None, [Some(&data), None, None]).unwrap());
    for path in [
        "",
        r"..\outside",
        r"config\..\outside",
        "app.",
        "app:stream",
        "CON",
        r"C:\other",
    ] {
        assert!(folder.inspect(Path::new(path)).is_err(), "{path}");
    }
    for f in [
        r"app\bin\codex-auto-resume.exe",
        r"runtime\python.exe",
        r"runtime\pythonw.exe",
        r"app\scripts\plugin_setup.py",
        "CodexAutoResumeSettings.exe",
        "codex-auto-resume.ico",
        r"app\bin\CodexAutoResume.exe",
        r"app\bin\car_core.dll",
    ] {
        assert!(!payload(&folder).unwrap());
        tmp.put(f, "x");
    }
    assert!(payload(&folder).unwrap());
    tmp.put(r"app\bin\car_core.dll", "");
    assert!(!payload(&folder).unwrap());
}

#[test]
fn junctions_never_authorize_the_target() {
    let target = Scratch::new();
    let tmp = Scratch::new();
    target.put(OWNER, "keep");
    let folder = tmp.folder();
    let cmd = car_platform::setup::system_cmd().unwrap();
    let result = Command::new(cmd)
        .creation_flags(0x08000000)
        .current_dir(&tmp.0)
        .args(["/d", "/c", "mklink", "/J", "config"])
        .arg(&target.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(Folder::open(&tmp.path("config")).is_err());
    assert!(marked(&folder, Data::Config).is_err());
    assert!(folder.publish(Path::new(CONFIG), b"wrong", true).is_err());
    assert_eq!(fs::read(target.path(OWNER)).unwrap(), b"keep");
}

#[test]
fn every_ascii_record_cut() {
    use crate::records::*;
    for origin in [
        Origin::First,
        Origin::Returning,
        Origin::Existing(crate::request::Edition::Standard),
        Origin::Existing(crate::request::Edition::Advanced),
    ] {
        for commit in [
            None,
            Some(Choice::Set),
            Some(Choice::New),
            Some(Choice::Keep),
        ] {
            for skip in [true, false] {
                let p = Pending::new(origin, true, skip, "1.0+rc-2", commit);
                let bytes = p.bytes();
                assert_eq!(Pending::read(&bytes), Ok(p.clone()));
                for i in 0..bytes.len() {
                    let cut = Pending::read(&bytes[..i]);
                    if i < bytes.len() - p.version().len() {
                        assert_eq!(cut, Err(Fault::Damaged));
                    } else {
                        assert_eq!(cut.unwrap().bytes(), bytes[..i]);
                    }
                }
            }
        }
    }
    for choice in [Choice::Set, Choice::New, Choice::Keep] {
        let bytes = choice.bytes(123456789);
        assert_eq!(Choice::read(&bytes, 123456789), Some(choice));
        assert_eq!(Choice::read(&bytes, 123456788), None);
        for i in 0..bytes.len() {
            assert_eq!(Choice::read(&bytes[..i], 123456789), None);
        }
    }
    for bytes in [
        b"purge\r\n".as_slice(),
        b"An uninstall of Codex Auto Resume is under way here.\r\n",
    ] {
        assert!(removal(bytes).is_ok());
        for i in 0..bytes.len() {
            let cut = &bytes[..i];
            assert_eq!(published_removal(cut), Err(Fault::Damaged));
            let read = if cut == b"purge" || cut == b"purge\r" {
                Ok(crate::request::Removal::Purge)
            } else {
                Err(Fault::Damaged)
            };
            assert_eq!(removal(cut), read);
        }
    }
    for bad in [
        "first stopped ON ",
        "First running off ",
        "first stopped-keep on 1\n",
    ] {
        assert_eq!(Pending::read(bad.as_bytes()), Err(Fault::Damaged));
    }
}

#[test]
fn records_match_script_bytes_and_time_bound_choices() {
    use crate::records::*;
    use crate::request::Removal;
    let tmp = Scratch::new();
    tmp.put(OWNER, "");
    fs::create_dir(tmp.path("app")).unwrap();
    let text = tmp.script(
        r#"
$OwnedHome=$PSScriptRoot
$AppDir=Join-Path $OwnedHome 'app'
$pendingPath=Join-Path $OwnedHome '.codex-auto-resume-installing'
$installTag=Join-Path $AppDir '.codex-auto-resume-installing'
$SkipStartup=$true
Save-PendingInstall -From first -Running $false -Version '1.2' -Fresh
[IO.File]::ReadAllText($pendingPath)
[IO.File]::ReadAllText($pendingPath+'.choice')
[IO.File]::GetLastWriteTimeUtc($pendingPath).ToFileTimeUtc()
Save-PendingInstall -From first-advanced -Running $true -Version '' -Fresh -CommitChoice
[IO.File]::ReadAllText($pendingPath)
$null=Write-RemovalFile $RemovalNote 'An uninstall of Codex Auto Resume is under way here.'
"#,
    );
    let mut lines = text.lines();
    let first = Pending::new(Origin::First, false, true, "1.2", None);
    let next = Pending::new(Origin::Returning, true, true, "", Some(Choice::New));
    assert_eq!(first.bytes(), lines.next().unwrap().as_bytes());
    let choice = lines.next().unwrap().as_bytes();
    let stamp = lines.next().unwrap().parse().unwrap();
    assert_eq!(choice, Choice::New.bytes(stamp));
    assert_eq!(next.bytes(), lines.next().unwrap().as_bytes());
    let script_tag = fs::read(tmp.path(TAG)).unwrap();
    let script_note = fs::read(tmp.path(REMOVING)).unwrap();
    assert!(script_tag.is_empty());
    for path in [TAG, REMOVING] {
        fs::remove_file(tmp.path(path)).unwrap();
    }
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let store = Store::new(&proof, &folder).unwrap();
    store.save(&first, Choice::New).unwrap();
    assert_eq!(fs::read(tmp.path(TAG)).unwrap(), script_tag);
    assert_eq!(
        pending(&folder, ""),
        Ok(State::Interrupted(first.clone(), Some(Choice::New)))
    );
    store.save(&next, Choice::Set).unwrap();
    assert!(
        !tmp.path(CHOICE).exists(),
        "commit retires the provisional choice"
    );
    assert_eq!(fs::read(tmp.path(PENDING)).unwrap(), next.bytes());
    store.removing(Removal::Keep).unwrap();
    assert_eq!(fs::read(tmp.path(REMOVING)).unwrap(), script_note);
    store.removing(Removal::Purge).unwrap();
    store.removing(Removal::Keep).unwrap();
    assert_eq!(fs::read(tmp.path(REMOVING)).unwrap(), b"purge\r\n");
    tmp.put(&format!("{CHOICE}.writing"), "held");
    store.save(&first, Choice::Set).unwrap();
    let temporary = format!("{PENDING}.writing");
    tmp.put(&temporary, "held");
    let held = review::hold(&tmp, &temporary);
    assert!(store.save(&next, Choice::Set).is_err());
    drop(held);
    assert_eq!(fs::read(tmp.path(PENDING)).unwrap(), first.bytes());
    tmp.put(TAG, "bad");
    tmp.put(r"app\.codex-plugin\plugin.json", "{}");
    assert_eq!(
        pending(&folder, "1"),
        Ok(State::Interrupted(first, Some(Choice::Set)))
    );
    fs::remove_file(tmp.path(TAG)).unwrap();
    fs::create_dir(tmp.path(TAG)).unwrap();
    assert_eq!(pending(&folder, "1"), Err(Fault::Damaged));
    fs::remove_dir(tmp.path(TAG)).unwrap();
    tmp.put(PENDING, "standard running on 1");
    assert_eq!(pending(&folder, "1"), Ok(State::OwedStart));
    assert_eq!(pending(&folder, "2"), Ok(State::Clear));
    tmp.put(TAG, "");
    assert!(store.complete(true).unwrap());
    assert_eq!(pending(&folder, "1"), Ok(State::OwedStart));
    assert!(store.complete(false).unwrap());
    assert!(!tmp.path(PENDING).exists());
}
