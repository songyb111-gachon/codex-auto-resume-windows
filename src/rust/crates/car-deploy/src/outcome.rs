//! Transaction exits. Setup's qualified successes are not transaction exit codes.
use crate::output::{Detail, Location, Message, Name, Revision, refusal};
use crate::request::{Refusal, Removal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupResult {
    Running,
    Unconfirmed,
    LeftStopped,
    StartedAgain,
}
impl TryFrom<i32> for SetupResult {
    type Error = i32;
    fn try_from(code: i32) -> Result<Self, i32> {
        match code {
            0 => Ok(Self::Running),
            2 => Ok(Self::Unconfirmed),
            4 => Ok(Self::LeftStopped),
            5 => Ok(Self::StartedAgain),
            other => Err(other),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Watcher {
    Running,
    Unconfirmed,
    PreviousFinishing,
    LeftStopped,
    StartedAgain,
}
#[derive(Clone, Copy, Debug)]
pub enum Success {
    Fresh { confirmed: bool },
    Existing(Revision, Watcher),
}
#[derive(Clone, Copy, Debug)]
pub enum Rollback {
    Restored,
    Unregistered,
    KeptNew,
    Partial,
    MoveFailed,
}

#[derive(Debug, Clone, Copy)]
pub enum RecordFault {
    Pending,
    Journal,
    MissingMoves,
    Move,
}

#[derive(Debug, Clone, Copy)]
pub enum Stage {
    First,
    Existing,
    Removal,
    /// Over what an installation that was cut short has left.
    Unfinished,
}
impl Stage {
    fn unchanged(self) -> Message<'static> {
        match self {
            Self::Unfinished => Message::RetrySetup,
            Self::First => Message::NoInstall,
            Self::Existing => Message::Unchanged,
            Self::Removal => Message::NoRemoval,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Start<'a> {
    Refused(Name<'a>, i32),
    NoAnswer(Name<'a>, i32),
}
impl<'a> Start<'a> {
    pub(crate) fn diagnostic(self) -> Message<'a> {
        match self {
            Self::Refused(name, code) => refusal(name, code),
            Self::NoAnswer(name, code) => Message::NoAnswer(name, code),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Failure<'a> {
    Windows,
    MissingPayload,
    MissingCodex,
    Unsupported,
    InvalidLocation,
    MissingCore(Stage),
    MissingWatcher(Location<'a>, Name<'a>, Stage),
    Unresolved {
        removal: bool,
    },
    /// The folder, and what in it an installation would have taken.
    Unclaimed(Location<'a>, &'a [String]),
    Second(Location<'a>),
    Unverified(Location<'a>),
    NoRuntime(Location<'a>),
    StopUnconfirmed,
    Blocked,
    StopFailed,
    StopNotAsked,
    RemovalIncomplete,
    RemovalRecord,
    Plugin,
    Market,
    StateHeld,
    StateChanged(Location<'a>),
    ProgramsHeld {
        runtime_kept: bool,
    },
    Entry,
    Leftover(Location<'a>),
    CopyFirst,
    CopyRestored,
    CopyPartial,
    SetupFirst,
    SetupReplaced,
    Setup,
    Restart,
    LostCore {
        restoring: bool,
        upgrade: bool,
    },
    Rollback(Rollback),
    Problems,
    Conversion,
    Disarm(Location<'a>),
    InvalidRecord(RecordFault),
    InvalidPayload(Location<'a>),
    EngineStart(Start<'a>, Stage),
    RootReplacement(Name<'a>, Detail<'a>),
    RemovalStart,
    InterruptedPick(Detail<'a>),
    InterruptedRemoval(Location<'a>),
    PreviousRunning,
    CannotRestore,
}

#[derive(Debug, Clone, Copy)]
pub enum Outcome<'a> {
    Installed(Success, Option<Detail<'a>>),
    Removed(Removal, Location<'a>, bool),
    Refused(Refusal<'a>),
    Failed(Failure<'a>),
}
impl<'a> Outcome<'a> {
    pub fn code(self) -> i32 {
        match self {
            Self::Installed(..) | Self::Removed(..) => 0,
            Self::Refused(r) => r.code(),
            Self::Failed(_) => 1,
        }
    }
    pub fn needs_repair(self) -> bool {
        use Failure::*;
        match self {
            Self::Installed(_, Some(_)) => true,
            Self::Installed(Success::Fresh { confirmed }, _) => !confirmed,
            Self::Installed(Success::Existing(_, w), _) => {
                matches!(w, Watcher::Unconfirmed | Watcher::PreviousFinishing)
            }
            Self::Removed(..) | Self::Refused(_) => false,
            Self::Failed(reason) => !matches!(
                reason,
                Windows
                    | MissingPayload
                    | MissingCodex
                    | Unsupported
                    | InvalidLocation
                    | MissingCore(_)
                    | MissingWatcher(..)
                    | Unresolved { .. }
                    | EngineStart(..)
                    | StopNotAsked
                    | StopFailed
                    | Unclaimed(..)
                    | Second(_)
                    | Unverified(_)
                    | Blocked
                    | StopUnconfirmed
                    | CopyRestored
                    | Conversion
                    | Disarm(_)
                    | InvalidPayload(_)
                    | Rollback(self::Rollback::Restored)
            ),
        }
    }
    pub fn last(self) -> Vec<Message<'a>> {
        use Message::*;
        match self {
            Self::Refused(r) => r.messages(),
            Self::Failed(f) => f.last(),
            Self::Removed(Removal::Purge, ..) => vec![Blank, Purged, Conversations],
            Self::Removed(Removal::Keep, path, saved) => {
                let mut lines = vec![Blank, Removed, KeptAt(path)];
                if saved {
                    lines.extend([Sealed, PurgeLater]);
                }
                lines.push(Conversations);
                lines
            }
            Self::Installed(result, problem) => {
                let summary = problem.map_or(Healthy, DoctorProblem);
                let mut lines = vec![Blank];
                let state = match result {
                    Success::Fresh { confirmed } => {
                        lines.push(if confirmed { Running } else { Installed });
                        if confirmed {
                            Watcher::Running
                        } else {
                            Watcher::Unconfirmed
                        }
                    }
                    Success::Existing(revision, state) => {
                        lines.push(match revision {
                            Revision::Repair => Repaired,
                            Revision::Update => Updated,
                        });
                        match state {
                            Watcher::LeftStopped => lines.extend([
                                LeftStopped(revision),
                                PreviouslyStopped,
                                StartInDashboard,
                            ]),
                            Watcher::StartedAgain => lines.push(Unexpected(revision)),
                            _ => {}
                        }
                        state
                    }
                };
                match state {
                    Watcher::Unconfirmed => lines.extend([Unconfirmed, StartWatcher]),
                    Watcher::PreviousFinishing => lines.extend([Finishing, NotForced, AfterStop]),
                    Watcher::Running | Watcher::StartedAgain => lines.push(summary),
                    Watcher::LeftStopped => {}
                }
                lines.extend([Blank, ToChange, StartMenu]);
                lines
            }
        }
    }
}

impl<'a> Failure<'a> {
    pub(crate) fn last(self) -> Vec<Message<'a>> {
        use Message::*;
        match self {
            Self::Windows => vec![WindowsOnly],
            Self::MissingPayload => vec![MissingPayload],
            Self::MissingCodex => vec![MissingCodex, RunCodex],
            Self::Unsupported => vec![NoPluginSupport],
            Self::InvalidLocation => vec![Unclaimed],
            Self::Unresolved { removal } => {
                vec![Unresolved(Name(if removal {
                    "removed"
                } else {
                    "installed"
                }))]
            }
            Self::MissingCore(stage) => vec![
                MissingCore,
                GoneFromPayload,
                stage.unchanged(),
                Unsigned,
                SigningLink,
            ],
            Self::MissingWatcher(path, name, stage) => vec![
                WatcherPayload(path),
                Incomplete(name, Detail("this installer came with it")),
                stage.unchanged(),
                Unsigned,
                SigningLink,
            ],
            Self::Unclaimed(home, names) => {
                let mut lines = vec![Unclaimed, Path(home)];
                lines.extend(names.iter().map(|name| Child(Name(name))));
                lines.extend([WouldMove, EmptyLocation, BrokenInstall]);
                lines
            }
            Self::Second(home) => vec![Second, OtherHome(home)],
            Self::Unverified(home) => vec![
                ForeignRemoval,
                Path(home),
                NeverClaimed,
                DifferentLocation,
                SetHome,
            ],
            Self::NoRuntime(home) => vec![MissingRuntime, Looked(home)],
            Self::StopUnconfirmed => vec![CannotConfirmStop],
            Self::Blocked => vec![CloseHolder],
            Self::StopFailed => vec![CannotStop, WaitAndRetry],
            Self::StopNotAsked => vec![CannotAskStop],
            Self::RemovalIncomplete => vec![RuntimeKeptIndented],
            Self::RemovalRecord => vec![CannotRecordRemoval],
            Self::Plugin | Self::Market => vec![RuntimeKept],
            Self::StateHeld => vec![CloseAndRemove],
            Self::StateChanged(path) => vec![StateHeld, Path(path)],
            Self::ProgramsHeld { runtime_kept } => {
                let mut lines = vec![CloseApp, AlreadyStopped];
                if runtime_kept {
                    lines.push(RuntimeKept);
                }
                lines
            }
            Self::Entry => vec![Retry],
            Self::Leftover(path) => vec![RemoveFailed(path)],
            Self::CopyFirst => vec![FirstFailed, RetryInstaller],
            Self::CopyRestored => vec![OldIntact, RetryInstaller],
            Self::CopyPartial => vec![AsideKept, RetryInstaller],
            Self::SetupFirst => vec![SetupFailed, NotWatching, RetrySetup],
            Self::SetupReplaced => vec![SetupFailed, AlreadyReplaced, RetrySetup],
            Self::Setup => vec![SetupFailed],
            Self::Restart => vec![RestartFailed, StartOrRetry],
            Self::LostCore { restoring, upgrade } => {
                let mut lines = vec![GoneFromCopy];
                if restoring {
                    lines.push(PuttingBack);
                } else if upgrade {
                    lines.extend([ReplacedAlready, RetrySetup]);
                } else {
                    lines.push(CopiedOnly);
                }
                lines.extend([Unsigned, SigningLink]);
                lines
            }
            Self::Rollback(Rollback::Restored) => vec![Restored],
            Self::Rollback(Rollback::Unregistered) => vec![NotRegistered],
            Self::Rollback(Rollback::KeptNew) => vec![KeptNew, RepairAgain],
            Self::Problems => vec![Blank, Problems],
            Self::Conversion => vec![CannotConvert],
            Self::Disarm(path) => vec![
                CannotDisarm,
                BeforeTurnOn,
                DeleteSettings(path),
                OnlySettings,
            ],
            Self::RemovalStart => vec![CannotRemove],
            Self::Rollback(Rollback::MoveFailed) => vec![KeptInPlace, RetryInstaller],
            Self::Rollback(Rollback::Partial) => vec![RestoreFailed, RegisteredAgain],
            Self::InvalidRecord(fault) => match fault {
                RecordFault::Pending => vec![BadPending],
                RecordFault::Journal => vec![BadJournal, PreserveJournal],
                RecordFault::MissingMoves => vec![MissingMoves],
                RecordFault::Move => vec![BadMove],
            },
            Self::InvalidPayload(path) => vec![Payload(path)],
            Self::EngineStart(why, stage) => {
                vec![why.diagnostic(), stage.unchanged(), Unsigned, SigningLink]
            }
            Self::RootReplacement(name, reason) => vec![RootFailed(name, reason)],
            Self::InterruptedPick(reason) => vec![Message::Failure(reason)],
            Self::InterruptedRemoval(path) => vec![InterruptedRemoval(path)],
            Self::PreviousRunning => vec![PreviousStillRunning],
            Self::CannotRestore => vec![CannotRestore],
        }
    }
}
