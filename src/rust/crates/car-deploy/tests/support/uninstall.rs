#[path = "uninstall_cuts.rs"]
mod cuts;
#[path = "uninstall_guards.rs"]
mod guards;
// Only scratch homes, a private mutex, the in-memory registry and scripted processes.
use super::*;
use crate::event::VerifiedHome;
use crate::plan::REMOVE;
use crate::removal::{self, Route};
use crate::request::Removal;
use car_platform::{
    addremove,
    registry::{FakeRegistry, Root, TYPE_SZ, Value as RegValue},
};
use std::os::windows::fs::OpenOptionsExt;

const SCRIPT_PATH: &str = r"home\uninstall\install.ps1";
const WINDOW: &str = r"home\CodexAutoResumeSettings.exe";
const CORE_PATH: &str = r"home\app\bin\codex-auto-resume.exe";
const NOTE: &str = r"home\.codex-auto-resume-removing";
const MARK: &str = r"home\.owned-by-codex-auto-resume";
const STATE: &str = r"home\config\state.sqlite";
const RECORD: &str = r"home\.codex-auto-resume-deploy";

struct Fixture {
    s: Scratch,
    reg: FakeRegistry,
    mode: &'static str,
    transcript: Transcript,
    attempts: Vec<Role>,
    commands: Vec<String>,
    confirmation: Option<String>,
    archive: bool,
}

fn fixture() -> Fixture {
    let s = Scratch::new();
    prepare(&s, "repair");
    for name in [
        MARK,
        WINDOW,
        r"home\codex-auto-resume.ico",
        r"home\app\bin\car_core.dll",
        r"home\app\scripts\plugin_setup.py",
        r"home\app\src\codex_auto_resume\__init__.py",
        r"home\app\readme",
        r"home\runtimes\chosen.exe",
        r"home\runtime\python313.dll",
        r"home\config\.owned-by-codex-auto-resume",
        r"home\logs\.owned-by-codex-auto-resume",
        r"home\accounts\.owned-by-codex-auto-resume",
        r"home\accounts\a.dat",
        r"home\logs\errors.log",
        STATE,
        r"home\config\settings.json",
        r"home\app.old-20260101121314.sweep\old",
        r"home\codex-auto-resume.ico.old-20260101121314-new",
    ] {
        s.put(name, "ours");
    }
    s.put(SCRIPT_PATH, SCRIPT);
    let mut f = Fixture {
        s,
        reg: FakeRegistry::new(),
        mode: "",
        transcript: Transcript::default(),
        attempts: vec![],
        commands: vec![],
        confirmation: None,
        archive: false,
    };
    f.seed("standard", "home");
    f
}

/// A removal from the archive of whatever stands in that home, which the page may have shown as another one.
pub(super) fn of_what_stands(
    s: Scratch,
    switches: &[&str],
    shown: Option<&str>,
) -> (i32, Vec<String>, Scratch) {
    let mut f = Fixture {
        s,
        reg: FakeRegistry::new(),
        mode: "",
        transcript: Transcript::default(),
        attempts: vec![],
        commands: vec![],
        confirmation: shown.map(str::to_owned),
        archive: true,
    };
    f.seed("standard", "home");
    let code = f.execute(switches);
    assert!(addremove::read(&f.reg, "standard").unwrap().is_none() || code != 0);
    (code, f.transcript.lines, f.s)
}

