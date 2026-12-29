//! Transaction exits. Setup's qualified successes are not transaction exit codes.
use crate::output::{Detail, Location, Message, Revision};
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
}

#[derive(Debug, Clone, Copy)]
pub enum Failure<'a> {
    Windows,
    MissingPayload,
    MissingCodex,
    Unsupported,
    MissingCore,
    Unclaimed(Location<'a>),
    Second(Location<'a>),
    Unverified(Location<'a>),
    NoRuntime(Location<'a>),
    StopUnconfirmed,
    Blocked,
    StopFailed,
    RemovalRecord,
    Plugin,
    Market,
    StateHeld,
    ProgramsHeld,
    Entry,
    Leftover(Location<'a>),
    CopyFirst,
    CopyRestored,
    CopyPartial,
    SetupFirst,
    SetupReplaced,
    Rollback(Rollback),
    Problems,
    Conversion,
    Disarm(Location<'a>),
    // The originating stage has already emitted its detailed diagnostic.
    InvalidRecord,
    InvalidPayload,
    EngineStart,
    RootReplacement,
    RemovalStart,
    InterruptedPick,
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
                    | MissingCore
                    | Unclaimed(_)
                    | Second(_)
                    | Unverified(_)
                    | Blocked
                    | StopUnconfirmed
                    | CopyRestored
                    | Conversion
                    | Disarm(_)
                    | InvalidPayload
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
    fn last(self) -> Vec<Message<'a>> {
        use Message::*;
        match self {
            Self::Windows => vec![WindowsOnly],
            Self::MissingPayload => vec![MissingPayload],
            Self::MissingCodex => vec![MissingCodex, RunCodex],
            Self::Unsupported => vec![NoPluginSupport],
            Self::MissingCore => vec![MissingCore, GoneFromPayload],
            Self::Unclaimed(home) => vec![
                Unclaimed,
                Path(home),
                WouldMove,
                EmptyLocation,
                BrokenInstall,
            ],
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
            Self::RemovalRecord => vec![CannotRecordRemoval],
            Self::Plugin | Self::Market => vec![RuntimeKept],
            Self::StateHeld => vec![CloseAndRemove],
            Self::ProgramsHeld => vec![CloseApp, AlreadyStopped, RuntimeKept],
            Self::Entry => vec![Retry],
            Self::Leftover(path) => vec![RemoveFailed(path)],
            Self::CopyFirst => vec![FirstFailed, RetryInstaller],
            Self::CopyRestored => vec![OldIntact, RetryInstaller],
            Self::CopyPartial => vec![AsideKept, RetryInstaller],
            Self::SetupFirst => vec![SetupFailed, NotWatching, RetrySetup],
            Self::SetupReplaced => vec![SetupFailed, AlreadyReplaced, RetrySetup],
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
            Self::Rollback(Rollback::Partial)
            | Self::InvalidRecord
            | Self::InvalidPayload
            | Self::EngineStart
            | Self::RootReplacement
            | Self::InterruptedPick => vec![],
        }
    }
}
