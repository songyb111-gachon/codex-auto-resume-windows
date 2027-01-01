//! One installation from beginning to end, as install.ps1 is asked for it: this run's variables read once and kept from
//! what it starts, the installer's lock on the calling thread, the transaction and its recovery, and the exit code.
//!
//! The lock is taken on the thread that calls and nowhere else. A script of an earlier version that holds it already
//! calls from the same thread, is let in as today's script is, and holds it still when this returns.
use crate::cores::{Asks, Cores, Here, PROGRESS, Places, Refusals};
use crate::event::{Answer, CORE_ANSWER_LIMIT, Event, Output, Unreadable};
use crate::forward::{Input, Recovery, Services, Stop};
use crate::home;
use crate::outcome::{Failure, Outcome};
use crate::output::{Line, Message as M, Stream};
use crate::plugin::{MARKET, transport::Transport};
use crate::records::{Fault, Records, journal::Stamp, phase::Coordinator, phase::PHASE};
use crate::request::{Answers, Edition, ExpectedHome, Origin};
use crate::transaction::{EnterError, Installer};
use crate::windows::Search;
use car_machine::pyval;
use car_platform::deployment::Folder;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";
const STARTER: &str = "CODEX_AUTO_RESUME_UPDATING_DASHBOARD";
const HANDED: &str = "CODEX_AR_HANDOVER_UPDATE";
const SIGN_IN: &str = "CODEX_AUTO_RESUME_SETUP_SIGN_IN_ANSWERED";
const CLAIMED: [&str; 3] = [
    "CODEX_AUTO_RESUME_SETUP_CLAIMED_HOME",
    "CODEX_AUTO_RESUME_SETUP_CLAIMED_CORE",
    "CODEX_AUTO_RESUME_SETUP_CLAIMED_TOKEN",
];
/// What the bootstrap wrote beside `install\` of the installation it had decided about.
const EXPECTED: &str = ".codex-auto-resume-expected.json";
const DATA_FOLDER: &str = ".codex-auto-resume";
const SCRIPT_LIMIT: u32 = 4 * 1024 * 1024;

/// One call of `install\install.ps1`, by whoever makes it.
pub struct Call {
    /// The script's own full path: the archive is the folder above its own.
    pub script: PathBuf,
    /// Its switches, bound here as PowerShell binds them.
    pub switches: Vec<String>,
    pub environment: Vec<(OsString, OsString)>,
}
impl Call {
    /// Asked with this process's own variables.
    pub fn here(script: PathBuf, switches: Vec<String>) -> Self {
        Self {
            script,
            switches,
            environment: std::env::vars_os().collect(),
        }
    }
}

/// The line of a run that Windows takes for a part of `app`, an app installed as a package, and that could not get out.
pub fn inside(app: &str) -> Line {
    M::Outside(crate::output::Name(app)).line()
}

/// What this crate is given because its owners stand above it: car-store's read-only look at a database, the start of an
/// engine that holds its image until the process is there, and the registry.
pub struct Outside<'a, T> {
    pub reads: fn(&Path, u8) -> bool,
    pub codex: T,
    /// The archive's core answered in this process, where the caller has one to answer with.
    pub asks: Option<Asks>,
    /// Where Add or remove programs is written down: this user's, or a proof's own.
    pub registry: &'a dyn car_platform::registry::Registry,
}

struct Variables(Vec<(OsString, OsString)>);
impl Variables {
    fn given(&self, name: &str) -> Option<&OsStr> {
        self.0
            .iter()
            .find(|(each, _)| each.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_os_str())
    }
    fn text(&self, name: &str) -> Option<&str> {
        self.given(name)?.to_str().filter(|s| !s.trim().is_empty())
    }
    fn path(&self, name: &str) -> Option<PathBuf> {
        self.given(name)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    }
    /// Read once: what this run starts, and what lives on after it, never inherits an answer meant for it.
    fn for_others(&self) -> Vec<(OsString, OsString)> {
        self.0
            .iter()
            .filter(|(name, _)| {
                ![PROGRESS, HANDED, SIGN_IN]
                    .iter()
                    .chain(&CLAIMED)
                    .any(|own| name.eq_ignore_ascii_case(own))
            })
            .cloned()
            .collect()
    }
}

