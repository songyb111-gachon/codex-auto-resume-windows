//! Ask what the unpacked release's core would answer, then install in this process. Where only the archive's script can,
//! start its one batch file and drain its two streams concurrently.
pub(crate) mod shortcut;
use crate::{
    SCRIPT_MS, STILL_RUNNING,
    carrier::{Confirmation, NOT_STARTED, Output, home},
    own::{self, Given, Own, Work},
    progress::VARIABLE,
};
use car_platform::{
    setup::{
        self,
        answers::{Answers, CLAIMED_HOME, CLAIMED_TOKEN, Question, is_answer},
    },
    spawn::{Child, Spawn, SpawnError, Stream, SystemStarter},
};
use std::{
    ffi::OsString,
    io::{self, Read},
    path::Path,
    sync::mpsc::{self, SyncSender},
    time::{Duration, Instant},
};

pub(crate) const CONFIRM: &str = "CODEX_AR_REMOVE_CONFIRM";
const ANSWERED: &str = "CODEX_AUTO_RESUME_SETUP_SIGN_IN_ANSWERED";
type Environment = Vec<(OsString, OsString)>;

fn environment(
    inherited: impl IntoIterator<Item = (OsString, OsString)>,
    window: bool,
    answer: Option<&Confirmation>,
) -> Environment {
    let mut env: Environment = inherited
        .into_iter()
        .filter(|(key, _)| {
            !key.to_str().is_some_and(is_answer)
                && ![VARIABLE, ANSWERED, CONFIRM]
                    .iter()
                    .any(|name| key.eq_ignore_ascii_case(name))
        })
        .collect();
    if window {
        env.push((VARIABLE.into(), "1".into()));
        match answer {
            Some(Confirmation::SignIn) => env.push((ANSWERED.into(), "1".into())),
            Some(Confirmation::Removal(value)) => env.push((CONFIRM.into(), value.into())),
            None => {}
        }
    }
    env
}

fn pump(
    mut pipe: impl Read + Send + 'static,
    err: bool,
    send: SyncSender<(bool, Vec<u8>)>,
) -> io::Result<()> {
    car_machine::stack::try_spawn_deep("setup pipe", move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut buf = [0; 16384];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 || send.send((err, buf[..n].to_vec())).is_err() {
                    break;
                }
            }
        }));
    })
    .map(drop)
}

#[derive(Clone, Copy, PartialEq)]
enum Wait {
    Silent,
    Window,
    Shortcut,
}

// A script still at work owns its directory, and is never killed.
fn deadline(
    wait: Wait,
    now: Duration,
    closed: &mut Option<Duration>,
) -> Option<Result<i32, SpawnError>> {
    if setup::closing()
        && (now.saturating_sub(*closed.get_or_insert(now)) >= Duration::from_millis(1500)
            || setup::left() <= Duration::from_secs(2))
    {
        return Some(Ok(NOT_STARTED));
    }
    if wait == Wait::Shortcut && now >= Duration::from_secs(60) {
        return Some(Err(SpawnError::Timeout));
    }
    if wait == Wait::Window && now >= Duration::from_millis(SCRIPT_MS) {
        return Some(Ok(STILL_RUNNING));
    }
    None
}

fn run(spawn: &Spawn, wait: Wait, got: impl FnMut(bool, &[u8])) -> Result<i32, SpawnError> {
    let mut child = SystemStarter.launch(spawn)?;
    let (send, receive) = mpsc::sync_channel(16);
    let readers = |child: &mut Child| -> io::Result<()> {
        if let Some(pipe) = child.stdout.take() {
            pump(pipe, false, send.clone())?
        }
        if let Some(pipe) = child.stderr.take() {
            pump(pipe, true, send)?
        }
        Ok(())
    };
    if readers(&mut child).is_err() {
        // A live installer must not lose its working directory.
        return Ok(STILL_RUNNING);
    }
    listen(&receive, wait, got, || {
        Ok(child.try_wait()?.map(|s| s.code().unwrap_or(1)))
    })
}

/// The installation in this process, on a thread of its own, with the same waits. Where they end before it does, it goes
/// on and this process stays for it ([`own::wait`]).
fn here(work: Work, wait: Wait, got: &mut dyn FnMut(bool, &[u8])) -> Result<i32, SpawnError> {
    let (send, receive) = mpsc::sync_channel(16);
    let thread = car_machine::stack::try_spawn_deep("setup installation", move || {
        car_machine::caught::catch(|| {
            work(&mut |err, bytes| {
                let _ = send.send((err, bytes.to_vec()));
            })
        })
        .unwrap_or(1)
    })
    .map_err(SpawnError::Os)?;
    let mut thread = Some(thread);
    let result = listen(&receive, wait, got, || {
        Ok(match thread.take() {
            Some(t) if t.is_finished() => Some(t.join().unwrap_or(1)),
            t => {
                thread = t;
                None
            }
        })
    });
    if let Some(thread) = thread {
        own::leave(thread)
    }
    result
}

