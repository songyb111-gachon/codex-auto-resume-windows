#[path = "cuts.rs"]
mod cuts;
use super::*;
use crate::records::journal::{JOURNAL, Journal};
use crate::records::phase::Coordinator;
use std::os::windows::fs::OpenOptionsExt;

fn mapped(s: &Scratch, root: &str, member: &str) -> PathBuf {
    s.path(root).join(member)
}

fn settings_db(s: &Scratch) -> PathBuf {
    mapped(s, "home", records::backup::SETTINGS).join("advanced.sqlite")
}

fn extras(s: &Scratch) {
    s.put(
        "payload\\app\\more\\\u{d55c}\u{ae00} \u{e9}.txt",
        b"letters",
    );
    fs::create_dir(s.path(r"payload\app\more\empty")).unwrap();
    s.put(r"home\config\keep", b"data");
    for file in &REQUIRED[4..] {
        s.put(&format!(r"home\{file}"), b"old");
    }
    s.put(r"home\uninstall\install.ps1", b"old installer");
}

fn copy_script() -> String {
    format!(
        r#"
function Step($s) {{}}
function Get-Date($Format) {{
    if ($Format -eq 'yyyyMMddHHmmss') {{return '20260101121314'}}
    return '{WHEN}'
}}
$OwnedHome=Join-Path $pwd 'mirror'
$Payload=Join-Path $pwd 'payload'
$InstallHome=$OwnedHome
$Journal=Join-Path $OwnedHome '{JOURNAL}'
$AppDir=Join-Path $OwnedHome 'app'
$RunDir=Join-Path $OwnedHome 'runtime'
$installTag=Join-Path $OwnedHome '{}'
$pairs=@(@{{src='app';dst=$AppDir}},@{{src='runtime';dst=$RunDir}})
$rootFiles=@('{}','{}')
{}
}} catch {{ throw }}
foreach ($name in $rootFiles) {{
    Copy-Item -LiteralPath (Join-Path $Payload $name) -Destination (Join-Path $InstallHome $name) -Force
}}
"#,
        records::TAG,
        REQUIRED[4],
        REQUIRED[5],
        part(
            "$stamp = Get-Date -Format 'yyyyMMddHHmmss'\n    $plan = @()",
            "} catch {\n        Warn ('Could not replace the installation:"
        )
    )
}

fn collect(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut next = vec![root.to_owned()];
    while let Some(dir) = next.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().to_owned();
            let bytes = if path.is_dir() {
                next.push(path);
                vec![]
            } else {
                fs::read(path).unwrap()
            };
            all.push((name, bytes));
        }
    }
    all.sort();
    all
}

#[test]
fn exact_copies_match_the_script() {
    for route in ["first", "update"] {
        let s = Scratch::new();
        prepare(&s, route);
        extras(&s);
        s.script(&format!(
            "Copy-Item -LiteralPath ./home -Destination ./mirror -Recurse\n{}",
            copy_script()
        ));
        let mut case = Case::default();
        let result = case.run_install(&s, &[], false);
        assert!(result.is_ok(), "{result:?} {:?}", case.lines);
        for member in ["app", "runtime"] {
            let expected = collect(&mapped(&s, "mirror", member))
                .into_iter()
                .filter(|(name, _)| name != Path::new(records::TAG).file_name().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(collect(&mapped(&s, "home", member)), expected);
        }
        for file in &REQUIRED[4..] {
            assert_eq!(
                fs::read(mapped(&s, "home", file)).unwrap(),
                fs::read(mapped(&s, "mirror", file)).unwrap()
            );
        }
        assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
        assert_eq!(
            fs::read(mapped(&s, "home", records::KEPT)).unwrap(),
            b"this installer"
        );
        assert!(!collect(&s.path("home")).iter().any(|(path, _)| {
            let text = path.to_string_lossy();
            text.contains(".old-") || text.ends_with(".migrating") || text.ends_with(".writing")
        }));
    }
}

#[test]
fn locked_or_full_never_merges_or_launches() {
    for mode in ["locked tree", "locked root", "disk full"] {
        let s = Scratch::new();
        prepare(&s, "update");
        extras(&s);
        let lock = |name: &str| {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(mapped(&s, "home", name))
                .unwrap()
        };
        let _guard = match mode {
            "locked tree" => Some(lock(REQUIRED[1])),
            "locked root" => Some(lock(REQUIRED[4])),
            _ => None,
        };
        let mut case = Case::default();
        let _fail = crate::points::observe(move |what, _| {
            if mode == "disk full" && what == "copy" {
                Err(Unreadable::System(112))
            } else {
                Ok(())
            }
        });
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_err(), "{mode} {:?}", case.lines);
        let answer = answer.unwrap_err();
        assert_eq!(answer.code, 1);
        assert!(case.calls.is_empty());
        assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
        if mode == "disk full" {
            let journal = Journal::read(
                &fs::read(mapped(&s, "home", JOURNAL)).unwrap(),
                s.path("home").to_str().unwrap(),
            )
            .unwrap();
            assert_eq!(journal.copied(), Some(false));
            assert_eq!(answer.recovery, Some(Recovery::UndoCopy));
            assert_eq!(
                fs::read(s.path(r"home\app.old-20260101121314\bin\codex-auto-resume.exe")).unwrap(),
                b"old core"
            );
        }
    }
}