/// The bootstrap's snapshot of what it decided to replace. A file that cannot be read is no permission.
#[derive(Debug, Default, PartialEq, Eq)]
struct Expected {
    edition: String,
    version: String,
    manifest: Option<String>,
    pending: Option<String>,
}
impl Expected {
    fn read(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let mut fields = car_machine::json::from_slice_bounded(bytes, 100)
            .ok()?
            .into_object()
            .ok()?;
        // A name without a word stands for nothing found, a missing name for nothing said.
        let mut text = |name: &str| match fields.shift_remove(name) {
            None => Some(None),
            Some(word) if word.is_null() => Some(Some(String::new())),
            Some(word) => pyval::text(&word).map(|word| Some(word.to_owned())),
        };
        Some(Self {
            edition: text("edition")?.unwrap_or_default(),
            version: text("version")?.unwrap_or_default(),
            manifest: text("manifest")?,
            pending: text("pending")?,
        })
    }
    fn home(&self) -> Option<ExpectedHome<'_>> {
        let edition = match self.edition.as_str() {
            "" => None,
            "standard" => Some(Edition::Standard),
            "advanced" => Some(Edition::Advanced),
            _ => return None,
        };
        Some(ExpectedHome {
            edition,
            version: &self.version,
            manifest: self.manifest.as_deref(),
            pending: self.pending.as_deref(),
        })
    }
}

/// Every line of the run, the refusals of a question that has no output of its own before the line that follows it.
struct Relay<'a> {
    refusals: &'a Refusals,
    said: &'a mut dyn FnMut(&Line),
}
impl Relay<'_> {
    fn line(&mut self, line: &Line) {
        for owed in self.refusals.take() {
            (self.said)(&owed);
        }
        (self.said)(line);
    }
    fn say(&mut self, lines: impl IntoIterator<Item = Line>) {
        for line in lines {
            self.line(&line);
        }
    }
    fn end(&mut self, outcome: Outcome<'_>) -> i32 {
        self.say(outcome.last().into_iter().map(M::line));
        outcome.code()
    }
}
impl Output for Relay<'_> {
    /// A log or a window that has gone never stops an installation.
    fn emit(&mut self, event: Event) -> Answer<()> {
        if let Event::Line(line) = event {
            self.line(&line);
        }
        Ok(())
    }
}

/// What the log says of a fault, for whoever reads it: in the words of Windows where it has any, in ours otherwise.
pub(crate) fn reason(fault: Fault) -> String {
    let windows = |code| car_platform::win::reason(&std::io::Error::from_raw_os_error(code));
    match fault {
        Fault::Unreadable(Unreadable::System(code)) if code != 0 => windows(code),
        Fault::Unreadable(Unreadable::Denied) => windows(5), // ERROR_ACCESS_DENIED
        // Codex has words of its own for this; what is left is a core that was ended for its silence.
        Fault::Unreadable(Unreadable::TimedOut) => format!(
            "codex-auto-resume.exe did not answer within {} minutes.",
            CORE_ANSWER_LIMIT.as_secs() / 60
        ),
        Fault::Unreadable(Unreadable::Changed) => {
            M::Changed.line().text.replacen("  [x]  ", "", 1)
        }
        Fault::Unreadable(Unreadable::Invalid | Unreadable::System(_))
        | Fault::Damaged
        | Fault::Newer(_) => M::StateChanged.line().text,
    }
}

