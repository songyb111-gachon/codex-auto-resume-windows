//! Resume only a transaction belonging to this pinned home. The forward
//! entry point alone remains deliberately incapable of discarding a journal.
use super::*;
use crate::outcome::{Rollback, Start};
use crate::records::{
    backup::{Aside, Item, Purpose, SETTINGS_BACKUP, settings_aside},
    journal::{JOURNAL, Tree},
    phase::{PHASE, Snapshot, Undo},
    pick::{PICK, Restore},
};
use Phase::*;
use car_machine::hash::{hex, sha256};
use car_platform::deployment::Evidence;

pub(super) mod another;
pub(crate) use another::accounts_back;
pub(super) mod files;
mod historical;
pub(crate) use historical::pick as restore_pick;
pub(super) mod moved;
mod reader;
use another::Is;
use files::*;

#[derive(Debug, PartialEq, Eq)]
pub enum Registration {
    Unchanged,
    Confirmed,
    Unconfirmed,
}
#[derive(Debug)]
pub enum Resolution {
    Installed(Success),
    Restored(Registration),
    /// The previous version could not come back. The new one is whole and stays,
    /// and the next run repairs it.
    KeptNew,
}
impl Resolution {
    pub fn code(&self) -> i32 {
        i32::from(!matches!(self, Self::Installed(_)))
    }
}
/// Windows keeps a file from being moved or written while a program has it open.
fn held(fault: Fault) -> bool {
    matches!(
        fault,
        Fault::Unreadable(Unreadable::Denied | Unreadable::System(5 | 32 | 33 | 1224))
    )
}
/// Nobody could say whose the home is, so what was cut short stays as it is.
fn not_asked(why: Start<'_>, out: &mut dyn Output) -> crate::forward::Stop {
    failed(out, F::EngineStart(why, Stage::Unfinished))
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Unreadable::Changed.into())
    }
}

