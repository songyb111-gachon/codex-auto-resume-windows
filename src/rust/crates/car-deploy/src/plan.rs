//! The coordinator record's phase vocabulary. Each transition has an intent and a
//! completion checkpoint. Recovery re-observes the postcondition even after publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checkpoint {
    Intent,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    Locked,
    HomeProven,
    ChoicesSaved,
    HoldersChecked,
    StateReady,
    OriginalInventoryPublished,
    OriginalsSafe,
    PayloadValid,
    CopyPublished,
    BackupsSafe,
    ChildIdentified,
    ResultValidated,
    ObligationsRecorded,
    HealthChecked,
    Settled,
    ConfirmationMatches,
    OwnershipProven,
    NoBlockers,
    DefinitelyStopped,
    RetryRecorded,
    PluginResolved,
    DataResolved,
    ProgramsGone,
    EntryGone,
    ProvenanceRetired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Verified,
    IntentRecorded,
    Quiescing,
    Prepared,
    MovePlanned,
    TreesMoving,
    Copying,
    TreesCopied,
    RootsReplacing,
    SetupStarting,
    SetupAccepted,
    Committing,
    Checking,
    Complete,
    Confirm,
    VerifyOwner,
    CheckHolders,
    Stop,
    Unregister,
    ResolvePlugin,
    PurgeRemainder,
    RemovePrograms,
    RemoveEntry,
    FinishRemoval,
}

#[derive(Debug, Clone, Copy)]
pub struct Transition {
    pub before: Fact,
    pub phase: Phase,
    pub after: Fact,
}

pub struct Plan(pub &'static [Transition]);

macro_rules! phases {
    ($($before:ident => $action:ident => $after:ident),+ $(,)?) => {
        Plan(&[$(Transition{before: Fact::$before,phase:Phase::$action,after:Fact::$after}),+])
    }
}

pub const INSTALL: Plan = phases![
    Locked => Verified => HomeProven,
    HomeProven => IntentRecorded => ChoicesSaved,
    ChoicesSaved => Quiescing => HoldersChecked,
    HoldersChecked => Prepared => StateReady,
    StateReady => MovePlanned => OriginalInventoryPublished,
    OriginalInventoryPublished => TreesMoving => OriginalsSafe,
    OriginalsSafe => Copying => PayloadValid,
    PayloadValid => TreesCopied => CopyPublished,
    CopyPublished => RootsReplacing => BackupsSafe,
    BackupsSafe => SetupStarting => ChildIdentified,
    ChildIdentified => SetupAccepted => ResultValidated,
    ResultValidated => Committing => ObligationsRecorded,
    ObligationsRecorded => Checking => HealthChecked,
    HealthChecked => Complete => Settled,
];

pub const REMOVE: Plan = phases![
    Locked => Confirm => ConfirmationMatches,
    ConfirmationMatches => VerifyOwner => OwnershipProven,
    OwnershipProven => CheckHolders => NoBlockers,
    NoBlockers => Stop => DefinitelyStopped,
    DefinitelyStopped => Unregister => RetryRecorded,
    RetryRecorded => ResolvePlugin => PluginResolved,
    PluginResolved => PurgeRemainder => DataResolved,
    DataResolved => RemovePrograms => ProgramsGone,
    ProgramsGone => RemoveEntry => EntryGone,
    EntryGone => FinishRemoval => ProvenanceRetired,
];
