#[path = "replacement.rs"]
mod replacement;
#[path = "uninstall.rs"]
mod uninstall;
use super::*;
use crate::event::{Engine, EngineRole as Role, EngineSource, Event, Identity, Output};
use crate::forward::*;
use crate::output::{Detail, Message as M, Stream};
use crate::plan::{Checkpoint, INSTALL, Phase};
use crate::plugin::{
    Core, Engines,
    transport::{Call, Transport},
};
use crate::records::{self, Records, journal::Stamp, phase::PHASE};
use crate::request::{Answers, Edition, Origin};
use crate::windows::{self, Search};
use car_machine::json::{Value, from_str};
use car_platform::{deployment::Program, kernel::PackageRecord, spawn::Spawn};
use std::time::Duration;

/// While this file is there a watcher runs, until it is asked to stop.
const WATCHING: &str = "watching";
const WHEN: &str = "2026-01-01T12:13:14+09:00";
const DLL: &str = r"app\bin\car_core.dll";
const MANIFEST: &str = records::MANIFEST;
const NEW: &[u8] = br#"{"version":"1.2.0"}"#;
const OLD: &[u8] = br#"{"version":"1.1.0"}"#;

use std::cell::Cell;
#[path = "limits.rs"]
mod limits;
struct Desk(
    PathBuf,
    Cell<bool>,
    Cell<bool>,
    Cell<Duration>,
    Cell<usize>,
    &'static str,
);
impl windows::Catalog for Desk {
    fn programs(&self) -> Answer<Vec<Program>> {
        let n = self.4.get();
        self.4.set(n + 1);
        if (self.5 == "stop" && n == 1) || (self.5 == "unknown" && n >= 1) {
            return Err(Unreadable::Changed);
        }
        let mut programs = vec![];
        for (pid, member, seen) in [
            (20, WATCHER[0], self.1.replace(false)),
            (21, REQUIRED[4], self.2.get()),
            (23, WATCHER[0], self.0.join(WATCHING).exists()),
        ] {
            if seen {
                let image = self.0.join("home").join(member);
                programs.push(Program {
                    pid,
                    parent: 0,
                    created: Some(200),
                    withheld: false,
                    name: image.file_name().unwrap().to_str().unwrap().into(),
                    image: Some(image.display().to_string()),
                });
            }
        }
        for (what, name) in [("python", "python.exe"), ("host", "CodexAutoResume.exe")] {
            if self.5 == what {
                // Another account's program: Windows shows its name and nothing more.
                programs.push(Program {
                    pid: 22,
                    parent: 0,
                    created: None,
                    withheld: false,
                    name: name.into(),
                    image: None,
                });
            }
        }
        Ok(programs)
    }
}
impl windows::Wait for Desk {
    fn now(&self) -> Duration {
        self.3.get()
    }
    fn pause(&self, delay: Duration) {
        self.3.set(self.3.get() + delay);
    }
}
impl windows::Desktop for Desk {
    type Signal = ();
    fn signal(&self, _: &str) -> Option<()> {
        if self.5 == "timing" {
            crate::points::at("signal", "window").unwrap();
        }
        Some(())
    }
    fn close(&self, _: &windows::Window, _: bool) -> Option<Option<usize>> {
        self.2.set(false);
        crate::points::at("close", "dashboard").unwrap();
        Some(Some(0))
    }
    fn open(&self, _: &Spawn) -> bool {
        crate::points::at("reopen", "dashboard").unwrap();
        true
    }
}
impl windows::Release for Desk {
    fn release(&self, _: Identity, _: &str) -> bool {
        panic!()
    }
}
impl Engines for Desk {
    fn local(&self) -> Option<String> {
        Some(self.0.join("codex.exe").display().to_string())
    }
    fn packages(&self, _: &str) -> Option<Vec<PackageRecord>> {
        panic!()
    }
    fn healthy(&self, _: &str) -> bool {
        panic!()
    }
    fn present(&self, _: &Path) -> bool {
        panic!()
    }
    fn trusted(&self, _: Core, _: &Path) -> Answer<i32> {
        panic!()
    }
}
struct Cli(String, &'static str);
impl Transport for Cli {
    type Running = Self;
    fn start(&mut self, request: Spawn) -> Answer<Self> {
        if request.argv().iter().any(|word| word == "add") {
            crate::points::at("add", "plugin")?;
        }
        let help = request.argv().last().is_some_and(|word| word == "--help");
        Ok(Self(self.0.clone(), if help { self.1 } else { "" }))
    }
}
impl Call for Cli {
    fn wait(&mut self, _: Duration) -> Answer<Option<i32>> {
        Ok(Some(i32::from(self.1 == "no plugins")))
    }
    fn end(&mut self) {
        panic!()
    }
    fn streams(&mut self) -> Answer<[Vec<u8>; 2]> {
        let json = format!(
            r#"{{"marketplaces":[{{"name":"codex-auto-resume-windows","root":"{}"}}]}}"#,
            self.0
        );
        Ok([json.into_bytes(), vec![]])
    }
}

#[derive(Default)]
struct Case {
    root: PathBuf,
    recover: bool,
    goes_on: bool,
    restored: bool,
    kept: bool,
    reopen: Option<windows::Reopen>,
    claim: Option<ClaimReply>,
    stderr: Vec<String>,
    interactive: bool,
    problem: &'static str,
    setup: i32,
    doctor: i32,
    running: i32,
    answered: bool,
    told: Option<&'static str>,
    calls: Vec<Role>,
    lines: Vec<String>,
    phases: Vec<(Phase, Checkpoint)>,
    refused: Option<i32>,
    unstarted: Option<Unstarted>,
    counted: bool,
    registry: car_platform::registry::FakeRegistry,
}
#[path = "worker.rs"]
mod worker;
#[derive(Default)]
struct Transcript {
    collect_binding: bool,
    stderr: Vec<String>,
    lines: Vec<String>,
    phases: Vec<(Phase, Checkpoint)>,
}
impl Output for Transcript {
    fn emit(&mut self, event: Event) -> Answer<()> {
        match event {
            Event::Boundary(p, c) => self.phases.push((p, c)),
            Event::Line(line) => {
                if line.text == M::CloseForUpdate.line().text {
                    crate::points::at("closing step", "window")?;
                }
                if self.collect_binding && line.stream == Stream::Error {
                    self.stderr.push(line.text);
                    return Ok(());
                }
                if line.stream != Stream::Out {
                    assert_eq!(line.text, M::PreserveJournal.line().text);
                }
                self.lines.push(line.text)
            }
        }
        Ok(())
    }
}

fn prepare(s: &Scratch, route: &str) {
    let put = |name: &str, bytes: &[u8]| s.put(&format!(r"payload\{name}"), bytes);
    for path in REQUIRED {
        put(path, b"content");
    }
    for path in [
        DLL,
        r"app\bin\CodexAutoResume.exe",
        r"app\src\codex_auto_resume\__init__.py",
        r"app\extra",
        r"runtime\extra",
    ] {
        put(path, b"new");
    }
    put(MANIFEST, NEW);
    if route == "change" {
        put(
            &format!(r"app\src\{ADVANCED_PACKAGE}\__init__.py"),
            b"module",
        );
    }
    fs::create_dir(s.path("home")).unwrap();
    if !matches!(route, "first" | "silent") {
        s.put(
            &format!(r"home\{MANIFEST}"),
            if route == "repair" { NEW } else { OLD },
        );
        s.put(&format!(r"home\{}", REQUIRED[0]), b"old core");
        s.put(&format!(r"home\{}", REQUIRED[1]), b"old runtime");
    }
}

impl Case {
    fn run_install(
        &mut self,
        s: &Scratch,
        switches: &[&str],
        counts: bool,
    ) -> std::result::Result<crate::outcome::Success, Stop> {
        self.root = s.0.clone();
        let typed = s.path("home").into_os_string().into_string().unwrap();
        let home = Folder::open(Path::new(&if self.problem == "upper" {
            typed.to_uppercase()
        } else {
            typed
        }))
        .unwrap();
        let payload = Folder::open(&s.path("payload")).unwrap();
        let lock = s.lock();
        let guard = lock.enter(|_| Ok(())).unwrap();
        crate::points::at("locked", "")?;
        let mut trace = Transcript {
            collect_binding: matches!(switches, ["-Quiet"] | ["-Force"]),
            ..Default::default()
        };
        let app = s.path(r"home\app").display().to_string();
        let mut cli = Cli(app.replace('\\', "/"), self.problem);
        let desk = Desk(
            s.0.clone(),
            Cell::new(self.interactive),
            Cell::new(self.interactive),
            Cell::new(Duration::ZERO),
            Cell::new(0),
            self.problem,
        );
        let claim = format!(
            "answers: home, core, token\n{}\n{}\n{TOKEN}",
            home.path().display(),
            payload.path().join(REQUIRED[0]).display()
        );
        let input = Input {
            origin: Origin::Script {
                expected: self.told.map(worker::told),
                updating: self.problem == "handed",
                confirmation: None,
            },
            switches,
            answers: Answers {
                progress: counts,
                sign_in_answered: self.answered,
                claim: None,
            },
            reply: self.interactive.then_some(claim.as_str()),
            home: &home,
            payload: &payload,
            profile: &s.0,
            excluded: [None; 3],
            uninstaller: Some(b"this installer"),
            transaction: 31,
            stamp: Stamp::parse(if self.problem == "later" {
                "20260101121315"
            } else {
                "20260101121314"
            })
            .unwrap(),
            written: WHEN,
            reopen: self.reopen.take(),
            goes_on: self.goes_on,
            unstarted: if self.recover { self.unstarted } else { None },
            said: self.problem == "said",
            followed: None,
        };
        let recover = self.recover;
        let mut services = Services {
            environment: &desk,
            search: Search {
                installer: 12,
                starter: None,
                cache: None,
            },
            worker: self,
            transport: &mut cli,
            out: &mut trace,
        };
        let result = if recover {
            match guard.resume(input, &mut services) {
                Ok(Resolution::Installed(ok)) => Ok(ok),
                Ok(ended) => {
                    assert_eq!(ended.code(), 1);
                    self.restored = matches!(ended, Resolution::Restored(_));
                    self.kept = matches!(ended, Resolution::KeptNew);
                    Err(Stop {
                        code: 1,
                        recovery: None,
                        fault: None,
                        reopen: None,
                        unstarted: None,
                    })
                }
                Err(stop) => Err(stop),
            }
        } else {
            guard.forward(input, &mut services)
        };
        self.stderr = trace.stderr;
        self.lines = trace.lines;
        self.phases = trace.phases;
        result
    }
}

fn field<'a>(v: &'a Value, name: &str) -> &'a Value {
    let Value::Object(fields) = v else { panic!() };
    fields
        .iter()
        .find(|(k, _)| k.as_str() == Some(name))
        .unwrap()
        .1
}

