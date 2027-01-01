//! The programs an installation asks: the archive's own core, the installed one, and a Python version's setup.
//! Invoke-Setup and Invoke-InstalledEngine, with the variables they set for one call and nothing else.
use crate::event::{
    Answer, CORE_ANSWER_LIMIT, Engine, EngineRole as Role, EngineSource as Source, Event, Identity,
    Output, Unreadable, VerifiedHome,
};
use crate::forward::{ClaimReply, Launch, Unstarted, Worker};
use crate::home::{self, unreadable};
use crate::output::{Detail, Line, Message as M, Name, Stream as Said, refusal};
use crate::plugin;
use crate::records::journal::{Stamp, Tree};
use crate::request::Removal;
use crate::windows::{self, Catalog, Desktop, Release, System, Timer, Wait};
use car_platform::addremove::KEEP_ENTRY_ENV;
use car_platform::deployment::{Folder, Program, child_created};
use car_platform::job::run_tree;
use car_platform::kernel::PackageRecord;
use car_platform::registry::Registry;
use car_platform::spawn::{Child, Spawn, SpawnError, Stream, SystemStarter};
use car_platform::startup::NO_REMOTE_DEBUG;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const CORE: &str = home::REQUIRED[0];
const PYTHON_PACKAGE: &str = r"app\src\codex_auto_resume\__init__.py";
const PYTHON_SETUP: &str = r"app\scripts\plugin_setup.py";

pub const PROGRESS: &str = "CODEX_AUTO_RESUME_PROGRESS_LINES";
const ENGLISH: &str = "CODEX_AUTO_RESUME_SETUP_ENGLISH";
/// What setup says only where its caller knows the answer (4 and 5), and that this run looks again after a 2.
const NEGOTIATED: [&str; 3] = [
    "CODEX_AUTO_RESUME_SETUP_WILL_LOOK_AGAIN",
    "CODEX_AUTO_RESUME_SETUP_SAYS_LEFT_STOPPED",
    "CODEX_AUTO_RESUME_SETUP_SAYS_STARTED_AGAIN",
];
/// How long a pipe may stay open after its program has ended: something it started holds it, and says nothing.
const DRAINED: Duration = Duration::from_secs(5);

/// Both folders by their own names. No caller, record or answer names a program.
pub struct Places {
    pub payload: PathBuf,
    pub home: PathBuf,
    /// This run's environment without what was meant for the run alone.
    pub environment: Vec<(OsString, OsString)>,
    /// Who answers for the archive's core without a start of it, where someone does.
    pub asks: Option<Asks>,
}

/// Each start that was refused is said once, however often the program is asked on the way out.
#[derive(Default)]
pub struct Refusals {
    said: RefCell<BTreeSet<String>>,
    waiting: RefCell<Vec<Line>>,
}
impl Refusals {
    fn say(&self, program: &Path, code: i32) {
        let line = refusal(Name(&leaf(program)), code).line();
        if self.said.borrow_mut().insert(line.text.clone()) {
            self.waiting
                .borrow_mut()
                .extend([line, M::Unsigned.line(), M::SigningLink.line()]);
        }
    }
    /// What a question without an output of its own could not say, before the next line of the run.
    pub fn take(&self) -> Vec<Line> {
        self.waiting.take()
    }
}

fn leaf(program: &Path) -> String {
    program
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn refused(error: &std::io::Error) -> i32 {
    match error.raw_os_error() {
        Some(code) => code,
        None if error.kind() == std::io::ErrorKind::NotFound => 2,
        None => 0,
    }
}

/// The words of plugin_setup.py's commands, as the script gives them.
fn words(role: Role) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut say = |words: &[&str]| args.extend(words.iter().map(|w| (*w).to_owned()));
    match role {
        Role::Claim => say(&["claim-home"]),
        Role::Verify => say(&["verify-home"]),
        Role::Stop => say(&["stop"]),
        Role::WatcherRunning => say(&["watcher-running"]),
        Role::PrepareChange => say(&["prepare-change", "edition"]),
        // Form 5 is read by every version with accounts of its own: the core converts to it under the watcher's lock.
        Role::Convert { schema: 5.. } => say(&["prepare-change", "schema5"]),
        Role::Convert { schema } => say(&[
            "downgrade-state",
            "--to",
            &schema.to_string(),
            "--stop-watcher",
        ]),
        Role::Enter(from) => say(&["enter-edition", &from.to_string()]),
        Role::Setup {
            keep,
            skip_startup,
            stopped,
            from,
        } => {
            say(&["setup"]);
            if keep {
                say(&["--keep-state"]);
            }
            if let Some(from) = from {
                say(&["--edition-from", &from.to_string()]);
            }
            if skip_startup {
                say(&["--no-startup"]);
            }
            if stopped {
                say(&["--watcher-was-stopped"]);
            }
        }
        Role::Doctor => say(&["doctor"]),
        Role::Shortcut { make } => {
            say(&["desktop-shortcut", if make { "make" } else { "remove" }]);
        }
        Role::Uninstall(Removal::Keep) => say(&["uninstall"]),
        Role::Uninstall(Removal::Purge) => say(&["uninstall", "--purge"]),
        Role::RemoveEntry => say(&["remove-entry"]),
    }
    args
}

