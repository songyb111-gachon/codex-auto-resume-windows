//! What a run finds of one that was cut short, and what it makes of it. The archive and the way in may be others than
//! then: whoever comes next settles what was left, and only then does what was asked of it.
use super::*;
use crate::request::{Flags, Refusal};
use records::journal::Stamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::forward) enum Is {
    /// No record, or one that an installer without it has finished over.
    Nothing,
    /// Of this very archive, asked for in the same words.
    Same,
    /// Of another archive, or asked for in another way.
    Other,
    /// Of another folder or another account.
    Moved,
    /// Of a removal.
    Removal,
    /// Written by a later version, or damaged.
    Unread,
}
#[derive(Debug, PartialEq, Eq)]
pub(in crate::forward) struct Left {
    pub(in crate::forward) is: Is,
    pub(in crate::forward) record: Option<Coordinator>,
}
impl Left {
    pub(in crate::forward) fn whole(&self, home: &Folder) -> bool {
        self.record
            .as_ref()
            .is_some_and(|c| moved::complete(home, c).unwrap_or(false))
    }
    pub(in crate::forward) fn phase(&self) -> Option<Phase> {
        self.record.as_ref().map(|c| c.progress.phase)
    }
}

/// None where the file is there and cannot say what it is for. One that is only held says so.
fn read<T>(answer: std::result::Result<T, Fault>) -> Result<Option<T>> {
    match answer {
        Err(Fault::Damaged | Fault::Newer(_)) => Ok(None),
        other => Ok(Some(other?)),
    }
}

pub(in crate::forward) fn look(
    home: &Folder,
    archive: &Folder,
    origin: &request::Origin<'_>,
    flags: &Flags<'_>,
    out: &mut dyn Output,
) -> Result<Left> {
    let found = |is, record| Ok(Left { is, record });
    let bytes = match read(home.read(PHASE, 2 * 1024 * 1024))? {
        None => return found(Is::Unread, None),
        Some(None) => return found(Is::Nothing, None),
        Some(Some((bytes, _))) => bytes,
    };
    let Some(saved) = read(Coordinator::read(&bytes))? else {
        return found(Is::Unread, None);
    };
    let Some(target) = &saved.intent.target else {
        return found(Is::Removal, Some(saved));
    };
    if saved.progress.evidence.is_none() && saved.progress.phase != Verified {
        return found(Is::Unread, None);
    }
    if moved::changed(home, &saved)? {
        // What was approved there is not asked here.
        if flags.destructive() {
            say(
                out,
                M::MovedHome(crate::output::Version(&target.version), target.edition),
            );
            return Err(crate::forward::Stop::new(Some(Recovery::Reconcile), None));
        }
        return found(Is::Moved, Some(saved));
    }
    if moved::superseded(home, &saved)? {
        return found(Is::Nothing, None);
    }
    let same = version(archive).as_ref() == Some(&target.version)
        && edition(archive).ok() == Some(target.edition)
        && flags.binding(origin) == saved.intent.request;
    found(if same { Is::Same } else { Is::Other }, Some(saved))
}

/// Whether anything here still waits to be settled.
pub(super) fn remains(home: &Folder) -> Result<bool> {
    for name in [PHASE, JOURNAL, PICK] {
        if home.inspect(Path::new(name))?.is_some() {
            return Ok(true);
        }
    }
    // Beside a whole installation of this layout the copies are what a finished
    // update could not remove. Anything else may still need them.
    if links(home)?.is_empty() && !home::payload(home)? {
        for name in ROOTS.map(RootFile::backup).iter() {
            if home.inspect(Path::new(name))?.is_some() {
                return Ok(true);
            }
        }
        return Ok(home.inspect(Path::new(SETTINGS_BACKUP))?.is_some());
    }
    Ok(false)
}

