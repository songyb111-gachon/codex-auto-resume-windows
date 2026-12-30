//! Exit at the same line inside the actual move/copy block. Compare the
//! published records, complete and partial trees, and root backups.
use super::*;

fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = collect(root);
    files.retain(|(name, _)| name != Path::new(PHASE));
    for (name, bytes) in &mut files {
        if name == Path::new(records::CHOICE) {
            use std::os::windows::fs::MetadataExt;
            // Validate each time binding before comparing across scratch volumes.
            let stamp = root
                .join(records::PENDING)
                .metadata()
                .unwrap()
                .last_write_time();
            let new = crate::records::Choice::New;
            assert_eq!(*bytes, new.bytes(stamp));
            *bytes = new.bytes(0);
        }
        if name == Path::new(JOURNAL) {
            let journal = Journal::read(bytes, root.to_str().unwrap()).unwrap();
            *bytes = journal.bytes(r"C:\home").unwrap();
        }
    }
    files
}

const PROVISIONAL: &str = "Save-PendingInstall -From first -Running $false -Version '' -Fresh";
const COMMITTED: &str =
    "Save-PendingInstall -From first -Running $false -Version '' -Fresh -CommitChoice";

fn command(step: &str, index: usize, fresh: bool) -> Option<String> {
    let (what, name) = step.split_once(':').unwrap();
    let (anchor, guard) = match (what, name) {
        ("published", JOURNAL) if index == 0 => (
            "Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan }",
            "$true".to_owned(),
        ),
        ("published", JOURNAL) => (
            "Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan -Copied }",
            "$true".to_owned(),
        ),
        ("moved", "app" | "runtime") => (
            "Move-Item -LiteralPath $pair.dst -Destination $aside -ErrorAction Stop",
            format!("$pair.src -eq '{name}'"),
        ),
        ("folder", "app" | "runtime") => (
            "New-Item -ItemType Directory -Force -Path $pair.dst | Out-Null",
            format!("$pair.src -eq '{name}'"),
        ),
        ("published", records::CHOICE) if fresh => (PROVISIONAL, "$true".to_owned()),
        ("retired", records::CHOICE) if fresh => (COMMITTED, "$true".to_owned()),
        ("directory", _) => (
            "New-Item -ItemType Directory -Force -Path $payloadItem.To | Out-Null",
            format!("(++$script:folders) -eq {}", index + 1),
        ),
        ("published", records::TAG) if index == usize::from(!fresh) => (
            "if ($pair.src -eq 'app') { Set-InstallTag }",
            "$pair.src -eq 'app'".to_owned(),
        ),
        ("file", _) => ("$copied++", format!("$copied -eq {}", index + 1)),
        ("replaced", _) => (
            "Copy-Item -LiteralPath (Join-Path $Payload $name) -Destination (Join-Path $InstallHome $name) -Force",
            format!("$name -eq '{name}'"),
        ),
        ("published", path) if path.ends_with(".migrating") => (
            "Save-MigratedFile (Join-Path $OwnedHome $name)",
            format!("$name -eq '{}'", path.strip_suffix(".migrating").unwrap()),
        ),
        ("published", records::KEPT) => (
            "$null=Install-KeptUninstaller -Source (Join-Path $pwd 'new.ps1')",
            "$true".to_owned(),
        ),
        _ => return None,
    };
    let pending = if fresh {
        format!("$SkipStartup=$false\n{PROVISIONAL}\n{COMMITTED}")
    } else {
        "$SkipStartup=$true\nSave-PendingInstall -From advanced -Running $true -Version '1.1.0' -CommitChoice".to_owned()
    };
    let body = copy_script()
        .replace(
            "$stamp = Get-Date",
            r#"
$script:MigrationKept=@()
$script:MigrationAdded=@()
$script:folders=0
$pendingPath=Join-Path $OwnedHome '.codex-auto-resume-installing'
PENDING_CALLS
$stamp = Get-Date"#,
        )
        .replace("PENDING_CALLS", &pending)
        .replace(
            "foreach ($name in $rootFiles) {",
            r#"
foreach ($name in $rootFiles) {
    Save-MigratedFile (Join-Path $OwnedHome $name)"#,
        );
    let body = format!(
        r#"{body}
$name='uninstall\install.ps1'
Save-MigratedFile (Join-Path $OwnedHome $name)
$null=Install-KeptUninstaller -Source (Join-Path $pwd 'new.ps1')
throw 'cut was not reached'
"#
    );
    assert!(body.contains(anchor), "{anchor}");
    // The two root files and the kept uninstaller have separate calls
    // to Save-MigratedFile. Only the call with the matching name exits.
    let cut = format!("{anchor}; if ({guard}) {{ [Environment]::Exit(0) }}");
    Some(if name.ends_with(".migrating") {
        body.replace(anchor, &cut)
    } else {
        body.replacen(anchor, &cut, 1)
    })
}

pub(super) fn compare(s: &Scratch, earlier: &[String], step: &str) {
    if !step.starts_with("directory:") {
        compare_cut(s, false, earlier, step);
    }
}

fn compare_cut(s: &Scratch, fresh: bool, earlier: &[String], step: &str) -> bool {
    let index = earlier
        .iter()
        .filter(|e| {
            if step.starts_with("directory:") {
                e.starts_with("directory:")
            } else if step.starts_with("file:") {
                e.starts_with("file:")
            } else {
                e.as_str() == step
            }
        })
        .count();
    let Some(body) = command(step, index, fresh) else {
        return false;
    };
    let other = seed(fresh);
    fs::rename(other.path("home"), other.path("mirror")).unwrap();
    if fresh {
        other.put(&format!(r"mirror\{OWNER}"), records::owner::MARK);
    } else {
        fs::remove_file(other.path(r"mirror\.setup-claim")).unwrap();
    }
    other.put("new.ps1", b"this installer");
    eprintln!("comparing {step}");
    other.script(&body);
    let actual = snapshot(&s.path("home"));
    let expected = snapshot(&other.path("mirror"));
    assert_eq!(
        actual.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        expected.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "{step}"
    );
    for ((name, got), (_, want)) in actual.iter().zip(expected.iter()) {
        assert_eq!(got, want, "{step} {name:?}");
    }
    true
}

// The supervisor kills the worker separately. At the same boundaries compare
// the original script with the paused worker, including empty directories.
#[test]
fn first_install_and_directory_script_cuts() {
    for fresh in [true, false] {
        let s = Rc::new(seed(fresh));
        let worker = Rc::clone(&s);
        let events = trace(fresh);
        let checked = Rc::new(Cell::new(0));
        let count = Rc::clone(&checked);
        let mut i = 0;
        let guard = crate::points::observe(move |action, name| {
            let step = format!("{action}:{name}");
            assert_eq!(step, events[i]);
            if (fresh || action == "directory") && compare_cut(&worker, fresh, &events[..i], &step)
            {
                count.set(count.get() + 1);
            }
            i += 1;
            Ok(())
        });
        scenario(fresh)
            .run_install(&s, flags(fresh), false)
            .unwrap();
        drop(guard);
        eprintln!("fresh={fresh} compared {} script cuts", checked.get());
        assert!(checked.get() >= if fresh { 20 } else { 5 });
    }
}
