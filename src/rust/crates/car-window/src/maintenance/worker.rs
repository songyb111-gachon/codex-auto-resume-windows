//! Never wait for an installer, drain a pipe, or hold Install on the UI thread.
use super::{
    answer::{Repair, Update},
    notes,
    progress::Progress,
    start,
};
use car_platform::{
    spawn::{Child, Spawn, SystemStarter},
    sync::KeptMutex,
};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
#[derive(Debug, PartialEq)]
pub(super) enum Job {
    Repair,
    Check,
    Install {
        version: String,
        preview: bool,
        locale: String,
    },
}
pub(super) enum Event {
    Repaired(Repair),
    Checked(Update),
    Notes(Option<String>, Sender<bool>),
    Progress(f64),
}
pub(super) type Launch = fn(Job) -> Receiver<Event>;
fn thread(name: &str, body: impl FnOnce() + Send + 'static) -> io::Result<()> {
    car_machine::stack::try_spawn_deep(name, move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
    })
    .map(|_| ())
}
fn home() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}
pub(super) fn logs() -> Result<(), String> {
    if let Some(path) = home().map(|p| p.join("logs")).filter(|p| p.is_dir()) {
        SystemStarter
            .launch(&Spawn::new(["explorer.exe", &path.to_string_lossy()]).with_program_quoted())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub(super) fn launch(
    job: Job,
    complete: Option<car_platform::ui::r#loop::Sender<crate::page::Key>>,
) -> Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    let _ = thread("dashboard maintenance", move || {
        let Some(root) = home() else { return };
        let event = match job {
            Job::Repair => Event::Repaired(repair(&root)),
            _ => Event::Checked(update(&root, &job, &tx)),
        };
        if tx.send(event).is_ok()
            && let Some(complete) = complete
        {
            let _ = complete.send("diagnostics");
        }
    });
    rx
}
struct Held(KeptMutex);
impl Drop for Held {
    fn drop(&mut self) {
        self.0.give()
    }
}
fn repair(root: &Path) -> Repair {
    let core = crate::start::core(root);
    if !core.is_file() {
        return Repair::new("diag.repair_incomplete");
    }
    let gate = KeptMutex::new(car_platform::names::INSTALL_LOCK);
    if gate.take().is_err() {
        return Repair::new("diag.repair_busy");
    }
    let _held = Held(gate);
    let result = run(start::repair(root, &core), None);
    drop(_held);
    let mut answer = match result {
        Ok(Some((code, out, err))) => Repair::parse(code, &out, &err),
        Ok(None) => Repair::new("diag.repair_running"),
        Err(detail) => Repair {
            detail,
            ..Repair::new("diag.repair_failed")
        },
    };
    if answer.key == "diag.repair_done"
        && std::env::var_os("USERPROFILE").is_some_and(|s| {
            !s.is_empty()
                && Path::new(&s)
                    .join(".codex-auto-resume")
                    .as_os_str()
                    .eq_ignore_ascii_case(root.as_os_str())
        })
    {
        answer.no_entry = !car_platform::addremove::kept_uninstaller_present(root);
    }
    answer
}
fn update(root: &Path, job: &Job, tx: &Sender<Event>) -> Update {
    let script = root.join("app/scripts/bootstrap.ps1");
    let Some(shell) = car_platform::pwsh::executable().filter(|_| script.is_file()) else {
        return Update::other("incomplete", String::new());
    };
    let (args, talk) = if let Job::Install {
        version,
        preview,
        locale,
    } = job
    {
        let Ok(token) = car_platform::random::token_hex(16) else {
            return Update::other("failed", String::new());
        };
        (
            Some((token.clone(), preview.then_some(version.as_str()))),
            Some(Talk {
                root: root.into(),
                token,
                version: version.clone(),
                locale: locale.clone(),
                tx: tx.clone(),
                state: Conversation::default(),
            }),
        )
    } else {
        (None, None)
    };
    let spec = start::bootstrap(
        root,
        &shell,
        &script,
        args.as_ref().map(|(t, p)| (t.as_str(), *p)),
    );
    match run(spec, talk) {
        Err(detail) => Update::other("failed", detail),
        Ok(None) => Update::other("running", String::new()),
        Ok(Some((code, out, err))) => Update::parse(code, &out, &err),
    }
}
enum Line {
    Out(String),
    Eof,
    Ended(i32),
}
fn reader(stdout: impl Read + Send + 'static, tx: Sender<Line>) -> io::Result<()> {
    thread("dashboard output", move || {
        let mut r = BufReader::new(stdout);
        let mut bytes = vec![];
        while let Ok(1..) = r.read_until(b'\n', &mut bytes) {
            let text = String::from_utf8_lossy(&bytes);
            if tx
                .send(Line::Out(text.trim_end_matches(['\r', '\n']).to_owned()))
                .is_err()
            {
                let _ = io::copy(&mut r, &mut io::sink());
                return;
            }
            bytes.clear();
        }
        let _ = tx.send(Line::Eof);
    })
}
fn run(spec: Spawn, talk: Option<Talk>) -> Result<Option<(i32, String, String)>, String> {
    let child = SystemStarter.launch(&spec).map_err(|e| e.to_string())?;
    collect(child, talk).map_err(|e| e.to_string())
}
const DRAIN: Duration = Duration::from_secs(5);
fn collect(mut child: Child, mut talk: Option<Talk>) -> io::Result<Option<(i32, String, String)>> {
    let (tx, rx) = mpsc::channel();
    let (errors, err) = mpsc::channel();
    let mut stderr = child.stderr.take().ok_or(io::ErrorKind::BrokenPipe)?;
    thread("dashboard errors", move || {
        let mut bytes = vec![];
        let _ = stderr.read_to_end(&mut bytes);
        let _ = errors.send(String::from_utf8_lossy(&bytes).into_owned());
    })?;
    reader(
        child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?,
        tx.clone(),
    )?;
    let mut input = child.stdin.take();
    let mut output = String::new();
    let mut until = Instant::now() + Duration::from_secs(if talk.is_some() { 1200 } else { 120 });
    let mut code = None;
    let mut eof = false;
    loop {
        if code.is_none()
            && let Some(status) = child.try_wait()?
        {
            code = Some(status.code().unwrap_or(-1));
            until = Instant::now() + DRAIN;
        }
        if code.is_some() && eof {
            break;
        }
        if Instant::now() >= until {
            if code.is_some() {
                output.clear();
                break;
            }
            if let Some(t) = talk.as_mut() {
                t.stop(&mut input)
            }
            return Ok(None);
        }
        let wait = Duration::from_millis(250).min(until.saturating_duration_since(Instant::now()));
        match rx.recv_timeout(wait) {
            Ok(Line::Out(line)) => {
                if let Some(t) = talk.as_mut()
                    && t.hear(&line, &mut input, &tx, &mut until)
                {
                    continue;
                }
                output.push_str(&line);
                output.push('\n');
            }
            Ok(Line::Ended(code)) => write_line(&mut input, &format!("ended {code}")),
            Ok(Line::Eof) => eof = true,
            Err(_) => {}
        }
    }
    Ok(code.map(|code| (code, output, err.recv_timeout(DRAIN).unwrap_or_default())))
}
fn write_line(input: &mut Option<impl Write>, s: &str) {
    if let Some(w) = input {
        let _ = write!(w, "{s}\r\n").and_then(|_| w.flush());
    }
}
struct Talk {
    root: PathBuf,
    token: String,
    version: String,
    locale: String,
    tx: Sender<Event>,
    state: Conversation,
}
#[derive(Default)]
struct Conversation {
    docs: Option<String>,
    asked: bool,
    agreed: bool,
    setup: start::Handover,
    progress: Progress,
}
impl Talk {
    fn stop(&mut self, input: &mut Option<impl Write>) {
        if !self.state.setup.asked() {
            write_line(input, "refused")
        }
        *input = None;
    }
    fn hear(
        &mut self,
        line: &str,
        input: &mut Option<impl Write>,
        lines: &Sender<Line>,
        until: &mut Instant,
    ) -> bool {
        let state = &mut self.state;
        let before = state.progress.at;
        let counted = state.progress.line(line);
        if state.progress.at > before {
            let _ = self.tx.send(Event::Progress(state.progress.at));
        }
        if let Some(said) = line.strip_prefix("setup: start ") {
            if let Some(mut run) = state
                .setup
                .launch(&self.root, &self.token, said, state.agreed)
            {
                write_line(input, &format!("started {}", run.id()));
                let sender = lines.clone();
                let _ = thread("dashboard setup", move || {
                    let code = run.wait().ok().and_then(|s| s.code()).unwrap_or(1);
                    let _ = sender.send(Line::Ended(code));
                });
            } else {
                write_line(input, "refused")
            }
        } else if let Some(docs) = line.strip_prefix("notes: ") {
            state.docs = Some(docs.trim().into());
        } else if line.starts_with("ask: ") {
            let pause = Instant::now();
            if !std::mem::replace(&mut state.asked, true) {
                let body = state
                    .docs
                    .as_ref()
                    .and_then(|docs| notes::read(Path::new(docs), &self.locale, &self.version));
                let (answer, rx) = mpsc::channel();
                state.agreed =
                    self.tx.send(Event::Notes(body, answer)).is_ok() && rx.recv().unwrap_or(false);
            } else {
                state.agreed = false
            }
            *until += pause.elapsed();
            write_line(input, if state.agreed { "install" } else { "later" });
        }
        counted
    }
}