impl Locked<'_> {
    /// A caller may enter here after a crash or a failed forward call.
    /// An interrupted fresh installation is retried under this same lock.
    pub fn resume(
        &self,
        mut input: Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Resolution> {
        let home = input.home;
        let _alone = self
            .alone(home)
            .ok_or_else(|| end(io.out, Outcome::Refused(crate::request::Refusal::Busy)))?;
        let recovered = self.recover(&mut input, io);
        let owed = input.reopen.take();
        let result = match recovered {
            Ok(None) => {
                let owed = input.followed.as_ref().and_then(|f| f.owed.clone());
                let done = self.forward(input, io).map(Resolution::Installed);
                // One that has begun has a record, and starts the watcher again itself where it fails.
                if let (Err(_), Some(owed)) = (&done, owed)
                    && matches!(home.inspect(Path::new(PHASE)), Ok(None))
                {
                    let _ = self.watch_again(home, &owed, io);
                }
                done
            }
            Ok(Some(done)) => Ok(done),
            Err(mut stop) => {
                if let Some(fault) = stop.fault
                    && stop.recovery != Some(Recovery::Partial)
                {
                    // The journal may already have protected a completed move. Only what something holds is free again
                    // once the app that may hold it has closed.
                    say(
                        io.out,
                        if held(fault) {
                            M::RetryInstaller
                        } else {
                            M::RetrySetup
                        },
                    );
                }
                stop.recovery.get_or_insert(Recovery::Reconcile);
                Err(stop)
            }
        };
        // Every way out opens again what the update closed, where nothing has yet.
        if let Some(owed) = owed {
            let updated = matches!(result, Ok(Resolution::Installed(_) | Resolution::KeptNew));
            lines(io.out, owed.open(home, io.environment, updated));
        }
        result
    }

    /// The version put back sets itself up from its own folder, which starts its watcher.
    fn watch_again(
        &self,
        home: &Folder,
        owed: &Owed,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<()> {
        let proof = self.verify(home, Authority::Core(&owed.root))?;
        require(home::can_restart(home))?;
        let running = io.worker.run(
            Source::Installed(&proof),
            Role::WatcherRunning,
            &mut Unheard,
        );
        if owed.running && running == Ok(0) {
            return Ok(());
        }
        let site = Installation {
            proof: &proof,
            catalog: io.environment,
            search: io.search,
            clock: io.environment,
        };
        let version = version(home).unwrap_or_default();
        let skip = owed.skip_startup;
        let code = reader::register(&site, &version, owed.running, skip, io.worker, io.out)?;
        let store = Store::new(&proof, home)?;
        if !owed.unfinished {
            store.complete(owed.running && code == 2)?;
        }
        Ok(())
    }

    fn recover(
        &self,
        input: &mut Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Option<Resolution>> {
        let home = input.home;
        let archive = input.payload;
        if !another::remains(home)? {
            return Ok(None);
        }
        linked(home, io.out)?;
        let flags = Request::switches(&input.origin, input.switches)
            .map_err(|e| end(io.out, Outcome::Refused(e)))?;
        if !flags.installs() {
            // What was left is for an installation to settle, and this asks for none.
            return Err(end(io.out, Outcome::Refused(request::Refusal::Usage)));
        }
        if input.goes_on {
            title(io.out);
            input.followed = Some(Followed::default());
        }
        let root = home::canonical(home.path())?;
        let src = home::canonical(archive.path())?;
        require(
            !home::inside(&root, &src)
                && !home::inside(&src, &root)
                && home::location(home.path(), Some(home), input.excluded)?
                && home::payload(archive)?,
        )?;
        let left = another::look(home, archive, &input.origin, &flags, io.out)?;
        // Install another version was used after that cut, and cut short in turn.
        let picked = matches!(left.is, Is::Same | Is::Other | Is::Moved)
            && left.phase() == Some(Verified)
            && home.inspect(Path::new(PICK))?.is_some();
        if left.is == Is::Moved && !picked && left.whole(home) {
            // Re-enter the ordinary preflight. No old answers or side effects.
            return Ok(None);
        }
        if let Some(followed) = &mut input.followed {
            another::as_it_was_told(home, &input.origin, io.out)?;
            followed.compared = true;
        }
        let answer = input
            .reply
            .take()
            .map(|line| self.answer(home, archive, line))
            .transpose()?
            .flatten();
        let proof = if let Some(token) = answer {
            self.verify(home, Authority::Answer(token))?
        } else {
            match io.worker.claim(home)? {
                ClaimReply::Owned(path) => {
                    let proof = self.verify(home, Authority::Core(&path))?;
                    if let Some(followed) = &mut input.followed {
                        followed.core = Some(path);
                    }
                    proof
                }
                ClaimReply::Second(path) => return Err(failed(io.out, F::Second(Location(&path)))),
                ClaimReply::Foreign(names) => return Err(unclaimed(home, &names, io.out)),
                ClaimReply::Refused(code) => {
                    return Err(not_asked(Start::Refused(leaf(CORE), code), io.out));
                }
                ClaimReply::NoAnswer(code) => {
                    return Err(not_asked(Start::NoAnswer(leaf(CORE), code), io.out));
                }
            }
        };
        proof.protect_moved(home, input.profile)?;
        require(another::look(home, archive, &input.origin, &flags, io.out)? == left)?;
        match (left.is, &left.record) {
            // Nothing had been changed yet. Only the pick is left to settle.
            _ if picked => Records::retire(home, PHASE)?,
            (Is::Moved, Some(record)) => {
                moved::take_over(home, record, &proof)?;
                return Ok(None);
            }
            (Is::Unread | Is::Removal, _) => another::forget(home, left.is, io.out)?,
            _ => {}
        }
        let site = Installation {
            proof: &proof,
            catalog: io.environment,
            search: io.search,
            clock: io.environment,
        };
        let store = Store::inspect_only(&proof, home)?;
        let mut record = store.coordinator()?;
        let over = match &record {
            Some(c) => left.is == Is::Nothing || another::over(home, &store, c)?,
            None => false,
        };
        if let Some(over) = record.take_if(|_| over) {
            moved::let_go(home, &over, io.out)?;
        }
        another::unreadable(home, &store, record.as_ref(), input.written)?;
        let Some(record) = record else {
            if !another::remains(home)? {
                return Ok(None);
            }
            let store = Store::new(&proof, home)?;
            retained(home, io.out);
            if store.journal()?.is_none() && store.pick()?.is_none() && version(home).is_none() {
                // Copies alone, and no installation that they could belong to.
                another::copies(home)?;
                return Ok(None);
            }
            return historical::recover(&site, home, &store, input.stamp, input.goes_on, io);
        };
        let target = record.intent.target.clone().ok_or(Fault::Damaged)?;
        let store = Store::new(&proof, home)?;
        retained(home, io.out);
        let other_startup = flags.other_startup(&record.intent, input.answers.sign_in_answered);
        if record.progress.phase == Verified {
            require(store.journal()?.is_none())?;
            let other = left.is == Is::Other;
            if let Some(followed) = &mut input.followed {
                followed.before = other.then(|| record.intent.clone());
            }
            if other || other_startup.is_some() {
                // Nothing has been changed yet, and what this run was told is the answer now.
                Records::retire(home, PHASE)?;
            }
            return Ok(None);
        }
        let saved = record.progress.evidence.as_ref().ok_or(Fault::Damaged)?;
        let request = Request::resumed(&record.intent, flags, input.answers.progress);
        let mut run = Run {
            home,
            archive,
            site: &site,
            store,
            request,
            target,
            legacy: saved.legacy,
            first_here: record.intent.source.is_none(),
            choice: if saved.fresh {
                Choice::New
            } else if saved.keep {
                Choice::Keep
            } else {
                Choice::Set
            },
            origin: record.intent.source.as_ref().map_or(
                if saved.returning {
                    Origin::Returning
                } else {
                    Origin::First
                },
                |r| Origin::Existing(r.edition),
            ),
            record,
            written: input.written,
            originals: Default::default(),
            uninstaller: input.uninstaller,
            reopen: input.reopen.take(),
            goes_on: input.goes_on,
            unstarted: input.unstarted,
            said: input.said,
            other_startup,
            other: left.is == Is::Other,
        };
        io.worker.counted_steps(input.answers.progress);
        let result = run.resolve(io);
        if matches!(result, Ok(None))
            && let Some(followed) = &mut input.followed
        {
            followed.owed = run.owes(&proof.root);
        }
        input.reopen = run.reopen.take();
        result.map_err(|mut stop| {
            stop.recovery.get_or_insert_with(|| run.recovery());
            stop
        })
    }
}
fn idle(
    site: &Installation<'_>,
    home: &Folder,
    child: Option<Identity>,
    moved: Stamp,
) -> Result<()> {
    let scan = site.settled()?;
    if let Some(who) = child {
        require(!scan.still_running(who)?)?;
    }
    // The version that was being left is asked from where it was moved to.
    let aside = CORE.replacen(Tree::App.name(), &Tree::App.aside(moved), 1);
    for path in [CORE, home::REQUIRED[1], home::REQUIRED[2], &aside] {
        require(scan.running_from(&home.path().join(path))?.is_empty())?;
    }
    Ok(())
}
/// A question asked over and over says nothing to the person.
struct Unheard;
impl Output for Unheard {
    fn emit(&mut self, _: Event) -> Answer<()> {
        Ok(())
    }
}
fn ended(site: &Installation<'_>, worker: &mut dyn Worker) -> Result<bool> {
    // A historical engine's 2 conflates absence and an unreadable mutex.
    // Ask the verified archive for the three-way answer even during a split move.
    Ok(site.watcher_ended(|| {
        worker
            .run(Source::Archive, Role::WatcherRunning, &mut Unheard)
            .ok()
    })?)
}
/// A watcher that is still there may never have been asked: the cut can lie before the request it follows.
fn stopped(site: &Installation<'_>, worker: &mut dyn Worker, out: &mut dyn Output) -> Result<()> {
    let scan = site.settled()?;
    if !scan.occupants(crate::event::Role::Watcher)?.is_empty()
        || !scan.runtime_candidates()?.is_empty()
    {
        let _ = worker.run(Source::Archive, Role::Stop, out);
    }
    if ended(site, worker)? {
        return Ok(());
    }
    say(out, M::PreviousRunning);
    Err(Unreadable::Changed.into())
}

impl Run<'_> {
    fn saved(&self) -> Result<&Snapshot> {
        Ok(self
            .record
            .progress
            .evidence
            .as_ref()
            .ok_or(Fault::Damaged)?)
    }
    fn advance(&mut self, next: Undo) -> Result<()> {
        self.record
            .progress
            .evidence
            .as_mut()
            .ok_or(Fault::Damaged)?
            .rollback = next;
        self.store.save_undo(&self.record)?;
        #[cfg(test)]
        crate::points::at("undo checkpoint", &format!("{next:?}"))?;
        Ok(())
    }
    fn resolve(
        &mut self,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Option<Resolution>> {
        idle(
            self.site,
            self.home,
            self.record.progress.child,
            self.intent().stamp,
        )?;
        self.accept_publication(io.out)?;
        // Earlier setup windows sent "answered" even when offering only a repair.
        if self.record.progress.result.is_some() && self.other_startup == Some(false) {
            self.other_startup = None;
        }
        if self.saved()?.rollback == Undo::Kept
            || (self.record.progress.phase == SetupStarting && self.published()?.is_some())
        {
            return self.keep_new(io.out);
        }
        if let Some(result) = self.record.progress.result {
            if !self.finishes()? {
                // Accepted, and a file of it has gone since, or this run has its own answer about the start at sign-in
                // or asks for something else. Settle this record, and install over what is left.
                self.settle_accounts(io.out)?;
                return self.keep_new(io.out);
            }
            return self
                .finish_accepted(result, io)
                .map(Resolution::Installed)
                .map(Some);
        }
        // An update that found neither program folder has nothing to put back, and goes on as a first installation does.
        let back = self.restore();
        let phase = self.record.progress.phase;
        let launched = matches!(phase, SetupStarting | SetupAccepted)
            && self.record.progress.conversion_possible;
        let changed = matches!(phase, RootsReplacing | SetupStarting | SetupAccepted);
        let moved = changed || matches!(phase, TreesMoving | Copying | TreesCopied);
        // A watcher nobody has asked to stop runs on over files nobody has touched.
        // The installation that follows asks it itself.
        let must_end = moved || (self.record.progress.stop_requested && !self.goes_on);
        // Whether the version put back sets itself up again.
        let mut again = changed
            || self.record.progress.stop_requested
            || self.record.progress.conversion_possible;
        if self.goes_on
            && matches!(self.saved()?.rollback, Undo::Forward | Undo::Reversing)
            && self.lost()?
        {
            return self.without_it();
        }
        if self.saved()?.rollback == Undo::Forward {
            self.preflight(io.out)?;
            if launched {
                let _ = io.worker.run(Source::Archive, Role::Stop, io.out);
            }
            if launched && self.whole()? {
                if !ended(self.site, io.worker)? {
                    if self.upgrade() {
                        lines(
                            io.out,
                            [M::NewWatcherHeld, M::StopRequested, M::KeepWhole].map(M::line),
                        );
                    }
                    return self.keep_new(io.out);
                }
            } else if must_end {
                stopped(self.site, io.worker, io.out)?;
            }
            if launched && self.upgrade() && !self.convert(io.worker, io.out)? {
                return self.keep_new(io.out);
            }
            self.advance(Undo::Reversing)?;
        }
        if self.saved()?.rollback == Undo::Reversing {
            if must_end {
                stopped(self.site, io.worker, io.out)?;
            }
            // The new version has written itself down in Add or remove programs. One that never did, and never kept a
            // script for it, comes back: while that script is there, the entry can be told for ours.
            if changed && self.upgrade() && !self.goes_on && self.saved()?.roots[2] == "-" {
                io.worker.forget_entry(self.site.proof, io.out);
            }
            self.reverse(io.out)?;
            self.advance(Undo::Registering)?;
            if moved && back && !self.goes_on {
                say(
                    io.out,
                    if self.legacy {
                        M::LegacyRestored
                    } else {
                        M::FilesRestored
                    },
                );
            }
        }
        // Its watcher was seen to run by the setup that started it.
        let mut seen = false;
        if self.saved()?.rollback == Undo::Registering {
            // The version that follows sets itself up in its place, and starts the watcher that is still owed.
            // A watcher that ran before may have been stopped by an installation that was cut before this one began.
            // Only the archive's core tells one that is off from one nobody can tell of.
            again = again
                || back
                    && !self.goes_on
                    && self.intent().running
                    && io
                        .worker
                        .run(Source::Archive, Role::WatcherRunning, &mut Unheard)
                        == Ok(1);
            let code = if back && !self.goes_on && again {
                require(home::can_restart(self.home))?;
                let old = &self.intent().source.as_ref().ok_or(Fault::Damaged)?.version;
                require(version(self.home).unwrap_or_default() == *old)?;
                let code = reader::register(
                    self.site,
                    old,
                    self.intent().running,
                    self.intent().skip_startup,
                    io.worker,
                    io.out,
                )?;
                seen = self.intent().running && code == 0;
                code
            } else {
                0
            };
            self.advance(if code == 2 {
                Undo::Unconfirmed
            } else {
                Undo::Registered
            })?;
        }
        let unconfirmed = back
            && self.intent().running
            && !seen
            && (self.goes_on
                || io.worker.run(
                    Source::Installed(self.site.proof),
                    Role::WatcherRunning,
                    io.out,
                ) != Ok(0));
        if unconfirmed && !self.goes_on && self.saved()?.rollback != Undo::Unconfirmed {
            say(io.out, M::RestartUnconfirmed);
        }
        self.tidy_undo()?;
        if back {
            if unconfirmed && self.intent().running {
                let source = self.intent().source.as_ref().ok_or(Fault::Damaged)?;
                self.store.save(
                    &Pending::new(
                        Origin::Existing(source.edition),
                        true,
                        self.intent().skip_startup,
                        &source.version,
                        None,
                    ),
                    Choice::Set,
                )?;
            }
            require(self.store.complete(unconfirmed && self.intent().running)?)?;
        } else {
            // The pending record must take over before retiring the only copy of the answer.
            let source = self.intent().source.as_ref();
            self.store.save(
                &Pending::new(
                    self.origin,
                    self.intent().running,
                    self.skip_startup(),
                    source.map_or("", |release| &release.version),
                    Some(self.choice),
                ),
                self.choice,
            )?;
        }
        Records::retire(self.home, JOURNAL)?;
        Records::retire(self.home, PHASE)?;
        if self.goes_on || (!back && self.unstarted.is_none()) {
            let gone = !self.goes_on && self.said;
            return Ok(gone.then_some(Resolution::Restored(Registration::Unchanged)));
        }
        if let Some(owed) = self.reopen.take() {
            lines(io.out, owed.open(self.home, io.environment, false));
        }
        let stage = if back { Stage::Existing } else { Stage::First };
        end(
            io.out,
            Outcome::Failed(match self.unstarted {
                Some(unstarted) => unstarted.failure(stage),
                None if moved && !changed => F::CopyRestored,
                None => F::Rollback(Rollback::Restored),
            }),
        );
        Ok(Some(Resolution::Restored(if unconfirmed {
            Registration::Unconfirmed
        } else if again {
            Registration::Confirmed
        } else {
            Registration::Unchanged
        })))
    }

    fn skip_startup(&self) -> bool {
        self.other_startup.unwrap_or(self.intent().skip_startup)
    }
    /// The new version's own files, all of them, as the watcher and setup need them.
    fn whole(&self) -> Result<bool> {
        for name in home::REQUIRED.iter().chain(home::WATCHER.iter()) {
            if !matches!(self.home.inspect(Path::new(name))?, Some(Kind::File(1..))) {
                return Ok(false);
            }
        }
        Ok(
            self.home.inspect(Path::new(home::PACKAGE))? == Some(Kind::Directory)
                && version(self.home).as_ref() == Some(&self.target.version)
                && edition(self.home).ok() == Some(self.target.edition),
        )
    }

    /// Settle on the new version. Record that first: from then on no cut returns to
    /// the previous one, whose trees may be half removed. The pending line stays, so
    /// the next run repairs this version and starts its watcher again.
    fn keep_new(&mut self, out: &mut dyn Output) -> Result<Option<Resolution>> {
        if self.saved()?.rollback != Undo::Kept {
            self.advance(Undo::Kept)?;
        }
        let accepted = self.record.progress.result.is_some();
        // A first installation told otherwise about the start at sign-in is asked for as the first one it is.
        let anew = !self.upgrade()
            && self.other_startup.is_some()
            && edition(self.archive)? == self.target.edition;
        let pending = if self.upgrade() || (accepted && !anew) {
            Pending::new(
                Origin::Existing(self.target.edition),
                self.intent().running || (accepted && !self.keep()),
                self.skip_startup(),
                &self.target.version,
                None,
            )
        } else {
            Pending::new(
                self.origin,
                self.intent().running,
                self.skip_startup(),
                "",
                Some(self.choice),
            )
        };
        if self.published()?.is_none() {
            self.store.save(&pending, self.choice)?;
        }
        Records::retire(self.home, JOURNAL)?;
        let whole = self.whole()?;
        self.discard_originals(whole);
        Records::retire(self.home, PHASE)?;
        if accepted || !self.upgrade() || self.goes_on {
            return Ok(None);
        }
        end(out, Outcome::Failed(F::Rollback(Rollback::KeptNew)));
        Ok(Some(Resolution::KeptNew))
    }

    fn finish_accepted(
        &mut self,
        result: SetupResult,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        require(self.saved()?.rollback == Undo::Forward)?;
        self.prepare_cleanup()?;
        let cli = if self.record.progress.registration_due {
            Discovery::find(io.environment, Check::Now(Core::Archive))
                .support(io.transport, io.out)?
                .after_copy(io.environment, io.out)
                .map_err(|e| failed(io.out, e))?
        } else {
            None
        };
        let watcher = Handover::resumed(
            self.site.proof,
            self.intent().running,
            self.saved()?.finishing,
        );
        // A previous boot's setup code is no observation of this boot.
        let current = if watcher.need_start(self.keep()) || result != SetupResult::LeftStopped {
            SetupResult::Unconfirmed
        } else {
            result
        };
        self.commit(current, cli.as_ref(), &watcher, &mut Closed::default(), io)
    }
}