/// A question for the archive's core: its words, the variables it would be started with, and its `app` folder.
pub struct Asked<'a> {
    pub app: &'a Path,
    /// The installation it is for, where that is known.
    pub home: Option<&'a Path>,
    pub words: &'a [String],
    pub environment: &'a [(OsString, OsString)],
}
/// A core's end: its code, and both its streams.
pub struct Reply {
    pub code: i32,
    pub out: String,
    pub errors: String,
}
impl Reply {
    /// One that ended without a word.
    pub fn failed() -> Self {
        Self {
            code: 1,
            out: String::new(),
            errors: String::new(),
        }
    }
}
/// Who answers for the archive's core in its stead. None: these words need the program.
pub type Asks = fn(&Asked<'_>) -> Option<Reply>;

impl Places {
    fn asked(&self, words: &[&str], environment: &[(OsString, OsString)]) -> Option<Reply> {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        self.asks?(&Asked {
            app: &self.payload.join("app"),
            home: Some(&self.home),
            words: &words,
            environment,
        })
    }

    pub fn core(&self, which: plugin::Core) -> PathBuf {
        let archive = self.payload.join(CORE);
        match which {
            plugin::Core::Archive => archive,
            plugin::Core::Verifier if archive.is_file() => archive,
            _ => self.home.join(CORE),
        }
    }

    fn installed(&self, proof: &VerifiedHome<'_>) -> Answer<Option<Vec<String>>> {
        if home::canonical(&self.home)? != proof.root {
            return Err(Unreadable::Changed);
        }
        let text = |path: PathBuf| path.to_str().map(str::to_owned).ok_or(Unreadable::Invalid);
        let core = self.home.join(CORE);
        if core.is_file() {
            return Ok(Some(vec![text(core)?]));
        }
        // An installation of programs whose core is gone: its python.exe is a stand-in that takes no such line.
        if self.home.join(r"app\bin").is_dir()
            && !self.home.join(PYTHON_PACKAGE).is_file()
            && self.payload.join(CORE).is_file()
        {
            return Ok(Some(vec![text(self.payload.join(CORE))?]));
        }
        let python = self
            .home
            .join(car_platform::startup::BUNDLED_PYTHON.join("\\"));
        let setup = self.home.join(PYTHON_SETUP);
        if !python.is_file() || !setup.is_file() {
            return Ok(None);
        }
        let mut line = vec![text(python)?];
        line.extend(NO_REMOTE_DEBUG.map(str::to_owned));
        line.push(text(setup)?);
        Ok(Some(line))
    }

    /// The core in the program folder that was moved away at `stamp`, and no other one where it is gone.
    fn aside(&self, proof: &VerifiedHome<'_>, stamp: Stamp) -> Answer<String> {
        if home::canonical(&self.home)? != proof.root {
            return Err(Unreadable::Changed);
        }
        let core = self
            .home
            .join(CORE.replacen(Tree::App.name(), &Tree::App.aside(stamp), 1));
        core.to_str().map(str::to_owned).ok_or(Unreadable::Invalid)
    }

    fn environment(
        &self,
        role: Role,
        counted: bool,
        negotiated: bool,
    ) -> Vec<(OsString, OsString)> {
        let mut own = vec![ENGLISH];
        if counted && matches!(role, Role::Setup { .. } | Role::Doctor) {
            own.push(PROGRESS);
        }
        if negotiated {
            own.extend(NEGOTIATED);
        }
        if matches!(role, Role::Uninstall(_)) {
            // The entry in Settings > Apps goes last, by a question of its own.
            own.push(KEEP_ENTRY_ENV);
        }
        let mut all: Vec<_> = self
            .environment
            .iter()
            .filter(|(name, _)| {
                let name = name.to_string_lossy();
                ![ENGLISH, PROGRESS, KEEP_ENTRY_ENV]
                    .iter()
                    .chain(&NEGOTIATED)
                    .any(|each| name.eq_ignore_ascii_case(each))
            })
            .cloned()
            .collect();
        all.extend(own.into_iter().map(|name| (name.into(), "1".into())));
        all
    }

    /// The engine's signature, asked of the core a caller chose (Get-CodexCli). A core that was refused is said by the
    /// run: this question has no output of its own.
    pub fn trusted(&self, refusals: &Refusals, core: plugin::Core, engine: &Path) -> Answer<i32> {
        let program = self.core(core);
        if program.starts_with(&self.payload)
            && let Some(reply) = self.asked(
                &[
                    "engine-trusted",
                    engine.to_str().ok_or(Unreadable::Invalid)?,
                ],
                &self.environment,
            )
        {
            return Ok(reply.code);
        }
        let line = [
            program.to_str().ok_or(Unreadable::Invalid)?,
            "engine-trusted",
            engine.to_str().ok_or(Unreadable::Invalid)?,
        ];
        let question = Spawn::new(line)
            .with_env(self.environment.clone())
            .with_streams(Stream::Null, Stream::Null, Stream::Null);
        match run_tree(&question, CORE_ANSWER_LIMIT) {
            Ok(Some(output)) => output.status.code().ok_or(Unreadable::Invalid),
            Ok(None) | Err(SpawnError::Timeout) => Err(Unreadable::TimedOut),
            Err(SpawnError::Os(error)) => {
                refusals.say(&program, refused(&error));
                Err(unreadable(error))
            }
        }
    }
}

/// What asks the engines for one run. The setup it started stays here until its end was seen.
pub struct Cores<'a> {
    pub places: &'a Places,
    pub refusals: &'a Refusals,
    /// The store's read-only look at a database, which this crate has no store to make.
    pub reads: fn(&Path, u8) -> bool,
    registry: &'a dyn Registry,
    counted: bool,
    setup: Option<(Identity, Child)>,
}