impl Fixture {
    fn seed(&mut self, edition: &str, where_: &str) {
        let home = self.s.path("home");
        let source = self.s.path(where_);
        self.reg.seed(
            Root::CurrentUser,
            &addremove::key_path(edition),
            &[
                (
                    "InstallLocation",
                    RegValue::Str(home.display().to_string()),
                    TYPE_SZ,
                ),
                (
                    "UninstallString",
                    RegValue::Str(addremove::uninstall_command(&source, false)),
                    TYPE_SZ,
                ),
                (
                    "QuietUninstallString",
                    RegValue::Str(addremove::uninstall_command(&source, true)),
                    TYPE_SZ,
                ),
            ],
        );
    }
    fn execute(&mut self, switches: &[&str]) -> i32 {
        let dir = self.s.path("home");
        let payload = Folder::open(&self.s.path("payload")).unwrap();
        let kept = self.s.path(SCRIPT_PATH);
        let route = if self.archive {
            Route::Archive(&payload)
        } else {
            Route::Retained(&kept)
        };
        let environment = Desk(
            self.s.0.clone(),
            false.into(),
            false.into(),
            Duration::ZERO.into(),
            0.into(),
            self.mode,
        );
        let mut cli = AnswersFromCli {
            problem: self.mode,
            calls: &mut self.commands,
            home: dir.clone(),
        };
        self.transcript = Transcript::default();
        let mut worker = CoreReply {
            home: &dir,
            problem: self.mode,
            calls: &mut self.attempts,
        };
        let mut io = Services {
            environment: &environment,
            search: Search {
                installer: 7,
                starter: None,
                cache: None,
            },
            worker: &mut worker,
            transport: &mut cli,
            out: &mut self.transcript,
        };
        let input = removal::Input {
            home: &dir,
            route,
            local: Some(&self.s.path("local")),
            switches,
            progress: true,
            confirmation: self.confirmation.as_deref(),
            transaction: 17,
            stamp: Stamp::parse("20260101121314").unwrap(),
            registry: &self.reg,
        };
        self.s.lock().uninstall(input, &mut io)
    }
    fn said(&self, part: &str) -> bool {
        self.transcript.lines.iter().any(|s| s.contains(part))
    }
    fn stays(&self, names: &[&str]) {
        for path in names {
            assert!(
                self.s.path(path).is_file(),
                "{path}: {:?}",
                self.transcript.lines
            );
        }
    }
    fn gone(&self, names: &[&str]) {
        for path in names {
            assert!(
                !self.s.path(path).exists(),
                "{path}: {:?}",
                self.transcript.lines
            );
        }
    }
}

struct CoreReply<'a> {
    home: &'a Path,
    problem: &'static str,
    calls: &'a mut Vec<Role>,
}
impl Engine for CoreReply<'_> {
    fn run(&mut self, source: EngineSource<'_>, role: Role, out: &mut dyn Output) -> Answer<i32> {
        self.calls.push(role);
        let mut line = |s: &str| out.emit(Event::Line(M::Engine(Detail(s)).line()));
        match role {
            Role::Verify => {
                if self.problem == "no-answer" {
                    return Ok(0);
                }
                line("owned")?;
                if self.problem == "elsewhere" {
                    line(&self.home.join("another").display().to_string())?;
                } else {
                    line(&self.home.display().to_string())?;
                }
                Ok(0)
            }
            Role::Uninstall(mode) => {
                if self.problem == "empty-uninstall" {
                    return Ok(0);
                }
                if self.problem == "held-by-core" {
                    line(&M::RuntimeKept.line().text)?;
                    return Ok(1);
                }
                if self.problem == "stop-refused" {
                    return Ok(1);
                }
                if self.problem == "stopped-unknown" {
                    return Err(Unreadable::TimedOut);
                }
                if self.problem == "fallback" {
                    assert!(matches!(source, EngineSource::Archive));
                }
                if self.problem == "legacy" {
                    assert!(matches!(source, EngineSource::Installed(_)));
                }
                crate::points::at("stop", "watcher")?;
                if mode == Removal::Purge && self.problem == "old-core" {
                    let marker = self.home.join(CONFIG);
                    if marker.exists() {
                        fs::remove_file(marker).unwrap();
                    }
                }
                crate::points::at("unregistered", "engine")?;
                line("removed: login autostart value")?;
                Ok(0)
            }
            _ => panic!("{role:?}"),
        }
    }
}
impl Worker for CoreReply<'_> {
    fn readable(&self, _: &Path, _: u8) -> bool {
        false
    }
    fn counted_steps(&mut self, on: bool) {
        assert!(!on);
    }
    fn first_start(&mut self, _: &Folder) -> Answer<Option<crate::forward::Unstarted>> {
        panic!()
    }
    fn claim(&mut self, _: &Folder) -> Answer<ClaimReply> {
        panic!()
    }
    fn start_setup(&mut self, _: &VerifiedHome, _: Role) -> Answer<Launch> {
        panic!()
    }
    fn forget_entry(&mut self, _: &VerifiedHome, _: &mut dyn Output) {
        panic!()
    }
    fn wait_setup(&mut self, _: Identity, _: &mut dyn Output) -> Answer<i32> {
        panic!()
    }
}

