//! Forward installation under the shared lock. Recovery owns any unfinished
//! phase. Never infer permission to redo an action from a missing completion.
use crate::event::{
    Answer, Engine, EngineRole as Role, EngineSource as Source, Event, Identity, Output,
    Unreadable, VerifiedHome,
};
use crate::home::{self, Authority, Home, REMOVING};
use crate::outcome::{Failure as F, Outcome, SetupResult, Stage, Success, Watcher};
use crate::output::{Detail, Line, Location, Message as M, Name, Revision};
use crate::plan::{Checkpoint, Phase};
use crate::plugin::{Check, Core, Discovery, Engines, Plugin, Support, transport::Transport};
use crate::records::backup::{RootFile, SETTINGS};
use crate::records::journal::{Journal, Stamp};
use crate::records::phase::{Coordinator, Intent, Release};
use crate::records::{self, Choice, Fault, Origin, Pending, Records, State, Store};
use crate::request::{self, Answers, Archive, Asked, Desktop, Edition, Operation, Request};
use crate::transaction::Locked;
use crate::windows::{self, Closed, Handover, Installation, Reason};
use car_platform::deployment::{Folder, Kind};
use std::path::Path;

include!(concat!(env!("OUT_DIR"), "/archive_names.rs"));

mod recover;
pub use inspect::app_version;
pub(crate) use inspect::{edition, version};
pub use recover::{Registration, Resolution};
pub(crate) use recover::{accounts_back, restore_pick};
mod inspect;
mod install;
mod replace;
pub(crate) use replace::retire_named;
mod setup;
use inspect::*;

pub struct Input<'a> {
    pub origin: request::Origin<'a>,
    pub switches: &'a [&'a str],
    pub answers: Answers,
    /// Raw, single-use response. Only Locked::answer can turn this into authority.
    pub reply: Option<&'a str>,
    pub home: &'a Folder,
    pub payload: &'a Folder,
    pub profile: &'a Path,
    pub excluded: [Option<&'a Path>; 3],
    /// Bytes from the verified archive, supplied only for the default location.
    pub uninstaller: Option<&'a [u8]>,
    pub transaction: u128,
    pub stamp: Stamp,
    pub written: &'a str,
    /// What an earlier call in this process still owes (Stop::reopen).
    pub reopen: Option<windows::Reopen>,
    /// What an earlier run left is only put back, and the installation that was asked for follows. Without it the
    /// version put back is set up again and that is the end: this very run had failed.
    pub goes_on: bool,
    /// Why this very run stopped with the new version whole in its place: said once everything is put back.
    pub unstarted: Option<Unstarted>,
    /// The copy of this very run failed and that has been said. A first installation's files only go again.
    pub said: bool,
    pub(crate) followed: Option<Followed>,
}

/// What the recovery has already said and asked for the installation that follows it.
#[derive(Default)]
pub(crate) struct Followed {
    /// The core that owns this home, as it answered.
    core: Option<String>,
    /// What was found is settled, so that is no longer what this run was told of. It was compared before.
    compared: bool,
    /// A run of another archive that had changed nothing yet: its answer about the start at sign-in is the default.
    before: Option<Intent>,
    /// The version that stands now, where its watcher ran before the cut or another one has registered itself over it:
    /// this installation sets that right, and has to have it done where it stops before it has begun.
    owed: Option<Owed>,
}
#[derive(Clone)]
struct Owed {
    root: String,
    skip_startup: bool,
    running: bool,
    /// The line that has the next run repair this version stays.
    unfinished: bool,
}

pub enum ClaimReply {
    Owned(String),
    Second(String),
    /// The names the core gave for what is not ours.
    Foreign(Vec<String>),
    Refused(i32),
    NoAnswer(i32),
}

/// Why the new version, whole in its place, does not take over: its core did not run on this PC (Windows' own error, or
/// an end without a word), or the version it replaces could not settle what is still under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unstarted {
    Refused(i32),
    NoAnswer(i32),
    Unsettled,
}
impl Unstarted {
    pub(crate) fn failure(self, stage: Stage) -> F<'static> {
        use crate::outcome::Start;
        let start = match self {
            Self::Refused(code) => Start::Refused(leaf(CORE), code),
            Self::NoAnswer(code) => Start::NoAnswer(leaf(CORE), code),
            Self::Unsettled => return F::Conversion,
        };
        F::EngineStart(start, stage)
    }
    /// The reason without a word about what was left.
    pub(crate) fn reason(self) -> Vec<M<'static>> {
        match self.failure(Stage::Existing) {
            F::EngineStart(start, _) => vec![start.diagnostic(), M::Unsigned, M::SigningLink],
            other => other.last(),
        }
    }
}