/// `yyyyMMddHHmmss` and `yyyy-MM-ddTHH:mm:sszzz` of this PC's clock, as Get-Date gives both.
fn moment() -> Option<(Stamp, String)> {
    use car_machine::localclock::LocalClock;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let at = car_platform::localclock::Crt.localtime(now as f64).ok()?;
    let days = {
        // Days from 1970-01-01, a year taken to begin in March.
        let year = at.year - i64::from(at.mon <= 2);
        let era = year.div_euclid(400);
        let part = year.rem_euclid(400);
        let day = (153 * ((at.mon + 9) % 12) + 2) / 5 + at.mday - 1;
        era * 146_097 + part * 365 + part / 4 - part / 100 + day - 719_468
    };
    let shift = days * 86_400 + at.hour * 3600 + at.min * 60 + at.sec - now;
    let (sign, minutes) = (if shift < 0 { '-' } else { '+' }, (shift.abs() + 30) / 60);
    let digits = format!(
        "{:04}{:02}{:02}{:02}{:02}{:02}",
        at.year, at.mon, at.mday, at.hour, at.min, at.sec
    );
    let written = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
        at.year,
        at.mon,
        at.mday,
        at.hour,
        at.min,
        at.sec,
        minutes / 60,
        minutes % 60
    );
    Some((Stamp::parse(&digits).ok()?, written))
}

/// Whether the run that has just stopped left an update of its own half made, which the script puts back before it
/// ends. A cut found from before, a first setup that failed and an accepted one wait for the next run. A core that this PC
/// does not run would not run then either: its files go back at once, a first installation's too. So do those of a first
/// copy that failed, which would pass for an installation.
pub(crate) fn settles(home: &Folder, stop: &Stop, transaction: u128) -> bool {
    matches!(
        stop.recovery,
        Some(Recovery::UndoCopy | Recovery::UndoMigration | Recovery::ResolveChild)
    ) && home
        .read(PHASE, 2 * 1024 * 1024)
        .ok()
        .flatten()
        .and_then(|(bytes, _)| Coordinator::read(&bytes).ok())
        .is_some_and(|c| {
            let there = &c.intent.inventory;
            let back = c.intent.source.is_some() && (there.app || there.runtime);
            c.intent.transaction == transaction
                && (back || stop.unstarted.is_some() || stop.recovery == Some(Recovery::UndoCopy))
        })
}

/// Installs, updates or repairs. `said` is told every line in order; what it does with one never stops the run.
/// The code is install.ps1's: 0 only where the version of this archive is installed.
pub fn install(
    installer: &Installer,
    call: &Call,
    outside: Outside<'_, impl Transport>,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    let refusals = Refusals::default();
    let mut out = Relay {
        refusals: &refusals,
        said,
    };
    let locked = match installer.enter(|_| Ok(())) {
        Ok(locked) => locked,
        Err(EnterError::Refused(refusal)) => return out.end(Outcome::Refused(refusal)),
        Err(EnterError::Recheck(_)) => return out.end(Outcome::Failed(Failure::InvalidLocation)),
    };
    let ended = under_lock(&locked, call, outside, &refusals, &mut out);
    out.say(refusals.take());
    ended
}