impl<'a> Cores<'a> {
    pub fn new(
        places: &'a Places,
        refusals: &'a Refusals,
        reads: fn(&Path, u8) -> bool,
        registry: &'a dyn Registry,
    ) -> Self {
        Self {
            places,
            refusals,
            reads,
            registry,
            counted: false,
            setup: None,
        }
    }
    fn start(&self, line: Vec<String>, role: Role, negotiated: bool) -> Result<Child, SpawnError> {
        let request = Spawn::new(line.into_iter().chain(words(role)))
            .with_env(self.places.environment(role, self.counted, negotiated))
            .with_streams(Stream::Own, Stream::Piped, Stream::Piped);
        SystemStarter.start_listed(&request)
    }
}

fn read(pipe: impl Read + Send + 'static, stream: Said, send: mpsc::Sender<(Said, String)>) {
    std::thread::spawn(move || {
        let _ = car_machine::caught::catch(|| {
            for line in BufReader::new(pipe).split(b'\n').map_while(Result::ok) {
                let text = String::from_utf8_lossy(&line);
                if send
                    .send((stream, text.trim_end_matches('\r').to_owned()))
                    .is_err()
                {
                    return;
                }
            }
        });
    });
}

/// Each line as it comes, indented as the script's own relay does it, and what the program says of its errors as it is.
/// A broken reader of ours never holds or ends a setup.
fn relay(child: &mut Child, out: &mut dyn Output) -> Answer<i32> {
    let (send, lines) = mpsc::channel();
    let pipe = child.stdout.take().ok_or(Unreadable::Invalid)?;
    if let Some(errors) = child.stderr.take() {
        read(errors, Said::Error, send.clone());
    }
    read(pipe, Said::Out, send);
    let mut ended: Option<Instant> = None;
    loop {
        match lines.recv_timeout(Duration::from_millis(200)) {
            Ok((Said::Out, line)) => {
                let _ = out.emit(Event::Line(M::Engine(Detail(&line)).line()));
            }
            Ok((stream, text)) => {
                let _ = out.emit(Event::Line(Line { stream, text }));
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                if ended.is_none() && child.try_wait().map_err(unreadable)?.is_some() {
                    ended = Some(Instant::now());
                }
                if ended.is_some_and(|at| at.elapsed() >= DRAINED) {
                    break;
                }
            }
        }
    }
    child
        .wait()
        .map_err(unreadable)?
        .code()
        .ok_or(Unreadable::Invalid)
}