struct AnswersFromCli<'a> {
    problem: &'static str,
    calls: &'a mut Vec<String>,
    home: PathBuf,
}
struct ResultFromCli(Option<i32>, String);
impl Transport for AnswersFromCli<'_> {
    type Running = ResultFromCli;
    fn start(&mut self, request: Spawn) -> Answer<Self::Running> {
        let words = request.argv().join(" ");
        self.calls.push(words.clone());
        if self.problem == "late" {
            return Ok(ResultFromCli(None, String::new()));
        }
        if self.problem == "invalid" {
            return Ok(ResultFromCli(Some(0), "{}".into()));
        }
        if self.problem == "unsupported" {
            return Ok(ResultFromCli(Some(2), String::new()));
        }
        let source = self
            .home
            .join(if self.problem == "foreign" {
                "other"
            } else {
                "app"
            })
            .display()
            .to_string()
            .replace('\\', "/");
        let result = if words.contains("marketplace list") {
            format!(
                r#"{{"marketplaces":[{{"name":"codex-auto-resume-windows","root":"{source}"}}]}}"#
            )
        } else if words.contains(" list ") {
            format!(
                r#"{{"installed":[{{"name":"codex-auto-resume","marketplaceName":"codex-auto-resume-windows","source":{{"path":"{source}/plugin"}}}}]}}"#
            )
        } else {
            String::new()
        };
        Ok(ResultFromCli(Some(0), result))
    }
}
impl Call for ResultFromCli {
    fn wait(&mut self, _: Duration) -> Answer<Option<i32>> {
        Ok(self.0)
    }
    fn end(&mut self) {
        assert!(self.0.is_none());
    }
    fn streams(&mut self) -> Answer<[Vec<u8>; 2]> {
        Ok([self.1.as_bytes().to_owned(), vec![]])
    }
}