/// Settling changes what this run was told of the installation, so that is compared with what is there before it.
pub(super) fn as_it_was_told(
    home: &Folder,
    origin: &request::Origin<'_>,
    out: &mut dyn Output,
) -> Result<()> {
    let (request::Origin::Script { expected, .. } | request::Origin::Setup { expected }) = origin;
    let Some(expected) = expected else {
        return Ok(());
    };
    if expected.matches(&Seen::of(home, expected.pending.is_some())?.observed()) {
        return Ok(());
    }
    Err(end(out, Outcome::Refused(Refusal::Changed)))
}

/// Whether the record speaks of trees that an older installer has dealt with since: one that began a move of its own,
/// or took the whole installation away.
pub(super) fn over(home: &Folder, store: &Store<'_>, record: &Coordinator) -> Result<bool> {
    let (i, p) = (&record.intent, &record.progress);
    if let Some(Some(journal)) = read(store.journal())? {
        return Ok(p.phase == Verified || journal.stamp() != i.stamp);
    }
    // Before the pending line only an installation that was there can have been taken away.
    let had = p.pending || i.inventory.app || i.inventory.runtime;
    if !had || home.inspect(Path::new(JOURNAL))?.is_some() {
        return Ok(false);
    }
    let here = store.inventory()?;
    Ok(!here.app
        && !here.runtime
        && here.asides.iter().all(|aside| aside.stamp() != i.stamp)
        && home.inspect(Path::new(records::PENDING))?.is_none())
}

/// A file that cannot be read decides nothing. What it was for is told by the record of that run, or by the trees.
pub(super) fn unreadable(
    home: &Folder,
    store: &Store<'_>,
    record: Option<&Coordinator>,
    written: &str,
) -> Result<()> {
    if read(store.pick())?.is_none() {
        home.preserve(Path::new(PICK))?;
    }
    if record.is_some() && read(records::pending(home, ""))?.is_none() {
        Records::retire(home, records::PENDING)?;
    }
    let here = home.path().to_str().ok_or(Fault::Damaged)?;
    let publish = |bytes: &[u8]| -> Result<()> {
        // A cut in this very write has left its part, and no other publication has been cleared yet.
        home.discard(JOURNAL)?;
        home.write(JOURNAL, bytes, true)?;
        Ok(())
    };
    let bytes = read(home.read(JOURNAL, 1024 * 1024))?;
    let there = bytes != Some(None);
    if let Some(Some((bytes, _))) = bytes
        && let Some(ours) = read(Journal::rebased(&bytes, here))?
    {
        // It names only the two trees and one stamp, whatever folder they were in.
        return ours.map_or(Ok(()), |bytes| publish(&bytes));
    }
    let plan = match record {
        Some(record) => planned(record, there),
        None if there => named(home, store)?,
        None => None,
    };
    match plan {
        Some((stamp, trees, copied)) => {
            publish(&Journal::new(stamp, &trees, written, copied)?.bytes(here)?)
        }
        None if !there => Ok(()),
        None if record.is_some() => Ok(Records::retire(home, JOURNAL)?),
        None => Ok(home.preserve(Path::new(JOURNAL))?),
    }
}

type Plan = (Stamp, Vec<Tree>, bool);

/// The journal that belongs to this record.
fn planned(record: &Coordinator, there: bool) -> Option<Plan> {
    let (i, p) = (&record.intent, &record.progress);
    let completed = p.checkpoint == Checkpoint::Completed;
    let back = p
        .evidence
        .as_ref()
        .is_some_and(|e| matches!(e.rollback, Undo::Forward | Undo::Reversing));
    let copied = match p.phase {
        TreesMoving | Copying => false,
        TreesCopied => completed,
        RootsReplacing | SetupStarting | SetupAccepted => true,
        Committing if there && !completed => true,
        _ => return None,
    };
    let trees: Vec<_> = [
        (Tree::App, i.inventory.app),
        (Tree::Runtime, i.inventory.runtime),
    ]
    .into_iter()
    .filter_map(|(tree, was)| was.then_some(tree))
    .collect();
    (back && !trees.is_empty()).then_some((i.stamp, trees, copied))
}