impl Engine for Cores<'_> {
    fn run(&mut self, source: Source<'_>, role: Role, out: &mut dyn Output) -> Answer<i32> {
        let line = match source {
            // The core of the folder itself, and no other program there, before it has said whose the folder is.
            Source::Verifier(home) => {
                if home::canonical(home.path())? != home::canonical(&self.places.home)? {
                    return Err(Unreadable::Changed);
                }
                let core = self.places.home.join(CORE);
                match core.is_file() {
                    true => Some(vec![core.to_str().ok_or(Unreadable::Invalid)?.to_owned()]),
                    false => None,
                }
            }
            Source::Archive => Some(vec![
                self.places
                    .core(plugin::Core::Archive)
                    .to_str()
                    .ok_or(Unreadable::Invalid)?
                    .to_owned(),
            ]),
            Source::Installed(proof) => match (self.places.installed(proof)?, role) {
                // The installed program is what this checks: where it is gone, no other core answers for it.
                (_, Role::Doctor) => {
                    let core = self.places.home.join(CORE);
                    Some(vec![core.to_str().ok_or(Unreadable::Invalid)?.to_owned()])
                }
                (line, _) => line,
            },
            Source::Aside(proof, stamp) => Some(vec![self.places.aside(proof, stamp)?]),
        };
        let Some(line) = line else {
            return Ok(1);
        };
        let program = PathBuf::from(&line[0]);
        // Wherever the archive's core would be started, one the installation has lost included.
        if program == self.places.payload.join(CORE) {
            let words = words(role);
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let given = self.places.environment(role, self.counted, false);
            if let Some(reply) = self.places.asked(&words, &given) {
                for line in reply.out.lines() {
                    let _ = out.emit(Event::Line(M::Engine(Detail(line)).line()));
                }
                for line in reply.errors.lines() {
                    let _ = out.emit(Event::Line(Line {
                        stream: Said::Error,
                        text: line.to_owned(),
                    }));
                }
                return Ok(reply.code);
            }
        }
        match self.start(line, role, false) {
            Ok(mut child) => relay(&mut child, out),
            Err(SpawnError::Timeout) => Err(Unreadable::TimedOut),
            Err(SpawnError::Os(error)) => {
                self.refusals.say(&program, refused(&error));
                for line in self.refusals.take() {
                    let _ = out.emit(Event::Line(line));
                }
                // An installation whose program does not start is not one whose check found something.
                match role {
                    Role::Doctor => Err(unreadable(error)),
                    _ => Ok(1),
                }
            }
        }
    }
}

/// `claim-home`'s own lines, for a run that nobody claimed for before.
fn claimed(code: i32, said: &str) -> ClaimReply {
    let lines: Vec<&str> = said.lines().collect();
    if code != 0 && lines.len() < 2 {
        return ClaimReply::NoAnswer(code);
    }
    match lines[..] {
        [_, home, ..] if code == 0 => ClaimReply::Owned(home.to_owned()),
        ["second-installation", .., other] => ClaimReply::Second(other.trim().to_owned()),
        _ => ClaimReply::Foreign(lines.iter().skip(2).map(|n| (*n).to_owned()).collect()),
    }
}