#[test]
fn a_full_disk_names_the_failed_copy_and_keeps_the_native_error() {
    for route in ["first", "update"] {
        let s = Scratch::new();
        prepare(&s, route);
        let mut case = Case::default();
        let _guard = crate::points::observe(|action, _| {
            if action == "copy" {
                return Err(Unreadable::System(112));
            }
            Ok(())
        });
        let stop = case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(stop.code, 1);
        assert_eq!(stop.recovery, Some(Recovery::UndoCopy));
        assert_eq!(
            stop.fault,
            Some(records::Fault::Unreadable(Unreadable::System(112)))
        );
        let problem = car_platform::win::reason(&std::io::Error::from_raw_os_error(112));
        let mut expected = vec![M::ReplaceError(Detail(&problem)).line().text];
        if route == "first" {
            expected.extend([M::FirstFailed, M::RetryInstaller].map(|m| m.line().text));
        }
        assert!(case.lines.ends_with(&expected), "{:?}", case.lines);
        assert!(!case.lines.contains(&M::OldIntact.line().text));
        assert!(case.calls.is_empty());
    }
}

#[test]
fn disappearance_overrides_success() {
    for (moment, expected) in [
        ("copied", Recovery::UndoCopy),
        ("setup", Recovery::UndoMigration),
        ("doctor", Recovery::FinishCommit),
    ] {
        let s = Scratch::new();
        prepare(&s, "update");
        let dll = mapped(&s, "home", DLL);
        let _hook = crate::points::observe(move |what, _| {
            if what == moment {
                fs::remove_file(&dll).unwrap();
            }
            Ok(())
        });
        let mut case = Case::default();
        let stopped = case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(
            stopped.recovery,
            Some(expected),
            "{moment} {:?}",
            case.lines
        );
        let record = Coordinator::read(&fs::read(mapped(&s, "home", PHASE)).unwrap()).unwrap();
        assert_eq!(record.progress.result.is_some(), moment == "doctor");
        if moment != "doctor" {
            assert!(s.path(r"home\app.old-20260101121314").exists());
            assert!(!case.lines.contains(&M::Registered.line().text));
        }
        if moment == "copied" {
            assert!(case.calls.is_empty());
            assert!(
                case.lines.contains(
                    &M::Incomplete(
                        crate::output::Name("car_core.dll"),
                        Detail("it was copied into place")
                    )
                    .line()
                    .text
                )
            );
        }
    }
}

#[test]
fn setup_refused_before_start_and_an_answered_failure_are_distinct() {
    for refused in [None, Some(5)] {
        let s = Scratch::new();
        prepare(&s, "first");
        let mut case = Case {
            refused,
            setup: 1,
            ..Case::default()
        };
        let stop = case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(stop.code, 1);
        assert_eq!(
            case.lines.contains(&M::AlreadyReplaced.line().text),
            refused.is_some()
        );
        assert!(case.lines.contains(&M::SetupFailed.line().text));
        let c = Coordinator::read(&fs::read(mapped(&s, "home", PHASE)).unwrap()).unwrap();
        assert_eq!(c.progress.child.is_none(), refused.is_some());
        assert!(s.path(&format!(r"home\{}", records::TAG)).exists());
    }
}

/// Everything is in place and set up, and the program no longer starts: never told as an installation that is running, and
/// the next run checks it again.
#[test]
fn a_health_check_that_does_not_start_is_never_a_success() {
    for origin in ["first", "update"] {
        let s = Scratch::new();
        prepare(&s, origin);
        extras(&s);
        let mut case = Case {
            problem: "program gone",
            ..Case::default()
        };
        let stop = case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(stop.code, 1);
        for said in [M::DoctorWarning, M::NoLongerStarts, M::Problems] {
            assert!(case.lines.contains(&said.line().text), "{:?}", case.lines);
        }
        assert_eq!(case.lines.last(), Some(&M::Problems.line().text));
        let mut case = Case {
            recover: true,
            running: 1,
            ..Case::default()
        };
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
        assert!(!case.lines.contains(&M::NoLongerStarts.line().text));
    }
}