#[test]
fn forward_transcripts() {
    let data = from_str(include_str!(
        "../../../../../../tests/data/installer_today.json"
    ))
    .unwrap();
    for route in ["first", "silent", "repair", "update", "change"] {
        let s = Scratch::new();
        prepare(&s, route);
        let mut case = Case::default();
        let args = match route {
            "change" => &["-AllowEditionChange"][..],
            "silent" => &["-Silent"][..],
            _ => &[],
        };
        let answer = case.run_install(&s, args, route == "update");
        let expected = field(field(&data, "routes"), route);
        assert!(answer.is_ok(), "{route}: {answer:?} {:?}", case.lines);
        let Value::Array(stdout) = field(expected, "stdout") else {
            panic!()
        };
        let expected: Vec<_> = stdout
            .iter()
            .map(|v| {
                let Value::Str(value) = v else { panic!() };
                value.as_str().unwrap()
            })
            .collect();
        assert_eq!(case.lines, expected, "{route}");
        assert_eq!(case.counted, route == "update");
        let phases: Vec<_> = INSTALL
            .0
            .iter()
            .flat_map(|p| {
                [
                    (p.phase, Checkpoint::Intent),
                    (p.phase, Checkpoint::Completed),
                ]
            })
            .collect();
        assert_eq!(case.phases, phases);
        for name in [
            PHASE,
            records::PENDING,
            records::TAG,
            records::journal::JOURNAL,
        ] {
            assert!(!s.path(&format!(r"home\{name}")).exists(), "{name}");
        }
    }
}