/// The one move that the names here can still tell of, where the program folder is not whole without it.
fn named(home: &Folder, store: &Store<'_>) -> Result<Option<Plan>> {
    let source = match read(records::pending(home, ""))? {
        Some(State::Interrupted(p, _)) if matches!(p.origin, Origin::Existing(_)) => {
            Some(p.version().to_owned())
        }
        _ => None,
    };
    let tagged = home.inspect(Path::new(records::TAG))?.is_some();
    if home::payload(home)? && (!tagged || version(home) == source) {
        return Ok(None);
    }
    let inventory = store.inventory()?;
    let mut plans: Vec<Plan> = Vec::new();
    for (_, stamp) in inventory.asides.iter().filter_map(|a| a.original()) {
        if plans.iter().any(|plan| plan.0 == stamp) {
            continue;
        }
        let place = |tree: Tree| -> Result<String> {
            let aside = Aside::new(Item::Tree(tree), stamp, Purpose::Original)?.name();
            Ok(if home.inspect(Path::new(&aside))?.is_some() {
                aside
            } else {
                tree.name().to_owned()
            })
        };
        let (app, runtime) = (place(Tree::App)?, place(Tree::Runtime)?);
        let in_app = |name: &str| file(home, name.replacen("app", &app, 1));
        let there = manifest_version(home, &records::MANIFEST.replacen("app", &app, 1));
        if there.is_some()
            && (source.is_none() || there == source)
            && (in_app(CORE)? || in_app(home::REQUIRED[3])?)
            && file(home, home::REQUIRED[1].replacen("runtime", &runtime, 1))?
            && file(home, home::REQUIRED[2].replacen("runtime", &runtime, 1))?
        {
            plans.push((stamp, vec![Tree::App, Tree::Runtime], false));
        }
    }
    // Two of them: nothing tells which one was the last.
    Ok(plans.pop().filter(|_| plans.is_empty()))
}

/// Copies of root files that no journal and no record speak of any more. What they were copies of is replaced by the
/// installation that follows; settings are a person's, and stay.
pub(super) fn copies(home: &Folder) -> Result<()> {
    for name in ROOTS.map(RootFile::backup) {
        // Not even its folder may be there.
        if home.inspect(Path::new(&name))?.is_some() {
            Records::retire(home, &name)?;
        }
    }
    let (copy, settings) = (Path::new(SETTINGS_BACKUP), Path::new(SETTINGS));
    if home.inspect(copy)?.is_some() {
        if home.inspect(settings)?.is_some() {
            home.preserve(copy)?;
        } else {
            home.move_sibling(copy, settings, &home.evidence(copy)?)?;
        }
    }
    Ok(())
}

/// What a removal or a run nobody can read left. Its approvals are nobody's now.
pub(super) fn forget(home: &Folder, is: Is, out: &mut dyn Output) -> Result<()> {
    if is == Is::Unread {
        accounts_back(home, out)?;
    }
    if home.inspect(Path::new(JOURNAL))?.is_none() && !home::payload(home)? {
        copies(home)?;
    }
    Ok(Records::retire(home, PHASE)?)
}

/// Accounts set aside for a deletion go back, except where an approval beside them says that its change was finished.
pub(crate) fn accounts_back(home: &Folder, out: &mut dyn Output) -> Result<()> {
    let mut names = Vec::new();
    home.visit(None, |name| {
        if home::staged_accounts(name) {
            names.push(name.to_owned());
        }
        Ok(names.len() < 64)
    })?;
    for name in names {
        let note = format!("{name}{}", home::APPROVED);
        if home.inspect(Path::new(&note))?.is_none() {
            moved::give_back(home, Path::new(&name), out)?;
        }
    }
    Ok(())
}

