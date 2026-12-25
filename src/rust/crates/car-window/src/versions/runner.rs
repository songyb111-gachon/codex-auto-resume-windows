//! Only the installed bootstrap talks to GitHub. The UI owns a receiver,
//! never a child process or a pipe. Dropping a listing abandons its answer.
use super::{progress::counted, setup};
use car_platform::{
    pwsh, random,
    spawn::{Spawn, Stream, SystemStarter},
};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

pub(super) const LIST: Duration = Duration::from_secs(430);
pub(super) const PICK: Duration = Duration::from_secs(1200);
pub(super) const TOKEN: &str = "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP";
const LINES: &str = "CODEX_AUTO_RESUME_PROGRESS_LINES";
const PAGE: &str = "CODEX_AUTO_RESUME_UPDATING_PAGE";
const OWNER: &str = "CODEX_AUTO_RESUME_UPDATING_DASHBOARD";
const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) enum End {
    Done(i32),
    Running,
    Incomplete,
    #[default]
    Failed,
}
#[derive(Default, Debug)]
pub(super) struct Output {
    pub end: End,
    pub printed: String,
    pub errors: String,
}
pub(super) enum Event {
    Line(String),
    End(Output),
}
#[derive(Clone, Debug)]
pub(super) struct Request {
    pub flags: Vec<String>,
    pub page: Option<String>,
}
impl Request {
    pub fn listing() -> Self {
        Self {
            flags: vec!["-Versions".into()],
            page: None,
        }
    }
    fn pick(&self) -> bool {
        self.flags.first().is_some_and(|f| f == "-Pick")
    }
    fn limit(&self) -> Duration {
        if self.pick() { PICK } else { LIST }
    }
}
pub(super) trait Runner {
    fn begin(&self, request: Request) -> Receiver<Event>;
    fn accounts(&self) -> bool;
    fn has_dashboard(&self) -> bool {
        false
    }
    fn open_dashboard(&self, _page: Option<&str>) -> bool {
        false
    }
}
pub(super) struct Installed {
    root: PathBuf,
}
impl Installed {
    pub fn here() -> Option<Self> {
        let root = std::env::current_exe().ok()?.parent()?.to_owned();
        root.join(r"app\scripts\bootstrap.ps1")
            .is_file()
            .then_some(Self { root })
    }
}
impl Runner for Installed {
    fn has_dashboard(&self) -> bool {
        self.root.join("CodexAutoResumeSettings.exe").is_file()
    }
    fn open_dashboard(&self, page: Option<&str>) -> bool {
        use car_platform::ui::peer;
        let path = self.root.join("CodexAutoResumeSettings.exe");
        let Some(exe) = path.to_str() else {
            return false;
        };
        if !path.is_file() {
            return false;
        }
        if peer::to_an_open_one(exe, None, None) || peer::runs_already(exe) {
            return true;
        }
        let mut args = vec![exe.to_owned()];
        if let Some(page) = page {
            args.push(format!("--page={page}"))
        }
        SystemStarter
            .launch(&Spawn::new(args).with_program_quoted().with_cwd(&self.root))
            .is_ok()
    }
    fn accounts(&self) -> bool {
        setup::accounts(&self.root)
    }
    fn begin(&self, request: Request) -> Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        let root = self.root.clone();
        let _ = worker("version bootstrap", move || {
            let result = run(&root, request, &tx).unwrap_or_else(|errors| Output {
                errors,
                ..Output::default()
            });
            let _ = tx.send(Event::End(result));
        });
        rx
    }
}