fn part(first: &str, last: &str) -> String {
    let script = SCRIPT.replace("\r\n", "\n");
    let start = script.find(first).unwrap();
    let end = script[start..].find(last).unwrap();
    script[start..start + end].to_string()
}

#[test]
fn setup_outcomes_and_obligation() {
    let oracle = Scratch::new().script(&format!(
        r#"
$canRestore=$false
foreach ($code in 0,2,4,5,1,3,6,-1) {{
{}
{}
if ($code -eq 0 -or $watcherUnconfirmed -or $watcherLeftStopped) {{
    if ($watcherStartedAgain) {{'again'}} elseif ($watcherLeftStopped) {{'stopped'}}
    elseif ($watcherUnconfirmed) {{'pending'}} else {{'running'}}
}} else {{'refused'}}
}}
"#,
        part(
            "$SETUP_UNCONFIRMED = 2",
            "$env:CODEX_AUTO_RESUME_SETUP_WILL_LOOK_AGAIN = '1'"
        ),
        part(
            "$watcherUnconfirmed = $code -eq $SETUP_UNCONFIRMED",
            "if ($code -ne 0 -and -not $watcherUnconfirmed"
        )
    ));
    use crate::outcome::{Success, Watcher};
    for (setup, expected) in [0, 2, 4, 5, 1, 3, 6, -1].into_iter().zip(oracle.lines()) {
        let s = Scratch::new();
        prepare(&s, "update");
        s.put(
            r"home\.codex-auto-resume-installing",
            b"standard running on 1.1.0",
        );
        s.put(r"home\app\.codex-auto-resume-installing", b"");
        let mut case = Case {
            setup,
            running: 1,
            ..Default::default()
        };
        let answer = case.run_install(&s, &[], false);
        let actual = match answer {
            Ok(Success::Existing(_, Watcher::Running)) => "running",
            Ok(Success::Existing(_, Watcher::StartedAgain)) => "again",
            Ok(Success::Existing(_, Watcher::LeftStopped)) => "stopped",
            Ok(Success::Existing(_, Watcher::Unconfirmed)) => "pending",
            Err(Stop {
                code: 1,
                recovery: Some(Recovery::UndoMigration),
                ..
            }) => "refused",
            other => panic!("{other:?} {:?}", case.lines),
        };
        assert_eq!(actual, expected);
        assert_eq!(case.calls.contains(&Role::WatcherRunning), setup == 2);
        if expected == "refused" {
            assert!(!case.lines.contains(&M::Registered.line().text));
            assert!(s.path(&format!(r"home\{PHASE}")).is_file());
        } else {
            assert_eq!(
                s.path(&format!(r"home\{}", records::PENDING)).exists(),
                setup == 2
            );
        }
    }
    assert_eq!(oracle.lines().count(), 8);
}