#[test]
fn ordinary_and_silent_keep_the_data_and_use_the_same_words() {
    for args in [&["-Uninstall"][..], &["-Uninstall", "-Silent"]] {
        let mut f = fixture();
        f.seed("advanced", "other");
        assert_eq!(f.execute(args), 0, "{:?}", f.transcript.lines);
        f.stays(&[STATE, r"home\accounts\a.dat", r"home\logs\errors.log"]);
        f.gone(&[
            MARK,
            NOTE,
            RECORD,
            SCRIPT_PATH,
            WINDOW,
            "home\\app",
            "home\\runtime",
            "home\\runtimes",
            r"home\app.old-20260101121314.sweep",
            r"home\codex-auto-resume.ico.old-20260101121314-new",
        ]);
        assert_eq!(
            fs::read(f.s.path(r"home\config\sign-in-left.txt")).unwrap(),
            b"on\r\n"
        );
        assert!(addremove::read(&f.reg, "standard").unwrap().is_none());
        assert!(addremove::read(&f.reg, "advanced").unwrap().is_some());
        assert_eq!(f.attempts, [Role::Verify, Role::Uninstall(Removal::Keep)]);
        assert_eq!(
            f.commands.iter().filter(|s| s.contains(" remove ")).count(),
            2
        );
        for m in [
            M::Title,
            M::Unregister,
            M::RemoveFiles,
            M::RemoveEntry,
            M::Removed,
            M::Sealed,
            M::Conversations,
        ] {
            assert!(
                f.transcript.lines.contains(&m.line().text),
                "{:?}",
                f.transcript.lines
            );
        }
        assert!(f.said("progress: remove_files "));
        assert_eq!(
            f.transcript.phases,
            REMOVE
                .0
                .iter()
                .flat_map(|t| [
                    (t.phase, Checkpoint::Intent),
                    (t.phase, Checkpoint::Completed)
                ])
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn an_unknown_answer_or_a_stale_confirmation_never_removes_the_installation() {
    for mode in [
        "no-answer",
        "elsewhere",
        "unknown",
        "host",
        "stop-refused",
        "stopped-unknown",
        "confirmation",
        "wrong-id",
    ] {
        let mut f = fixture();
        f.mode = mode;
        if mode == "confirmation" || mode == "wrong-id" {
            let root = Folder::open(&f.s.path("home")).unwrap();
            let id = if mode == "wrong-id" {
                "1-2-3".into()
            } else {
                addremove::installation_id(root.path()).unwrap()
            };
            f.confirmation = Some(format!(
                "{id}|{}|{}|standard|1.2.0|1|{}",
                root.directory_id().unwrap().1,
                root.child_folder(Path::new("app"))
                    .unwrap()
                    .directory_id()
                    .unwrap()
                    .1,
                u8::from(mode == "wrong-id")
            ));
        }
        assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1, "{mode}");
        f.stays(&[CORE_PATH, MARK, WINDOW, SCRIPT_PATH, STATE]);
        assert!(f.commands.is_empty(), "{mode}");
        assert!(!f.said("Removed, including"));
    }
}

#[test]
fn timeout_foreign_and_ambiguous_replies_keep_their_distinct_outcomes() {
    for mode in ["late", "foreign", "invalid", "unsupported"] {
        let mut f = fixture();
        f.mode = mode;
        let failed = matches!(mode, "invalid" | "unsupported");
        assert_eq!(
            f.execute(&["-Uninstall"]),
            i32::from(failed),
            "{mode}: {:?}",
            f.transcript.lines
        );
        assert!(!f.commands.iter().any(|s| s.contains(" remove ")));
        if failed {
            f.stays(&[NOTE, MARK, WINDOW, SCRIPT_PATH, CORE_PATH]);
            f.mode = "";
            assert_eq!(f.execute(&["-Uninstall"]), 0);
        } else {
            if mode == "late" {
                assert_eq!(f.commands.len(), 1);
                assert!(f.said("did not answer within"));
            }
            f.gone(&[CORE_PATH, NOTE]);
        }
    }
}

#[test]
fn refused_registry_leaves_the_launchers_and_proof_for_the_coreless_retry() {
    let mut f = fixture();
    f.reg
        .deny_key(Root::CurrentUser, &addremove::key_path("standard"));
    assert_eq!(f.execute(&["-Uninstall"]), 1);
    f.stays(&[WINDOW, SCRIPT_PATH, MARK, NOTE, RECORD, STATE]);
    f.gone(&[CORE_PATH]);
    f.mode = "python";
    assert_eq!(f.execute(&["-Uninstall"]), 1);
    f.stays(&[WINDOW, SCRIPT_PATH, MARK, NOTE, RECORD]);
    f.mode = "";
    f.reg = FakeRegistry::new();
    f.seed("standard", "home");
    assert_eq!(f.execute(&["-Uninstall"]), 0, "{:?}", f.transcript.lines);
    f.gone(&[WINDOW, SCRIPT_PATH, MARK, NOTE, RECORD]);
    assert!(f.said("Finishing an uninstall"));
}

#[test]
fn without_a_core_require_both_proofs_or_an_archive_verifier() {
    for mode in [
        "no-note",
        "bad-note",
        "no-owner",
        "interrupted",
        "fallback",
        "legacy",
    ] {
        let mut f = fixture();
        f.mode = mode;
        fs::remove_file(f.s.path(CORE_PATH)).unwrap();
        if mode == "no-owner" {
            fs::remove_file(f.s.path(MARK)).unwrap();
        }
        if matches!(mode, "interrupted" | "no-owner") {
            f.s.put(
                NOTE,
                "An uninstall of Codex Auto Resume is under way here.\r\n",
            );
        }
        if mode == "bad-note" {
            f.s.put(NOTE, "?");
        }
        if matches!(mode, "fallback" | "legacy") {
            f.archive = true;
        }
        if mode == "fallback" {
            fs::remove_file(f.s.path(r"home\runtime\python.exe")).unwrap();
        }
        let failed = mode.starts_with("no-") || mode == "bad-note";
        assert_eq!(
            f.execute(&["-Uninstall"]),
            i32::from(failed),
            "{mode}: {:?}",
            f.transcript.lines
        );
        if failed {
            f.stays(&[WINDOW, SCRIPT_PATH, STATE]);
        } else {
            f.gone(&[MARK, WINDOW, SCRIPT_PATH, NOTE]);
        }
    }
}

#[test]
fn held_members_do_not_break_the_retry_chain() {
    for held in [
        SCRIPT_PATH,
        WINDOW,
        CORE_PATH,
        r"home\app\bin\car_core.dll",
        r"home\runtime\python313.dll",
        r"home\app\readme",
        r"home\app\scripts\plugin_setup.py",
        r"home\app\src\codex_auto_resume\__init__.py",
        r"home\runtimes\chosen.exe",
    ] {
        let mut f = fixture();
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(f.s.path(held))
            .unwrap();
        assert_eq!(f.execute(&["-Uninstall"]), 1, "{held}");
        f.stays(&[MARK, WINDOW, SCRIPT_PATH, CORE_PATH, STATE]);
        assert!(addremove::read(&f.reg, "standard").unwrap().is_some());
        drop(handle);
        assert_eq!(
            f.execute(&["-Uninstall"]),
            0,
            "{held}: {:?}",
            f.transcript.lines
        );
    }
}
#[test]
fn a_purge_names_foreign_and_held_files_and_does_not_follow_a_replacement() {
    let mut f = fixture();
    f.mode = "old-core";
    let foreign = r"home\config\personal.json";
    let log = r"home\logs\errors.log";
    f.s.put(foreign, "mine");
    f.s.put(r"home\config\advanced.migrating.writing\x", "settings");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(f.s.path(log))
        .unwrap();
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    assert!(f.said(&f.s.path(log).display().to_string()));
    assert!(!f.said("Removed, including"));
    f.stays(&[foreign, CORE_PATH, WINDOW, SCRIPT_PATH, NOTE, MARK]);
    drop(held);
    fs::rename(f.s.path("home\\logs"), f.s.path("saved")).unwrap();
    f.s.put(log, "other");
    f.s.put(r"home\logs\.owned-by-codex-auto-resume", "");
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    f.stays(&[log, CORE_PATH]);
    fs::rename(f.s.path("home\\logs"), f.s.path("other")).unwrap();
    fs::rename(f.s.path("saved"), f.s.path("home\\logs")).unwrap();
    assert_eq!(
        f.execute(&["-Uninstall", "-Purge"]),
        0,
        "{:?}",
        f.transcript.lines
    );
    f.gone(&[
        STATE,
        CORE_PATH,
        NOTE,
        MARK,
        log,
        r"home\config\advanced.migrating.writing",
    ]);
    f.stays(&[foreign]);
    assert!(f.said(&f.s.path(foreign).display().to_string()));
}

#[test]
fn purge_only_takes_free_empty_home_locks() {
    let mut f = fixture();
    let dir = r"local\codex-auto-resume\homes";
    let good = format!(r"{dir}\{}.lock", "1".repeat(64));
    let busy = format!(r"{dir}\id-12345678-0123456789ABCDEF.lock");
    let other = format!(r"{dir}\{}.lock", "2".repeat(64));
    f.s.put(&good, "");
    f.s.put(&busy, "");
    f.s.put(&other, "not empty");
    let _file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(f.s.path(&busy))
        .unwrap();
    assert_eq!(
        f.execute(&["-Uninstall", "-Purge", "-Silent"]),
        0,
        "{:?}",
        f.transcript.lines
    );
    f.gone(&["home", &good]);
    f.stays(&[&busy, &other]);
    assert!(f.said("Left 1 lock file"));
    assert!(f.said(busy.split('\\').next_back().unwrap()));
}

#[test]
fn a_second_uninstall_does_not_even_leave_a_phase() {
    let mut f = fixture();
    let (tx, rx) = std::sync::mpsc::channel();
    let (end, wait) = std::sync::mpsc::channel();
    let key = f.s.0.clone();
    let thread = std::thread::spawn(move || {
        let other = std::mem::ManuallyDrop::new(Scratch(key));
        let lock = other.lock();
        let _owner = lock.enter(|_| Ok(())).unwrap();
        tx.send(()).unwrap();
        let _ = wait.recv_timeout(Duration::from_secs(60));
    });
    rx.recv_timeout(Duration::from_secs(60)).unwrap();
    let code = f.execute(&["-Uninstall"]);
    end.send(()).unwrap();
    thread.join().unwrap();
    assert_eq!(code, 1);
    assert!(f.said("already running"));
    f.gone(&[RECORD, NOTE]);
    f.stays(&[MARK, STATE, WINDOW, SCRIPT_PATH, CORE_PATH]);
}

#[test]
fn retained_copy_uses_only_the_installed_pair_and_does_not_need_a_note() {
    let f = fixture();
    let dir = Folder::open(&f.s.path("home")).unwrap();
    let temp = f.s.path("temp");
    fs::create_dir(&temp).unwrap();
    let kept = f.s.path(SCRIPT_PATH);
    f.s.put("other.ps1", SCRIPT);
    assert!(removal::retained(&dir, &f.s.path("other.ps1"), &temp, None).is_err());
    let copy = removal::retained(&dir, &kept, &temp, None).unwrap();
    assert_eq!(copy.plan().argv()[1], "--uninstall-from");
    assert_eq!(Path::new(&copy.plan().argv()[2]), dir.path());
    drop(copy);
    assert_eq!(fs::read_dir(temp).unwrap().count(), 0);
}