pub(super) fn worker(name: &str, body: impl FnOnce() + Send + 'static) -> Result<(), String> {
    car_machine::stack::try_spawn_deep(name, move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}
pub(super) fn environment(
    root: &Path,
    page: Option<&str>,
    token: Option<&str>,
    setup: bool,
) -> Vec<(OsString, OsString)> {
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(key, _)| {
            ![HOME, OWNER, PAGE, LINES, TOKEN]
                .iter()
                .any(|name| key.to_str().is_some_and(|s| s.eq_ignore_ascii_case(name)))
                && !(setup
                    && key
                        .to_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case("__COMPAT_LAYER")))
        })
        .collect();
    env.push((HOME.into(), root.into()));
    env.push((OWNER.into(), std::process::id().to_string().into()));
    if let Some(page) = page {
        env.push((PAGE.into(), page.into()));
    }
    if let Some(token) = token {
        env.push((TOKEN.into(), token.into()));
        env.push((LINES.into(), "1".into()));
    }
    if setup {
        env.push(("__COMPAT_LAYER".into(), "RunAsInvoker".into()));
    }
    env
}
fn bootstrap(shell: &Path, root: &Path, request: &Request, token: Option<&str>) -> Option<Spawn> {
    let args: Vec<_> = request.flags.iter().map(String::as_str).collect();
    let script = root.join(r"app\scripts\bootstrap.ps1");
    let argv = pwsh::argv(
        shell.to_str()?,
        pwsh::Switches {
            non_interactive: true,
            no_logo: false,
        },
        pwsh::Run::File(script.to_str()?, &args),
    );
    let input = if request.pick() {
        Stream::Piped
    } else {
        Stream::Null
    };
    Some(
        Spawn::new(argv)
            .with_program_quoted()
            .with_env(environment(root, request.page.as_deref(), token, false))
            .with_streams(input, Stream::Piped, Stream::Piped),
    )
}
fn output(
    reader: impl Read,
    tx: &Sender<Event>,
    mut setup: impl FnMut(&str, &mut String),
) -> String {
    let mut printed = String::new();
    for bytes in BufReader::new(reader).split(b'\n').map_while(Result::ok) {
        let decoded = String::from_utf8_lossy(&bytes);
        let line = decoded.trim_end_matches('\r');
        if counted(line).is_none() {
            printed.push_str(line);
            printed.push('\n');
        }
        let _ = tx.send(Event::Line(line.into()));
        if let Some(request) = line.strip_prefix("setup: start ") {
            setup(request, &mut printed)
        }
    }
    printed
}
fn run(root: &Path, request: Request, tx: &Sender<Event>) -> Result<Output, String> {
    let Some(shell) = pwsh::executable() else {
        return Ok(Output {
            end: End::Incomplete,
            ..Output::default()
        });
    };
    let token = if request.pick() {
        Some(random::token_hex(16).map_err(|e| format!("{e:?}"))?)
    } else {
        None
    };
    let Some(plan) = bootstrap(&shell, root, &request, token.as_deref()) else {
        return Ok(Output {
            end: End::Incomplete,
            ..Output::default()
        });
    };
    let mut child = SystemStarter.launch(&plan).map_err(|e| e.to_string())?;
    let (stdout, mut stderr) = (
        child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::BrokenPipe).to_string())?,
        child
            .stderr
            .take()
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::BrokenPipe).to_string())?,
    );
    let (out, printed) = mpsc::channel();
    let (err, errors) = mpsc::channel();
    let limit = request.limit();
    let gate = child
        .stdin
        .take()
        .zip(token)
        .map(|(input, token)| setup::Gate::new(root, request, token, input));
    let answer = gate.clone();
    let heard = tx.clone();
    worker("version output", move || {
        let result = if let Some(gate) = answer {
            output(stdout, &heard, |said, printed| {
                gate.start(said, |why| {
                    printed.push_str(why);
                    printed.push('\n');
                    let _ = heard.send(Event::Line(why.into()));
                })
            })
        } else {
            let mut bytes = vec![];
            let _ = BufReader::new(stdout).read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let _ = out.send(result);
    })?;
    worker("version errors", move || {
        let mut bytes = vec![];
        let _ = stderr.read_to_end(&mut bytes);
        let _ = err.send(String::from_utf8_lossy(&bytes).into_owned());
    })?;
    let Some(status) = child.wait_timeout(limit).map_err(|e| e.to_string())? else {
        if let Some(gate) = gate {
            gate.stop()
        }
        return Ok(Output {
            end: End::Running,
            ..Output::default()
        });
    };
    let drain = Duration::from_secs(5);
    let printed = printed.recv_timeout(drain).unwrap_or_default();
    let errors = errors.recv_timeout(drain).unwrap_or_default();
    if gate.is_some() && !errors.is_empty() {
        for line in errors.replace('\r', "").split('\n') {
            let _ = tx.send(Event::Line(line.into()));
        }
    }
    Ok(Output {
        end: End::Done(status.code().unwrap_or(1)),
        printed,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn value<'a>(plan: &'a Spawn, key: &str) -> Option<&'a str> {
        plan.env()?
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, v)| v.to_str())
    }
    #[test]
    fn the_two_bootstrap_commands_and_their_private_environment() {
        let root = Path::new(r"D:\Example Folder");
        let shell = Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
        let list = Request::listing();
        assert_eq!(list.limit().as_secs(), 430);
        let plan = bootstrap(shell, root, &list, None).unwrap();
        assert_eq!(
            &plan.argv()[1..],
            [
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                r"D:\Example Folder\app\scripts\bootstrap.ps1",
                "-Versions"
            ]
        );
        for key in [PAGE, TOKEN, LINES] {
            assert_eq!(value(&plan, key), None);
        }
        assert_eq!(value(&plan, HOME), root.to_str());
        assert_eq!(value(&plan, OWNER).unwrap(), std::process::id().to_string());
        assert_ne!(plan.flags() & car_platform::spawn::CREATE_NO_WINDOW, 0);
        let pick = Request {
            flags: ["-Pick", "0.6.24", "-Edition", "Advanced", "-Force"]
                .map(String::from)
                .to_vec(),
            page: Some("diagnostics".into()),
        };
        assert_eq!(pick.limit().as_secs(), 1200);
        let plan = bootstrap(shell, root, &pick, Some("test")).unwrap();
        assert_eq!(&plan.argv()[7..], pick.flags);
        assert_eq!(value(&plan, LINES), Some("1"));
        assert_eq!(value(&plan, TOKEN), Some("test"));
        assert_eq!(value(&plan, PAGE), Some("diagnostics"));
    }
    #[test]
    fn bootstrap_reads_utf8_forwards_the_count_and_keeps_only_the_text() {
        let (tx, rx) = mpsc::channel();
        let mut heard = vec![];
        let raw = "설치\r\nprogress: download 3/4\r\nsetup: start example\r\npick: refused state\n";
        let printed = output(raw.as_bytes(), &tx, |s, _| heard.push(s.to_owned()));
        assert_eq!(heard, ["example"]);
        assert_eq!(printed, "설치\nsetup: start example\npick: refused state\n");
        assert_eq!(
            rx.try_iter()
                .filter(|e| matches!(e, Event::Line(_)))
                .count(),
            4
        );
    }
}