#[test]
fn retained_answers_follow_the_installed_script() {
    let rows = [
        ("first", false, "off", false, false),
        ("first", true, "off", true, false),
        ("first", true, "", false, false),
        ("first", true, "on", false, true),
        ("update", true, "off", false, true),
        ("change", true, "", true, false),
    ];
    let oracle = Scratch::new().script(&format!(
        r#"
$SignInLeftName = "sign-in-left.txt"
function Step($s) {{}}
$pending=$null
$edition="standard"
$watcherWasRunning=$false
$fromPython=$false
foreach ($row in @({})) {{
    $OwnedHome=Join-Path $pwd $row[0]
    $null=New-Item -Type Directory (Join-Path $OwnedHome config) -Force
    if ($row[1]) {{ [IO.File]::WriteAllText((Join-Path $OwnedHome 'config\state.sqlite'),'') }}
    [IO.File]::WriteAllText((Join-Path $OwnedHome 'config\sign-in-left.txt'),$row[2])
    $script:SignInAnswered=$row[3]
    $SkipStartup=$row[4]
    $upgrade=$row[5]
    $editionChange=$row[6]
    $previousEdition='standard'
    {}
    {}
    $setupArgs -join ' '
}}
"#,
        rows.iter()
            .enumerate()
            .map(|(i, (kind, state, left, answered, skip))| format!(
                "('h{i}',@{state},'{left}',@{answered},@{skip},@{},@{})",
                *kind != "first",
                *kind == "change"
            )
            .replace('@', "$"))
            .collect::<Vec<_>>()
            .join(","),
        part(
            "if (-not $upgrade -and -not $SkipStartup -and -not $script:SignInAnswered)",
            "$EDITION_CHANGE_REFUSED = 14"
        ),
        part("$setupArgs = @('setup')", "$SETUP_UNCONFIRMED = 2")
    ));
    assert_eq!(oracle.lines().count(), rows.len(), "{oracle}");
    for ((kind, state, left, answered, skip), expected) in rows.into_iter().zip(oracle.lines()) {
        let s = Scratch::new();
        prepare(&s, kind);
        if state {
            s.put(r"home\config\state.sqlite", []);
        }
        if !left.is_empty() {
            s.put(r"home\config\sign-in-left.txt", left);
        }
        let mut case = Case {
            answered,
            doctor: 1,
            ..Default::default()
        };
        let mut args = vec!["-AllowEditionChange"];
        if skip {
            args.push("-SkipStartup");
        }
        case.run_install(&s, &args, false).unwrap();
        let expected_role = Role::Setup {
            keep: expected.contains("--keep-state"),
            skip_startup: expected.contains("--no-startup"),
            stopped: expected.contains("--watcher-was-stopped"),
            from: expected
                .contains("--edition-from standard")
                .then_some(Edition::Standard),
        };
        assert_eq!(case.calls, [expected_role, Role::Doctor], "{expected}");
        assert!(
            case.lines
                .contains(&M::DoctorProblem(Detail("final")).line().text)
        );
        assert!(!s.path(r"home\config\sign-in-left.txt").exists());
    }
}