/// The worker retains the setup process until its identity is durable and
/// wait_setup observes exit. A lost answer never authorizes replacement.
pub trait Worker: Engine {
    /// The new core's first start, from the installation's own folder. None is a core that ran and answered.
    fn first_start(&mut self, home: &Folder) -> Answer<Option<Unstarted>>;
    /// Read-only quick_check and schema validation on a pinned database.
    fn readable(&self, path: &Path, form: u8) -> bool;
    /// Enable counts only on setup and doctor. All setup calls use English output.
    fn counted_steps(&mut self, enabled: bool);
    fn claim(&mut self, home: &Folder) -> Answer<ClaimReply>;
    /// Negotiate all three qualified results (install.ps1 3807-3809) in
    /// the child's environment alone.
    fn start_setup(&mut self, proof: &VerifiedHome, setup: Role) -> Answer<Launch>;
    fn wait_setup(&mut self, child: Identity, out: &mut dyn Output) -> Answer<i32>;
    /// Take this installation's entry out of Add or remove programs. One that will not go is said and stops nothing.
    fn forget_entry(&mut self, proof: &VerifiedHome, out: &mut dyn Output);
}

/// A known start refusal cannot leave an unidentified child. Failure to
/// observe its identity, in contrast, requires reconciliation.
pub enum Launch {
    Started(Identity),
    Refused(i32),
}

pub trait Environment:
    windows::Catalog + windows::Desktop + windows::Release + windows::Wait + Engines
{
}
impl<T> Environment for T where
    T: windows::Catalog + windows::Desktop + windows::Release + windows::Wait + Engines
{
}

pub struct Services<'a, E, T> {
    pub environment: &'a E,
    pub search: windows::Search<'a>,
    pub worker: &'a mut dyn Worker,
    pub transport: &'a mut T,
    pub out: &'a mut dyn Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    Reconcile,
    RestorePick,
    UndoCopy,
    UndoMigration,
    /// Keep both copies and the recorded move plan for another attempt.
    Partial,
    ResolveChild,
    FinishCommit,
}

#[derive(Debug)]
pub struct Stop {
    pub code: i32,
    pub recovery: Option<Recovery>,
    pub fault: Option<Fault>,
    /// Dashboard windows this run closed and has not opened again. Hand them to
    /// the recovery, which opens each of them once.
    pub reopen: Option<windows::Reopen>,
    /// The new version does not take over. Nothing has been said of it: hand it to the recovery.
    pub unstarted: Option<Unstarted>,
}
impl Stop {
    fn new(recovery: Option<Recovery>, fault: Option<Fault>) -> Self {
        Self {
            code: 1,
            recovery,
            fault,
            reopen: None,
            unstarted: None,
        }
    }
}
type Result<T> = std::result::Result<T, Stop>;

impl From<Fault> for Stop {
    fn from(fault: Fault) -> Self {
        Self::new(None, Some(fault))
    }
}
impl From<Unreadable> for Stop {
    fn from(error: Unreadable) -> Self {
        Fault::Unreadable(error).into()
    }
}

pub(crate) fn lines(out: &mut dyn Output, values: impl IntoIterator<Item = Line>) {
    for line in values {
        let _ = out.emit(Event::Line(line));
    }
}
pub(crate) fn say(out: &mut dyn Output, m: M<'_>) {
    lines(out, [m.line()]);
}
pub(crate) fn end(out: &mut dyn Output, outcome: Outcome<'_>) -> Stop {
    lines(out, outcome.last().into_iter().map(M::line));
    Stop {
        code: outcome.code(),
        ..Stop::new(None, None)
    }
}
pub(crate) fn failed(out: &mut dyn Output, failure: F<'_>) -> Stop {
    end(out, Outcome::Failed(failure))
}
fn defer(out: &mut dyn Output, recovery: Recovery) -> Stop {
    say(out, M::PreserveJournal);
    Stop::new(Some(recovery), None)
}

struct Run<'a> {
    home: &'a Folder,
    archive: &'a Folder,
    site: &'a Installation<'a>,
    store: Store<'a>,
    record: Coordinator,
    request: Request<'a>,
    target: Release,
    choice: Choice,
    origin: Origin,
    legacy: bool,
    first_here: bool,
    written: &'a str,
    originals: replace::Originals,
    uninstaller: Option<&'a [u8]>,
    reopen: Option<windows::Reopen>,
    goes_on: bool,
    unstarted: Option<Unstarted>,
    said: bool,
    /// Whether to skip the start at sign-in, where a run that goes on from a cut was told otherwise than the first.
    other_startup: Option<bool>,
    /// What was cut short was another archive's, or asked for in another way: it is settled and never finished.
    other: bool,
}