fn under_lock(
    locked: &crate::transaction::Locked<'_>,
    call: &Call,
    mut outside: Outside<'_, impl Transport>,
    refusals: &Refusals,
    out: &mut Relay<'_>,
) -> i32 {
    let given = Variables(call.environment.clone());
    let title = || [M::Blank, M::Title, M::Blank].map(M::line);
    let stop = |out: &mut Relay<'_>, failure: Failure<'_>| {
        out.say(title());
        out.end(Outcome::Failed(failure))
    };
    let Some(profile) = given.path("USERPROFILE") else {
        return stop(out, Failure::InvalidLocation);
    };
    let ordinary = profile.join(DATA_FOLDER);
    let root = given
        .text(HOME)
        .map_or_else(|| ordinary.clone(), PathBuf::from);
    let data = [
        Some(profile.join("AppData")),
        given.path("LOCALAPPDATA"),
        given.path("APPDATA"),
    ];
    let excluded = data.each_ref().map(|path| path.as_deref());
    let there = root.exists();
    if !there && home::location(&root, None, excluded) != Ok(true) {
        return stop(out, Failure::InvalidLocation);
    }
    let Some(archive) = call.script.parent().and_then(Path::parent) else {
        return stop(out, Failure::MissingPayload);
    };
    let Ok(payload) = Folder::open(&archive.join("payload")) else {
        return stop(out, Failure::MissingPayload);
    };
    let gate = archive.join(EXPECTED);
    let expected = if gate.exists() {
        match std::fs::read(&gate).ok().and_then(|b| Expected::read(&b)) {
            Some(found) if found.home().is_some() => Some(found),
            _ => {
                out.say(title());
                return out.end(Outcome::Refused(crate::request::Refusal::Changed));
            }
        }
    } else {
        None
    };
    // The core writes the root's marker; the folder itself has to be there to be held for the whole run.
    if !there && std::fs::create_dir_all(&root).is_err() {
        return stop(out, Failure::InvalidLocation);
    }
    // A variable may hold a short name (RUNNER~1). What is recorded, and what Codex is told, has the whole one.
    let root = car_platform::setup::long_path(&root).unwrap_or(root);
    let code = match Folder::open(&root) {
        Err(_) => stop(out, Failure::InvalidLocation),
        Ok(home) => {
            let places = Places {
                payload: payload.path().to_owned(),
                home: home.path().to_owned(),
                environment: given.for_others(),
                asks: outside.asks,
            };
            let run = Run {
                call,
                given: &given,
                profile: &profile,
                ordinary: &ordinary,
                excluded,
                home: &home,
                payload: &payload,
                archive,
                expected: expected.as_ref(),
            };
            // The lock this run came in with is one Windows session's own. The same installation in another one of this
            // person's has to wait as well, from the first look to the last pass.
            match locked.alone(&home) {
                Some(_alone) => run.transact(locked, &places, &mut outside, refusals, out),
                None => out.end(Outcome::Refused(crate::request::Refusal::Busy)),
            }
        }
    };
    if !there && code != 0 {
        // Only an empty folder goes: a refusal before the claim leaves nothing behind, as the script leaves nothing.
        let _ = std::fs::remove_dir(&root);
    }
    code
}

struct Run<'a> {
    call: &'a Call,
    given: &'a Variables,
    profile: &'a Path,
    ordinary: &'a Path,
    excluded: [Option<&'a Path>; 3],
    home: &'a Folder,
    payload: &'a Folder,
    archive: &'a Path,
    expected: Option<&'a Expected>,
}