impl Run<'_> {
    /// The child publishes a first installation or edition change before starting its watcher.
    /// Its parent may never have recorded the exit, or even the child's pid.
    pub(in crate::forward) fn published(&self) -> Result<Option<Pending>> {
        // For an ordinary repair the original line could already name the target.
        if (self.upgrade() && self.from().is_none()) || !self.record.progress.conversion_possible {
            return Ok(None);
        }
        Ok(match records::pending(self.home, "")? {
            State::Interrupted(line, None)
                if line.origin == Origin::Existing(self.target.edition)
                    && line.version() == self.target.version =>
            {
                Some(line)
            }
            _ => None,
        })
    }

    pub(super) fn accept_publication(&mut self, out: &mut dyn Output) -> Result<()> {
        if self.record.progress.phase == SetupAccepted
            && self.record.progress.result.is_none()
            && self.saved()?.rollback == Undo::Forward
            && let Some(line) = self.published()?
        {
            self.record.progress.child = None;
            self.record.progress.result = Some(if line.running {
                SetupResult::Unconfirmed
            } else {
                SetupResult::LeftStopped
            });
            self.done(SetupAccepted, out)?;
        }
        Ok(())
    }

    /// Only the same request is finished. Another one comes after the version that stands.
    pub(super) fn finishes(&self) -> Result<bool> {
        Ok(!self.other && self.other_startup.is_none() && self.whole()?)
    }

    pub(super) fn settle_accounts(&mut self, out: &mut dyn Output) -> Result<()> {
        if self.other {
            let name = format!(".accounts-{:032x}", self.intent().transaction);
            return moved::give_back(self.home, Path::new(&name), out);
        }
        // Where another version stands there, what was approved for this one is not done to it.
        let stands = version(self.home).is_none_or(|there| {
            there == self.target.version && edition(self.home).ok() == Some(self.target.edition)
        });
        if stands {
            self.owed_accounts(out)?;
        }
        Ok(())
    }

    /// What the version that stands now is owed where the installation that follows stops before it has begun.
    pub(super) fn owes(&self, root: &str) -> Option<Owed> {
        let p = &self.record.progress;
        let accepted = p.result.is_some();
        let unfinished = accepted
            || p.evidence
                .as_ref()
                .is_some_and(|e| e.rollback == Undo::Kept);
        let running = self.intent().running || (accepted && !self.keep());
        // The setup of the new version has written itself down, whether a watcher ran or not.
        let launched = matches!(p.phase, SetupStarting | SetupAccepted) && p.conversion_possible;
        (running || (launched && self.restore())).then(|| Owed {
            root: root.to_owned(),
            skip_startup: self.intent().skip_startup,
            running,
            unfinished,
        })
    }

    /// Whether what was moved aside is neither there nor back in its place.
    pub(super) fn lost(&self) -> Result<bool> {
        if !self.restore() {
            return Ok(false);
        }
        for (n, tree) in [Tree::App, Tree::Runtime].into_iter().enumerate() {
            let original = &self.saved()?.trees[n];
            let aside = Aside::new(Item::Tree(tree), self.intent().stamp, Purpose::Original)?;
            if original != "-"
                && fingerprint(self.home, tree.name())? != *original
                && fingerprint(self.home, &aside.name())? != *original
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Nothing can go back to the previous version. The line that says which one it was stays for what follows.
    pub(super) fn without_it(&mut self) -> Result<Option<Resolution>> {
        let source = self.intent().source.as_ref().ok_or(Fault::Damaged)?;
        self.store.save(
            &Pending::new(
                Origin::Existing(source.edition),
                self.intent().running,
                self.intent().skip_startup,
                &source.version,
                None,
            ),
            Choice::Set,
        )?;
        copies(self.home)?;
        Records::retire(self.home, JOURNAL)?;
        Records::retire(self.home, PHASE)?;
        Ok(None)
    }
}