impl Worker for Cores<'_> {
    fn readable(&self, path: &Path, form: u8) -> bool {
        (self.reads)(path, form)
    }
    fn counted_steps(&mut self, enabled: bool) {
        self.counted = enabled;
    }
    fn first_start(&mut self, home: &Folder) -> Answer<Option<Unstarted>> {
        if home::canonical(home.path())? != home::canonical(&self.places.home)? {
            return Err(Unreadable::Changed);
        }
        let core = self.places.home.join(CORE);
        let question = Spawn::new([core.to_str().ok_or(Unreadable::Invalid)?, "verify-home"])
            .with_env(self.places.environment.clone())
            .with_streams(Stream::Null, Stream::Piped, Stream::Null);
        match run_tree(&question, CORE_ANSWER_LIMIT) {
            Ok(Some(output)) => {
                let code = output.status.code().ok_or(Unreadable::Invalid)?;
                // What it says of the home was settled before. Here it only has to have said it.
                let mute = String::from_utf8_lossy(&output.stdout).lines().count() < 2;
                Ok((code != 0 && mute).then_some(Unstarted::NoAnswer(code)))
            }
            Ok(None) | Err(SpawnError::Timeout) => Err(Unreadable::TimedOut),
            Err(SpawnError::Os(error)) => Ok(Some(Unstarted::Refused(refused(&error)))),
        }
    }
    fn claim(&mut self, home: &Folder) -> Answer<ClaimReply> {
        if home::canonical(home.path())? != home::canonical(&self.places.home)? {
            return Err(Unreadable::Changed);
        }
        if let Some(reply) = self.places.asked(&["claim-home"], &self.places.environment) {
            return Ok(claimed(reply.code, &reply.out));
        }
        let core = self.places.core(plugin::Core::Archive);
        let question = Spawn::new([core.to_str().ok_or(Unreadable::Invalid)?, "claim-home"])
            .with_env(self.places.environment.clone())
            .with_streams(Stream::Null, Stream::Piped, Stream::Null);
        match run_tree(&question, CORE_ANSWER_LIMIT) {
            Ok(Some(output)) => Ok(claimed(
                output.status.code().ok_or(Unreadable::Invalid)?,
                &String::from_utf8_lossy(&output.stdout),
            )),
            Ok(None) | Err(SpawnError::Timeout) => Err(Unreadable::TimedOut),
            Err(SpawnError::Os(error)) => Ok(ClaimReply::Refused(refused(&error))),
        }
    }
    fn start_setup(&mut self, proof: &VerifiedHome<'_>, setup: Role) -> Answer<Launch> {
        if home::canonical(&self.places.home)? != proof.root {
            return Err(Unreadable::Changed);
        }
        // The files are in place by now, so the installed core alone may set this version up.
        let core = self.places.home.join(CORE);
        let line = vec![core.to_str().ok_or(Unreadable::Invalid)?.to_owned()];
        match self.start(line, setup, true) {
            Err(SpawnError::Os(error)) => Ok(Launch::Refused(refused(&error))),
            Err(SpawnError::Timeout) => Err(Unreadable::TimedOut),
            Ok(child) => {
                // By our own handle, so an id used again is never taken for it.
                let created = child_created(&child).ok_or(Unreadable::Denied)?;
                let who = Identity {
                    pid: child.id(),
                    created,
                };
                self.setup = Some((who, child));
                Ok(Launch::Started(who))
            }
        }
    }
    fn wait_setup(&mut self, child: Identity, out: &mut dyn Output) -> Answer<i32> {
        let Some((who, mut running)) = self.setup.take() else {
            return Err(Unreadable::Invalid);
        };
        if who != child {
            self.setup = Some((who, running));
            return Err(Unreadable::Changed);
        }
        let code = relay(&mut running, out);
        if code.is_err() {
            self.setup = Some((who, running));
        }
        code
    }
    fn forget_entry(&mut self, proof: &VerifiedHome<'_>, out: &mut dyn Output) {
        if let Err(error) = crate::removal::unregister(proof, self.registry, out) {
            let line = M::EntryFailed(crate::output::Detail(error.0)).line();
            let _ = out.emit(Event::Line(line));
        }
    }
}

/// This PC, as one run looks at it.
pub struct Here<F> {
    clock: Timer,
    engines: plugin::Windows<F>,
}
impl<F: Fn(plugin::Core, &Path) -> Answer<i32>> Here<F> {
    pub fn new(trusted: F) -> Self {
        Self {
            clock: Timer::default(),
            engines: plugin::Windows(trusted),
        }
    }
}
impl<F> Catalog for Here<F> {
    fn programs(&self) -> Answer<Vec<Program>> {
        System.programs()
    }
}
impl<F> Desktop for Here<F> {
    type Signal = <System as Desktop>::Signal;
    fn signal(&self, event: &str) -> Option<Self::Signal> {
        System.signal(event)
    }
    fn close(&self, window: &windows::Window, read_page: bool) -> Option<Option<usize>> {
        System.close(window, read_page)
    }
    fn open(&self, start: &Spawn) -> bool {
        System.open(start)
    }
}
impl<F> Release for Here<F> {
    fn release(&self, who: Identity, image: &str) -> bool {
        System.release(who, image)
    }
}
impl<F> Wait for Here<F> {
    fn now(&self) -> Duration {
        self.clock.now()
    }
    fn pause(&self, delay: Duration) {
        self.clock.pause(delay);
    }
}
impl<F: Fn(plugin::Core, &Path) -> Answer<i32>> plugin::Engines for Here<F> {
    fn local(&self) -> Option<String> {
        self.engines.local()
    }
    fn packages(&self, family: &str) -> Option<Vec<PackageRecord>> {
        self.engines.packages(family)
    }
    fn healthy(&self, full_name: &str) -> bool {
        self.engines.healthy(full_name)
    }
    fn present(&self, path: &Path) -> bool {
        self.engines.present(path)
    }
    fn trusted(&self, core: plugin::Core, path: &Path) -> Answer<i32> {
        self.engines.trusted(core, path)
    }
}

#[cfg(test)]
#[path = "../tests/support/cores.rs"]
mod tests;
