//! Private checkpoints live alongside the v1 journal. No older program
//! needs this record to protect a tree. Never let it replace the journal.
use super::backup::{Inventory, Migration};
use super::journal::Stamp;
use super::pick::Pick;
use super::{Fault, Pending, Result, Store, legal};
use crate::outcome::SetupResult;
use crate::plan::{Checkpoint, INSTALL, Phase, Plan, REMOVE};
use crate::request::{Desktop, Edition, Operation};

mod codec;
pub const PHASE: &str = ".codex-auto-resume-deploy";
const LIMIT: u32 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub edition: Edition,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub transaction: u128,
    pub user: String,
    pub created: u64,
    pub request: String,
    pub home: String,
    pub source: Option<Release>,
    pub target: Option<Release>,
    pub operation: Operation,
    pub desktop: Desktop,
    pub skip_startup: bool,
    pub answered: bool,
    pub running: bool,
    pub stamp: Stamp,
    pub inventory: Inventory,
}
impl Intent {
    fn plan(&self) -> Plan {
        if matches!(self.operation, Operation::Remove(_)) {
            REMOVE
        } else {
            INSTALL
        }
    }
    fn validate(&self) -> Result<()> {
        use Operation::*;
        let source = self.source.as_ref().map(|r| r.edition);
        let target = self.target.as_ref().map(|r| r.edition);
        let matches = match self.operation {
            Install(to) => source.is_none() && target == Some(to),
            Repair(to) | Update(to) => source == Some(to) && source == target,
            ToStandard { .. } => {
                source == Some(Edition::Advanced) && target == Some(Edition::Standard)
            }
            ToAdvanced => source == Some(Edition::Standard) && target == Some(Edition::Advanced),
            Remove(_) => target.is_none(),
        };
        if !matches
            || self.transaction == 0
            || self.created == 0
            || !self.user.starts_with("S-1-")
            || self.user.len() > 192
            || !self.user[4..]
                .bytes()
                .all(|b| b == b'-' || b.is_ascii_digit())
            || self.request.len() != 64
            || !self.request.bytes().all(|b| b.is_ascii_hexdigit())
            || self.home.len() != 25
            || !self.home.bytes().enumerate().all(|(i, b)| {
                if i == 8 {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
        {
            return Err(Fault::Damaged);
        }
        for r in self.source.iter().chain(self.target.iter()) {
            if r.version.len() > 256 || !legal(&r.version) {
                return Err(Fault::Damaged);
            }
        }
        // A missing old manifest still admits a full repair. A new payload needs a version.
        if self.target.as_ref().is_some_and(|r| r.version.is_empty()) {
            return Err(Fault::Damaged);
        }
        let inv = &self.inventory;
        if inv.asides.len() > 4096
            || (inv.uninstaller.is_some() && !inv.uninstall_folder)
            || inv
                .asides
                .windows(2)
                .any(|pair| pair[0].name() >= pair[1].name())
        {
            return Err(Fault::Damaged);
        }
        Ok(())
    }

    /// Pending has no checksum. Do not use a syntactically valid prefix as
    /// proof that this transaction still has the expected installation.
    pub fn matches_pending(&self, pending: &Pending) -> bool {
        self.source.as_ref().is_some_and(|r| {
            r.version == pending.version() && pending.origin == super::Origin::Existing(r.edition)
        })
    }
}

pub use crate::event::Identity as Child;

/// Phase and checkpoint determine the previous completion and next intent
/// via INSTALL or REMOVE. The removal phase is also its retry stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub phase: Phase,
    pub checkpoint: Checkpoint,
    pub child: Option<Child>,
    pub result: Option<SetupResult>,
    pub stop_requested: bool,
    pub owed_start: bool,
    pub conversion_possible: bool,
    pub registration_due: bool,
    pub deletion_due: bool,
    pub cleanup_due: bool,
    pub pending: bool,
    pub tagged: bool,
    pub removing: bool,
    pub migration: Migration,
    pub pick: Option<Pick>,
    pub(crate) evidence: Option<Snapshot>,
    pub(crate) removal: Option<RemovalProof>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemovalProof {
    /// Only comparisons. No persisted string is ever opened as a path.
    pub root: String,
    pub members: [String; 11],
    pub marked: [bool; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub root: String,
    pub manifests: [String; 2],
    pub accounts: String,
    pub staged: bool,
    pub fresh: bool,
    pub returning: bool,
    pub trees: [String; 2],
    pub roots: [String; 3],
    pub legacy: bool,
    pub keep: bool,
    pub finishing: bool,
    pub rollback: Undo,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Undo {
    Forward,
    Reversing,
    Registering,
    Registered,
    Unconfirmed,
    /// The new version stays. Nothing returns to the previous one from here.
    Kept,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coordinator {
    pub intent: Intent,
    pub progress: Progress,
}
impl Coordinator {
    pub fn begin(intent: Intent) -> Result<Self> {
        intent.validate()?;
        let progress = Progress {
            phase: intent.plan().0[0].phase,
            checkpoint: Checkpoint::Intent,
            child: None,
            result: None,
            stop_requested: false,
            owed_start: false,
            conversion_possible: false,
            registration_due: false,
            deletion_due: false,
            cleanup_due: false,
            pending: false,
            tagged: false,
            removing: false,
            migration: Migration::default(),
            pick: None,
            evidence: None,
            removal: None,
        };
        Ok(Self { intent, progress })
    }

    pub(crate) fn position(&self) -> Result<usize> {
        let p = &self.progress;
        let index = self
            .intent
            .plan()
            .0
            .iter()
            .position(|v| v.phase == p.phase)
            .ok_or(Fault::Damaged)?;
        Ok(index * 2 + usize::from(p.checkpoint == Checkpoint::Completed))
    }

    fn validate(&self) -> Result<()> {
        self.intent.validate()?;
        let p = &self.progress;
        let _ = self.position()?;
        let accepted = matches!(
            p.phase,
            Phase::Committing | Phase::Checking | Phase::Complete
        ) || (p.phase == Phase::SetupAccepted
            && p.checkpoint == Checkpoint::Completed);
        if p.removal.is_some()
            && (!matches!(self.intent.operation, Operation::Remove(_)) || p.evidence.is_some())
        {
            return Err(Fault::Damaged);
        }
        if p.result.is_some() != accepted
            || p.child.is_some_and(|c| c.pid == 0 || c.created == 0)
            || (p.phase == Phase::SetupStarting
                && p.checkpoint == Checkpoint::Completed
                && p.child.is_none())
            || (p.deletion_due
                && !matches!(
                    self.intent.operation,
                    Operation::ToStandard {
                        delete_accounts: true
                    }
                ))
        {
            return Err(Fault::Damaged);
        }
        if let Some(pick) = &p.pick
            && self
                .intent
                .source
                .as_ref()
                .is_none_or(|r| r.version != pick.installed())
        {
            return Err(Fault::Damaged);
        }
        Ok(())
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        codec::encode(self)
    }
    pub fn read(bytes: &[u8]) -> Result<Self> {
        codec::decode(bytes)
    }
    fn follows(&self, old: &Self) -> Result<()> {
        let previous = old.position()?;
        let position = self.position()?;
        if self.intent != old.intent
            || self.progress.removal != old.progress.removal
            || !(previous..=previous + 1).contains(&position)
            || old
                .progress
                .result
                .is_some_and(|v| self.progress.result != Some(v))
        {
            return Err(Fault::Damaged);
        }
        Ok(())
    }
}

impl Store<'_> {
    pub fn coordinator(&self) -> Result<Option<Coordinator>> {
        let Some((bytes, _)) = self.home.read(PHASE, LIMIT)? else {
            return Ok(None);
        };
        let record = Coordinator::read(&bytes)?;
        if record.intent.home != self.home.identity()? {
            return Err(Fault::Damaged);
        }
        Ok(Some(record))
    }
    /// Commit intent before acting, completion before the next intent.
    /// An in-phase update can record a child or an outstanding obligation.
    pub fn checkpoint(&self, next: &Coordinator) -> Result<()> {
        let bytes = next.bytes()?;
        if next.intent.home != self.home.identity()? {
            return Err(Fault::Damaged);
        }
        let old = self.coordinator()?;
        if let Some(old) = &old {
            let previous = &old.intent;
            if old.progress.phase == Phase::Verified && next.position()? == 0 {
                if previous.user != next.intent.user
                    || previous.created != next.intent.created
                    || previous.request != next.intent.request
                    || previous.target != next.intent.target
                    || previous.skip_startup != next.intent.skip_startup
                    || old.progress.pending
                    || old.progress.child.is_some()
                    || self.journal()?.is_some()
                {
                    return Err(Fault::Damaged);
                }
            } else {
                next.follows(old)?;
            }
        } else if next.position()? != 0 {
            return Err(Fault::Damaged);
        }
        // Commit retires v1 before deleting approved accounts. A second
        // publication in this phase records what remains after that retirement.
        let committing = |c: &Coordinator| {
            c.progress.phase == Phase::Committing && c.progress.checkpoint == Checkpoint::Intent
        };
        if !(old.as_ref().is_some_and(committing)
            && committing(next)
            && !next.progress.cleanup_due
            && self.journal()?.is_none())
        {
            self.require_journal(next)?;
        }
        self.home.write(PHASE, &bytes, old.is_some())?;
        Ok(())
    }

    fn require_journal(&self, next: &Coordinator) -> Result<()> {
        use Phase::*;
        let p = &next.progress;
        let completed = p.checkpoint == Checkpoint::Completed;
        let copied = match p.phase {
            MovePlanned if completed => false,
            TreesMoving | Copying => false,
            TreesCopied => completed,
            RootsReplacing | SetupStarting | SetupAccepted => true,
            Committing if !completed => true,
            _ => return Ok(()),
        };
        let inv = &next.intent.inventory;
        if !inv.app && !inv.runtime {
            return Ok(());
        }
        let journal = self.journal()?.ok_or(Fault::Damaged)?;
        let trees = journal.trees();
        if journal.copied() != Some(copied)
            || journal.stamp() != next.intent.stamp
            || trees.contains(&super::journal::Tree::App) != inv.app
            || trees.contains(&super::journal::Tree::Runtime) != inv.runtime
        {
            return Err(Fault::Damaged);
        }
        Ok(())
    }

    /// Retire the shared sweeper interlock only after setup acceptance or
    /// during confirmed program removal. Never sweep on a parse failure.
    pub(crate) fn save_undo(&self, record: &Coordinator) -> Result<()> {
        let mut old = self.coordinator()?.ok_or(Fault::Damaged)?;
        let next = record
            .progress
            .evidence
            .as_ref()
            .ok_or(Fault::Damaged)?
            .rollback;
        let proof = old.progress.evidence.as_mut().ok_or(Fault::Damaged)?;
        use Undo::*;
        if !matches!(
            (proof.rollback, next),
            (Forward, Reversing | Kept)
                | (Reversing, Registering)
                | (Registering, Registered | Unconfirmed)
        ) {
            return Err(Fault::Damaged);
        }
        proof.rollback = next;
        if &old != record {
            return Err(Fault::Damaged);
        }
        self.home.write(PHASE, &record.bytes()?, true)?;
        Ok(())
    }
    pub fn retire_journal(&self) -> Result<()> {
        let phase = self.coordinator()?.ok_or(Fault::Damaged)?;
        if !matches!(
            phase.progress.phase,
            Phase::Committing | Phase::RemovePrograms
        ) || phase.progress.child.is_some()
        {
            return Err(Fault::Damaged);
        }
        // A removal asks nothing of it, so one that cannot be read goes too.
        if phase.progress.phase == Phase::RemovePrograms || self.journal()?.is_some() {
            self.home.retire(super::journal::JOURNAL)?;
        }
        Ok(())
    }

    /// Called after re-observing the final postcondition. An owed start
    /// survives only in the existing, version-matched pending protocol.
    /// A pick made since the commit is another installer's, and settled after this.
    pub fn finish(&self) -> Result<()> {
        let Some(record) = self.coordinator()? else {
            return Ok(());
        };
        let p = &record.progress;
        if p.checkpoint != Checkpoint::Completed
            || !matches!(p.phase, Phase::Complete | Phase::FinishRemoval)
            || p.child.is_some()
            || p.registration_due
            || p.cleanup_due
            || p.deletion_due
            || self.journal()?.is_some()
        {
            return Err(Fault::Damaged);
        }
        if p.owed_start {
            let target = record.intent.target.as_ref().ok_or(Fault::Damaged)?;
            if super::pending(self.home, &target.version)? != super::State::OwedStart {
                return Err(Fault::Damaged);
            }
        }
        self.home.retire(PHASE)
    }
}