/// What is said, until the code is there and both streams have ended, or `wait` gives up.
fn listen(
    receive: &mpsc::Receiver<(bool, Vec<u8>)>,
    wait: Wait,
    mut got: impl FnMut(bool, &[u8]),
    mut code: impl FnMut() -> io::Result<Option<i32>>,
) -> Result<i32, SpawnError> {
    let started = Instant::now();
    let mut closed = None;
    let mut ended = None;
    let mut eof = false;
    loop {
        let now = started.elapsed();
        if let Some((code, at)) = ended {
            if eof
                || now.saturating_sub(at) >= Duration::from_secs(5)
                || setup::closing() && setup::left() < Duration::from_secs(2)
            {
                return Ok(code);
            }
        } else {
            match code() {
                Ok(Some(code)) => {
                    ended = Some((code, now));
                    continue;
                }
                Err(_) => return Ok(STILL_RUNNING),
                Ok(None) => {}
            }
            if let Some(result) = deadline(wait, now, &mut closed) {
                return result;
            }
        }
        if eof {
            std::thread::sleep(Duration::from_millis(20));
        } else {
            match receive.recv_timeout(Duration::from_millis(50)) {
                Ok((error, bytes)) => got(error, &bytes),
                Err(mpsc::RecvTimeoutError::Disconnected) => eof = true,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

type Launch<'a> =
    dyn FnMut(&Spawn, Wait, &mut dyn FnMut(bool, &[u8])) -> Result<i32, SpawnError> + 'a;
fn launch(spawn: &Spawn, wait: Wait, sink: &mut dyn FnMut(bool, &[u8])) -> Result<i32, SpawnError> {
    run(spawn, wait, sink)
}

type Ask<'a> = dyn FnMut(&Path, &Path, Environment) -> Answers + 'a;

// The archive's setup program is this build's too, and could be asked. Starting it for that is one more unknown program
// out of the temporary folder, which security programs stop, so the same questions are asked here.
fn ask(folder: &Path, installed: &Path, env: Environment, own: Option<Own>) -> Answers {
    let here = own.map(|own| move |word: &str| (own.answers)(folder, word));
    let question = Question {
        root: folder,
        home: Some(installed),
        update: false,
        env: Some(env),
        here: here.as_ref().map(|here| here as _),
    };
    question.ask(&setup::closing)
}

fn asked(
    folder: &Path,
    args: &[String],
    env: &mut Environment,
    installed: &Path,
    ask: &mut Ask<'_>,
) -> Result<(), Vec<String>> {
    if !args.iter().any(|s| s.eq_ignore_ascii_case("-Uninstall")) {
        env.extend(ask(folder, installed, env.clone()).handed()?);
    }
    Ok(())
}

#[derive(Default)]
struct Lines {
    bytes: Vec<u8>,
    cr: bool,
    seen: bool,
}
impl Lines {
    fn flush(&mut self, out: &mut Output<'_>) {
        let line = String::from_utf8_lossy(&self.bytes);
        out.line(if self.seen {
            &line
        } else {
            line.trim_start_matches('\u{feff}')
        });
        self.seen = true;
        self.bytes.clear();
    }
    fn accept(&mut self, out: &mut Output<'_>, data: &[u8]) {
        for &byte in data {
            if byte == b'\r' || byte == b'\n' {
                if !(self.cr && byte == b'\n') {
                    self.flush(out)
                }
            } else {
                self.bytes.push(byte)
            }
            self.cr = byte == b'\r';
        }
    }
}

pub(crate) fn uninstall(plan: &Spawn, out: &mut Output<'_>) -> i32 {
    uninstall_with(plan, out, &mut launch)
}
fn uninstall_with(plan: &Spawn, out: &mut Output<'_>, start: &mut Launch<'_>) -> i32 {
    match pass(plan, Wait::Window, out, start) {
        Ok(code) => code,
        Err(SpawnError::Os(error)) => {
            out.line(&crate::lines::windows(&error));
            crate::NOT_STARTED
        }
        Err(SpawnError::Timeout) => crate::NOT_STARTED,
    }
}

fn pass(
    plan: &Spawn,
    wait: Wait,
    out: &mut Output<'_>,
    start: &mut Launch<'_>,
) -> Result<i32, SpawnError> {
    let mut streams = [Lines::default(), Lines::default()];
    let code = start(plan, wait, &mut |err, bytes| {
        if out.window() {
            streams[usize::from(err)].accept(out, bytes)
        } else {
            out.raw(err, bytes)
        }
    });
    for mut stream in streams {
        if !stream.bytes.is_empty() {
            stream.flush(out)
        }
    }
    code
}

pub(crate) fn install(
    folder: &Path,
    args: &[String],
    own: Option<Own>,
    out: &mut Output<'_>,
) -> i32 {
    setup::outlive_ctrl_c();
    install_with(
        folder,
        args,
        out,
        &home(),
        &mut |folder, installed, env| ask(folder, installed, env, own),
        &mut |plan, wait, sink| {
            let given = Given {
                folder,
                switches: args,
                environment: plan.env().unwrap_or_default(),
            };
            match own.and_then(|own| (own.install)(&given)) {
                Some(work) => here(work, wait, sink),
                None => launch(plan, wait, sink),
            }
        },
    )
}

// The answer belongs to this setup until a live installer takes it.
// The root's persistent ownership marker is independent of this token.
struct Claim<'a> {
    home: &'a Path,
    token: String,
}
impl<'a> Claim<'a> {
    fn from_answer(home: &'a Path, env: &Environment) -> Option<Self> {
        let value = |name: &str| env.iter().find(|(k, _)| k == name)?.1.to_str();
        let said = Path::new(value(CLAIMED_HOME)?);
        if !crate::look::ordinary(home, false)
            || home.canonicalize().ok()? != said.canonicalize().ok()?
        {
            return None;
        }
        Some(Self {
            home,
            token: value(CLAIMED_TOKEN)?.to_owned(),
        })
    }
}
impl Drop for Claim<'_> {
    fn drop(&mut self) {
        if !self.token.is_empty() {
            let _ = setup::return_claim(self.home, &self.token);
        }
    }
}
fn install_with(
    folder: &Path,
    args: &[String],
    out: &mut Output<'_>,
    installed: &Path,
    ask: &mut Ask<'_>,
    start: &mut Launch<'_>,
) -> i32 {
    if !folder.join("Install.cmd").is_file() {
        return out.stop(
            NOT_STARTED,
            "This setup program stops here: the archive it carries has no Install.cmd.",
        );
    }
    let spawn = match Spawn::install_cmd(folder, args) {
        Ok(spawn) => spawn,
        Err(e) => {
            return out.stop(
                NOT_STARTED,
                &format!("This setup program stops here: Install.cmd could not be started ({e})."),
            );
        }
    };
    let mut env = environment(std::env::vars_os(), out.window(), out.confirmation.as_ref());
    if let Err(refusal) = asked(folder, args, &mut env, installed, ask) {
        for line in refusal {
            out.line(&line)
        }
        return 1;
    }
    let mut claim = Claim::from_answer(installed, &env);
    if setup::closing() {
        return NOT_STARTED;
    }
    let wait = if out.window() {
        Wait::Window
    } else {
        Wait::Silent
    };
    let cmd = spawn
        .with_env(env)
        .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    let result = pass(&cmd, wait, out, start);
    if matches!(
        result,
        Ok(STILL_RUNNING | crate::HANDED_OVER) | Err(SpawnError::Timeout)
    ) && let Some(c) = &mut claim
    {
        c.token.clear();
    }
    match result {
        Ok(code) => code,
        Err(SpawnError::Os(e)) => out.stop(
            NOT_STARTED,
            &format!("This setup program stops here: Install.cmd could not be started ({e})."),
        ),
        Err(SpawnError::Timeout) => STILL_RUNNING,
    }
}

#[cfg(test)]
pub(crate) mod stand_in;

#[cfg(test)]
mod tests {
    use super::*;
    use car_platform::setup::answers::CLAIMED_CORE;
    #[test]
    fn nothing_inherited_is_an_answer() {
        let inherited = [CLAIMED_HOME, CLAIMED_CORE, CLAIMED_TOKEN]
            .into_iter()
            .chain([ANSWERED, VARIABLE])
            .map(|k| (k.to_lowercase().into(), "old".into()))
            .collect::<Vec<_>>();
        assert!(environment(inherited.clone(), false, None).is_empty());
        let window = [VARIABLE, ANSWERED].map(|k| (k.into(), "1".into()));
        assert_eq!(
            environment(inherited, true, Some(&Confirmation::SignIn)),
            window
        );
    }
    #[test]
    fn only_a_full_script_name_and_plain_words_reach_cmd() {
        let root = Path::new(r"C:\ExampleUser\temp & test");
        let spawn = Spawn::install_cmd(root, &["-Silent".into(), "-SkipStartup".into()]).unwrap();
        assert!(spawn.command_line().ends_with(
            r#" /d /s /v:off /c ""C:\ExampleUser\temp & test\Install.cmd" -Silent -SkipStartup""#
        ));
        assert_ne!(spawn.flags() & 0x08000000, 0);
        assert!(Spawn::install_cmd(root, &["a&b".into()]).is_err());
        assert!(Spawn::install_cmd(Path::new("relative"), &[]).is_err());
    }
}