#[test]
fn a_read_only_dashboard_handle_can_allow_a_rename() {
    let s = Scratch::new();
    prepare(&s, "update");
    extras(&s);
    let path = mapped(&s, "home", REQUIRED[4]);
    let mut old = fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 4)
        .open(&path)
        .unwrap();
    let mut case = Case::default();
    let answer = case.run_install(&s, &[], false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    assert_eq!(fs::read(path).unwrap(), b"content");
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut old, &mut bytes).unwrap();
    assert_eq!(bytes, b"old");
}

#[test]
fn retained_disabled_start_survives_a_removal_note() {
    let s = Scratch::new();
    prepare(&s, "first");
    s.put(
        &format!(r"home\{REMOVING}"),
        b"An uninstall of Codex Auto Resume is under way here.\r\n",
    );
    s.put(r"home\config\sign-in-left.txt", b"off");
    s.put(r"home\config\state.sqlite", b"state");
    let mut case = Case::default();
    case.run_install(&s, &[], false).unwrap();
    assert!(matches!(
        case.calls[0],
        Role::Setup {
            skip_startup: true,
            ..
        }
    ));
    assert!(case.lines.contains(&M::SignInOff.line().text));
    assert!(!mapped(&s, "home", REMOVING).exists());
}

/// The note says that what is here may go. While it cannot be taken away nothing is installed beside it.
#[test]
fn a_removal_note_that_stays_stops_the_installation() {
    let s = Scratch::new();
    prepare(&s, "first");
    s.put(&format!(r"home\{REMOVING}"), "unfinished");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(s.path(&format!(r"home\{REMOVING}")))
        .unwrap();
    let mut case = Case::default();
    assert!(case.run_install(&s, &[], false).is_err());
    assert!(case.calls.is_empty() && !mapped(&s, "home", "app").exists());
    drop(held);
}

/// A removal that stopped half way left its note. Data that is still there goes on as it was, unless the answer about the
/// start at sign-in stands for it; without data it is a new installation.
#[test]
fn a_home_left_by_a_half_done_removal_is_set_up_by_what_is_still_there() {
    const KEPT: &[u8] = b"An uninstall of Codex Auto Resume is under way here.\r\n";
    for (note, data, sign_in, kept) in [
        (&b"purge\r\n"[..], true, None, true),
        (b"purge\r\n", false, None, false),
        (KEPT, true, Some("on"), false),
        (KEPT, true, None, true),
        (KEPT, false, None, false),
    ] {
        let s = Scratch::new();
        prepare(&s, "first");
        s.put(&format!(r"home\{REMOVING}"), note);
        if data {
            s.put(r"home\config\state.sqlite", b"state");
        }
        if let Some(on) = sign_in {
            s.put(r"home\config\sign-in-left.txt", on);
        }
        let mut case = Case::default();
        case.run_install(&s, &[], false).unwrap();
        assert!(
            matches!(case.calls[0], Role::Setup { keep, skip_startup: false, .. } if keep == kept),
            "{data} {sign_in:?} {:?}",
            case.calls
        );
        assert!(!mapped(&s, "home", REMOVING).exists());
    }
}

/// The copy is not whole without the programs that start the core and the ones older versions start.
#[test]
fn a_copy_that_lacks_a_program_of_the_payload_is_never_set_up() {
    for name in &REQUIRED[..3] {
        let s = Scratch::new();
        prepare(&s, "update");
        let lost = mapped(&s, "home", name);
        let _hook = crate::points::observe(move |what, _| {
            if what == "copied" {
                fs::remove_file(&lost).unwrap();
            }
            Ok(())
        });
        let mut case = Case::default();
        let stopped = case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(stopped.recovery, Some(Recovery::UndoCopy), "{name}");
        assert!(case.calls.is_empty(), "{name} {:?}", case.calls);
    }
}

#[test]
fn sweep_leaves_lookalikes_and_keeps_the_only_whole_tree() {
    for complete in [false, true] {
        let s = Scratch::new();
        prepare(&s, "update");
        let stale = r"home\app.old-20250101121314\previous";
        if complete {
            for name in REQUIRED.iter().chain(WATCHER.iter()) {
                s.put(&format!(r"home\{name}"), b"installed");
            }
        }
        s.put(stale, b"prior");
        s.put(r"home\app.old-mine\mine", b"foreign");
        s.put(r"home\runtimes\legacy", b"old");
        let mut case = Case::default();
        case.run_install(&s, &[], false).unwrap();
        assert_eq!(s.path(stale).exists(), !complete);
        assert_eq!(
            fs::read(s.path(r"home\app.old-mine\mine")).unwrap(),
            b"foreign"
        );
        assert!(!s.path(r"home\runtimes").exists());
        assert!(case.lines.contains(&M::RuntimesRemoved.line().text));
    }
}