impl Run<'_> {
    /// Add or remove programs has an entry only for the ordinary home, so only that one keeps the script it names.
    fn kept_script(&self) -> Option<Vec<u8>> {
        let here = home::canonical(self.home.path()).ok()?;
        if self.given.text(HOME).is_some() && home::canonical(self.ordinary).ok()? != here {
            return None;
        }
        let folder = Folder::open(&self.archive.join("install")).ok()?;
        let name = self.call.script.file_name()?;
        folder
            .read(name.to_str()?, SCRIPT_LIMIT)
            .ok()?
            .map(|(bytes, _)| bytes)
    }

    /// Half an answer and none are said on too: what lies beside the marker is taken away whatever it says.
    fn reply(&self) -> String {
        let [home, core, token] = CLAIMED.map(|name| self.given.text(name).unwrap_or_default());
        format!("answers: home, core, token\n{home}\n{core}\n{token}")
    }

    fn transact(
        &self,
        locked: &crate::transaction::Locked<'_>,
        places: &Places,
        outside: &mut Outside<'_, impl Transport>,
        refusals: &Refusals,
        out: &mut Relay<'_>,
    ) -> i32 {
        let is_one = |name: &str| self.given.given(name).is_some_and(|value| value == "1");
        let updating = matches!(
            self.given.given(HANDED).and_then(OsStr::to_str),
            Some("update" | "another")
        );
        let transaction = car_platform::random::token_hex(16)
            .ok()
            .and_then(|digits| u128::from_str_radix(&digits, 16).ok());
        let (Some(transaction), Some((stamp, written))) = (transaction, moment()) else {
            return out.end(Outcome::Failed(Failure::Setup));
        };
        let cache = self
            .given
            .text("CODEX_HOME")
            .map_or_else(|| self.profile.join(".codex"), PathBuf::from)
            .join("plugins")
            .join("cache")
            .join(MARKET);
        let cache = cache.is_dir().then_some(cache);
        let kept = self.kept_script();
        let mut reply = Some(self.reply());
        let switches: Vec<&str> = self.call.switches.iter().map(String::as_str).collect();
        let environment = Here::new(|core, engine: &Path| places.trusted(refusals, core, engine));
        let mut cores = Cores::new(places, refusals, outside.reads, outside.registry);
        let mut reopen = None;
        let mut settling = false;
        let mut unstarted = None;
        let mut said = false;
        loop {
            // One use: what follows a run that has stopped asks the core again.
            let answered = reply.take();
            let input = Input {
                origin: Origin::Script {
                    expected: self.expected.and_then(Expected::home),
                    updating,
                    confirmation: None,
                },
                switches: &switches,
                answers: Answers {
                    progress: is_one(PROGRESS),
                    sign_in_answered: is_one(SIGN_IN),
                    claim: None,
                },
                reply: answered.as_deref(),
                home: self.home,
                payload: self.payload,
                profile: self.profile,
                excluded: self.excluded,
                uninstaller: kept.as_deref(),
                transaction,
                stamp,
                written: &written,
                reopen: reopen.take(),
                // A cut found from before is put back and installed over; a failure of this run's own ends it.
                goes_on: !settling,
                unstarted,
                said,
                followed: None,
            };
            let mut services = Services {
                environment: &environment,
                search: Search {
                    installer: std::process::id(),
                    starter: self.given.text(STARTER).and_then(|n| n.trim().parse().ok()),
                    cache: cache.as_deref(),
                },
                worker: &mut cores,
                transport: &mut outside.codex,
                out: &mut *out,
            };
            match locked.resume(input, &mut services) {
                Ok(done) => return done.code(),
                Err(mut stopped) => {
                    // The next run needs no reason. Whoever reads the log does.
                    out.say(stopped.fault.map(|fault| Line {
                        stream: Stream::Error,
                        text: reason(fault),
                    }));
                    if let Some(start) = unstarted {
                        // It could not all be put back, so only the reason is said, and nothing of what was left.
                        out.say(start.reason().into_iter().map(M::line));
                    }
                    if settling || !settles(self.home, &stopped, transaction) {
                        self.reopen(&mut stopped, &environment, out);
                        return stopped.code;
                    }
                    settling = true;
                    unstarted = stopped.unstarted;
                    said = stopped.recovery == Some(Recovery::UndoCopy);
                    reopen = stopped.reopen.take();
                }
            }
        }
    }

    /// A window that was closed is opened again whatever happened to the rest.
    fn reopen(&self, stop: &mut Stop, desk: &impl crate::windows::Desktop, out: &mut Relay<'_>) {
        if let Some(owed) = stop.reopen.take() {
            out.say(owed.open(self.home, desk, false));
        }
    }
}

/// The two streams of the script, line by line, for a program that is asked in a process of its own.
pub fn print(line: &Line) {
    use std::io::Write;
    let text = line.wire();
    let _ = match line.stream {
        crate::output::Stream::Out => {
            let mut out = std::io::stdout().lock();
            out.write_all(text.as_bytes()).and_then(|()| out.flush())
        }
        crate::output::Stream::Error => std::io::stderr().lock().write_all(text.as_bytes()),
    };
}

#[cfg(test)]
#[path = "../tests/support/entry.rs"]
mod tests;