#[test]
fn a_home_without_a_program_keeps_its_advanced_choices_only_where_that_edition_left_them() {
    let word = Edition::Advanced.to_string();
    for (left, kept) in [
        (Some(format!("{word}\r\n")), true),
        (
            Some(format!("{}{}\r\n", word[..1].to_uppercase(), &word[1..])),
            false,
        ),
        (Some("standard\r\n".to_owned()), false),
        (None, false),
    ] {
        let s = Scratch::new();
        prepare(&s, "first");
        s.put(
            &format!(r"payload\app\src\{ADVANCED_PACKAGE}\__init__.py"),
            b"module",
        );
        s.put(
            &format!(r"home\{}\advanced.sqlite", records::backup::SETTINGS),
            [],
        );
        if let Some(left) = &left {
            s.put(r"home\config\edition-left.txt", left);
        }
        let mut case = Case::default();
        case.run_install(&s, &[], false).unwrap();
        assert_eq!(
            case.calls.contains(&Role::Enter(Edition::Standard)),
            !kept,
            "{left:?} {:?}",
            case.calls
        );
        assert!(!s.path(r"home\config\edition-left.txt").exists());
    }
}

#[test]
fn edition_consent_and_missing_manifest() {
    let s = Scratch::new();
    prepare(&s, "change");
    let mut case = Case::default();
    assert_eq!(case.run_install(&s, &[], false).unwrap_err().code, 14);
    assert!(case.calls.is_empty());
    assert!(!s.path(&format!(r"home\{PHASE}")).exists());
    assert!(!s.path(&format!(r"home\{}", records::PENDING)).exists());
    let s = Scratch::new();
    prepare(&s, "update");
    fs::remove_file(s.path(&format!(r"home\{MANIFEST}"))).unwrap();
    case.run_install(&s, &["-DeleteSavedAccounts"], false)
        .unwrap();
    assert!(case.lines.contains(&M::Updated.line().text));
    assert!(!case.lines.contains(&M::AccountsDeleted.line().text));
    assert!(case.lines.contains(&M::AccountsKept.line().text));

    let s = Scratch::new();
    prepare(&s, "update");
    s.put(&format!(r"home\app\src\{ADVANCED_PACKAGE}\__init__.py"), []);
    s.put(
        &format!(r"home\{}\advanced.sqlite", records::backup::SETTINGS),
        [],
    );
    s.put(r"home\accounts\scratch", b"test");
    case.run_install(&s, &["-AllowEditionChange", "-DeleteSavedAccounts"], false)
        .unwrap();
    assert!(case.calls.contains(&Role::PrepareChange));
    assert!(!s.path(r"home\accounts").exists());
    assert!(case.lines.contains(&M::AccountsDeleted.line().text));
}

#[test]
fn forward_refusals_have_no_extra_banner_or_other_writes() {
    let data = from_str(include_str!(
        "../../../../../../tests/data/installer_today.json"
    ))
    .unwrap();
    for (route, args, claim) in [
        ("refused", &[][..], None),
        ("unreadable", &[], Some(ClaimReply::Foreign(vec![]))),
        (
            "second",
            &[],
            Some(ClaimReply::Second(r"<scratch>\profile\other".into())),
        ),
        ("force", &["-Force"], None),
        ("quiet", &["-Quiet"], None),
    ] {
        let s = Scratch::new();
        prepare(
            &s,
            if route == "refused" {
                "change"
            } else {
                "first"
            },
        );
        let mut case = Case {
            claim,
            ..Default::default()
        };
        let stop = case.run_install(&s, args, false).unwrap_err();
        let expected = field(field(&data, "routes"), route);
        let Value::Int(code) = field(expected, "exit") else {
            panic!()
        };
        assert_eq!(Some(i64::from(stop.code)), code.as_i64(), "{route}");
        for (stream, got) in [("stdout", &case.lines), ("stderr", &case.stderr)] {
            let Value::Array(want) = field(expected, stream) else {
                panic!()
            };
            let want: Vec<_> = want
                .iter()
                .map(|v| {
                    let Value::Str(text) = v else { panic!() };
                    text.as_str().unwrap()
                })
                .collect();
            let path = s.path("home").display().to_string();
            let actual: Vec<_> = got
                .iter()
                .map(|line| line.replace(&path, "<home>"))
                .collect();
            assert_eq!(actual, want, "{route} {stream}");
        }
        assert!(case.phases.is_empty());
        assert!(case.calls.is_empty());
        assert!(!s.path(&format!(r"home\{PHASE}")).exists());
    }
}
