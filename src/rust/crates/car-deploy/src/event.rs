//! Questions for later adapters. Absence is Ok(None). An unreadable answer is never absence.
use crate::output::Line;
use crate::plan::{Checkpoint, Phase};
use crate::records::journal::Stamp;
use crate::request::{Edition, ObservedHome, Removal};
use std::time::Duration;

pub const CORE_ANSWER_LIMIT: Duration = Duration::from_secs(180);
pub const SETUP_ANSWER_LIMIT: Duration = Duration::from_secs(240);
pub const CODEX_LIMIT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    Denied,
    Changed,
    Invalid,
    TimedOut,
    System(i32),
}
pub type Answer<T> = Result<T, Unreadable>;

/// Bound to both the pinned folder and the acquiring thread's lock lifetime.
pub struct VerifiedHome<'a> {
    pub(crate) root: String,
    pub(crate) home: Option<&'a dyn crate::home::Home>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record {
    Owner,
    Claim,
    Pending,
    Choice,
    AppTag,
    Moves,
    Phase,
    Removing,
    Pick,
    SignIn,
    Edition,
}
pub trait Files {
    fn observed_home(&self) -> Answer<Option<ObservedHome<'_>>>;
    fn record(&self, record: Record) -> Answer<Option<&[u8]>>;
    fn ordinary_payload(&self) -> Answer<bool>;
    fn publish(&mut self, home: &VerifiedHome, record: Record, bytes: &[u8]) -> Answer<()>;
    fn retire(&mut self, home: &VerifiedHome, record: Record) -> Answer<()>;
}
pub trait Registry {
    fn owns_removal_entry(&self, home: &VerifiedHome, edition: Edition) -> Answer<bool>;
    fn sign_in_enabled(&self, home: &VerifiedHome) -> Answer<bool>;
    fn forget_entry(&mut self, home: &VerifiedHome, edition: Edition) -> Answer<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    pub pid: u32,
    pub created: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Watcher,
    Dashboard,
    Plugin,
    Holder,
}
pub trait Processes {
    fn occupants(
        &self,
        home: &VerifiedHome,
        role: Role,
        visit: &mut dyn FnMut(Identity),
    ) -> Answer<()>;
    fn still_running(&self, who: Identity) -> Answer<bool>;
    fn request_close(&mut self, home: &VerifiedHome, who: Identity) -> Answer<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineRole {
    Claim,
    Verify,
    Stop,
    WatcherRunning,
    PrepareChange,
    Convert {
        schema: u8,
    },
    Enter(Edition),
    Setup {
        keep: bool,
        skip_startup: bool,
        stopped: bool,
        from: Option<Edition>,
    },
    Doctor,
    Shortcut {
        make: bool,
    },
    /// Run the existing combined stop-and-unregister command in English,
    /// with KEEP_ENTRY_ENV=1 in the child only. A missing exit is an error.
    Uninstall(Removal),
    RemoveEntry,
}
#[derive(Clone, Copy)]
pub enum EngineSource<'a> {
    /// The only installed command allowed before verify-home answers.
    Verifier(&'a car_platform::deployment::Folder),
    Archive,
    Installed(&'a VerifiedHome<'a>),
    /// The version that is being left, where this moment's move has put its program folder.
    Aside(&'a VerifiedHome<'a>, Stamp),
}
pub trait Engine {
    fn run(
        &mut self,
        source: EngineSource<'_>,
        role: EngineRole,
        output: &mut dyn Output,
    ) -> Answer<i32>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginCommand {
    Support,
    ListPlugins,
    ListAll,
    ListMarkets,
    AddMarket,
    RemoveMarket,
    Add,
    Remove,
}
pub trait Codex {
    fn trusted(&self) -> Answer<bool>;
    fn ask(
        &mut self,
        home: &VerifiedHome,
        command: PluginCommand,
        output: &mut dyn Output,
    ) -> Answer<i32>;
}
pub trait Clock {
    fn elapsed(&self) -> Answer<Duration>;
    fn timestamp(&self) -> Answer<u64>;
}

#[derive(Debug)]
pub enum Event {
    Line(Line),
    Boundary(Phase, Checkpoint),
}
pub trait Output {
    fn emit(&mut self, event: Event) -> Answer<()>;
}

#[cfg(test)]
mod scripted;