impl Run<'_> {
    fn mark(&mut self, phase: Phase, checkpoint: Checkpoint, out: &mut dyn Output) -> Result<()> {
        self.record.progress.phase = phase;
        self.record.progress.checkpoint = checkpoint;
        self.store.checkpoint(&self.record)?;
        let _ = out.emit(Event::Boundary(phase, checkpoint));
        Ok(())
    }
    fn begin(&mut self, phase: Phase, out: &mut dyn Output) -> Result<()> {
        self.mark(phase, Checkpoint::Intent, out)
    }
    fn done(&mut self, phase: Phase, out: &mut dyn Output) -> Result<()> {
        self.mark(phase, Checkpoint::Completed, out)
    }
    fn intent(&self) -> &Intent {
        &self.record.intent
    }
    fn upgrade(&self) -> bool {
        self.intent().source.is_some()
    }
    fn restore(&self) -> bool {
        let inv = &self.intent().inventory;
        self.legacy || (self.upgrade() && (inv.app || inv.runtime))
    }
    fn from(&self) -> Option<Edition> {
        self.intent()
            .source
            .as_ref()
            .map(|r| r.edition)
            .filter(|&e| e != self.target.edition)
    }
    fn entering(&self) -> bool {
        self.target.edition == Edition::Advanced
            && self.intent().inventory.settings
            && (self.from().is_some() || self.origin == Origin::First)
    }
    fn keep(&self) -> bool {
        self.upgrade() || self.choice == Choice::Keep
    }
    fn recovery(&self) -> Recovery {
        recovery(&self.record.progress)
    }
}

fn recovery(progress: &records::phase::Progress) -> Recovery {
    use Phase::*;
    match progress.phase {
        TreesMoving | Copying | TreesCopied => Recovery::UndoCopy,
        RootsReplacing => Recovery::UndoMigration,
        SetupStarting | SetupAccepted if progress.result.is_none() => Recovery::ResolveChild,
        SetupAccepted | Committing | Checking | Complete => Recovery::FinishCommit,
        _ => Recovery::Reconcile,
    }
}

// List only installer-specific preserved material. No recursion or retained
// list. A warning about an older attempt must not block this attempt.
fn retained(home: &Folder, out: &mut dyn Output) {
    for dir in ["", "config", "uninstall", "logs"] {
        let child = (!dir.is_empty()).then_some(Path::new(dir));
        let _ = home.visit(child, |name| {
            if retained_name(dir, name) {
                let path = home.path().join(dir).join(name);
                say(out, M::Path(Location(&path.to_string_lossy())));
                say(out, M::AsideSafe);
            }
            Ok(true)
        });
    }
}

/// `app`, `runtime` or an earlier copy of either, kept by `Folder::preserve`.
fn kept_tree(name: &str) -> bool {
    name.rsplit_once(".retained-").is_some_and(|(base, token)| {
        token.len() == 32
            && token.bytes().all(|b| b.is_ascii_hexdigit())
            && (matches!(base, "app" | "runtime")
                || records::backup::Aside::parse(base).is_some_and(|a| a.tree()))
    })
}

fn retained_name(dir: &str, name: &str) -> bool {
    if kept_tree(name) {
        return false; // The next sweep takes it.
    }
    let token = |text: &str| text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let slot = |text: &str| token(text) || matches!(text.as_bytes(), [b'0'..=b'7']);
    if dir == "config"
        && (name
            .strip_prefix("state.sqlite.restore-")
            .and_then(|s| s.strip_suffix(".writing"))
            .is_some_and(slot)
            || name
                .strip_prefix("state.sqlite.displaced-")
                .is_some_and(slot))
    {
        return true;
    }
    let Some((base, tail)) = name.rsplit_once(".retained") else {
        return false;
    };
    let dated = tail
        .strip_prefix('-')
        .is_some_and(|v| token(v) || (v.len() == 14 && v.bytes().all(|b| b.is_ascii_digit())));
    if !dated && !tail.is_empty() && !tail.strip_prefix('.').is_some_and(slot) {
        return false;
    }
    let original = base.strip_suffix(".writing").unwrap_or(base);
    let relative = Path::new(dir).join(original);
    records::PUBLICATIONS
        .iter()
        .any(|n| relative == Path::new(n))
        || matches!(
            original,
            "app" | "runtime" | "accounts" | "advanced.migrating"
        )
        || original.starts_with(".restoring-")
        || original == records::TAG.replace('\\', "-")
        || records::backup::Aside::parse(original).is_some()
}
