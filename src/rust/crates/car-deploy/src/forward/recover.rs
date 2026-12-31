//! Resume only a transaction belonging to this pinned home. The forward
//! entry point alone remains deliberately incapable of discarding a journal.
use super::*;
use crate::outcome::Rollback;
use crate::records::{
    backup::{Aside, Item, Purpose, SETTINGS_BACKUP, settings_aside},
    journal::{JOURNAL, Tree},
    phase::{PHASE, Snapshot, Undo},
    pick::{PICK, Restore},
};
use Phase::*;
use car_machine::hash::{hex, sha256};
use car_platform::deployment::Evidence;

pub(super) mod files;
mod historical;
pub(crate) use historical::pick as restore_pick;
pub(super) mod moved;
mod reader;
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
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Unreadable::Changed.into())
    }
}

pub(super) fn check_request(
    home: &Folder,
    archive: &Folder,
    origin: &request::Origin<'_>,
    flags: &request::Flags<'_>,
    out: &mut dyn Output,
) -> Result<(Option<Coordinator>, bool)> {
    let Some((bytes, _)) = home.read(PHASE, 2 * 1024 * 1024)? else {
        return Ok((None, false));
    };
    let saved = Coordinator::read(&bytes)?;
    let intent = &saved.intent;
    let target = intent.target.as_ref().ok_or(Fault::Damaged)?;
    if moved::changed(home, &saved)? {
        // Another owner or another folder. What was approved there is not asked here.
        if flags.destructive() {
            say(
                out,
                M::MovedHome(crate::output::Version(&target.version), target.edition),
            );
            return Err(crate::forward::Stop::new(Some(Recovery::Reconcile), None));
        }
        return Ok((Some(saved), true));
    }
    if moved::superseded(home, &saved)? {
        return Ok((None, false));
    }
    if version(archive).as_ref() != Some(&target.version)
        || edition(archive).ok() != Some(target.edition)
        || flags.binding(origin) != intent.request
    {
        say(
            out,
            M::ContinueInstall(crate::output::Version(&target.version), target.edition),
        );
        return Err(crate::forward::Stop::new(Some(Recovery::Reconcile), None));
    }
    Ok((Some(saved), false))
}

pub(super) fn whole(home: &Folder, record: Option<&Coordinator>) -> bool {
    record.is_some_and(|c| moved::complete(home, c).unwrap_or(false))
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
                if stop.fault.is_some() && stop.recovery != Some(Recovery::Partial) {
                    // The journal may already have protected a completed move.
                    say(io.out, M::RetryInstaller);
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
        if running == Ok(0) {
            return Ok(());
        }
        let site = Installation {
            proof: &proof,
            catalog: io.environment,
            search: io.search,
            clock: io.environment,
        };
        let version = version(home).unwrap_or_default();
        let code = reader::register(&site, &version, true, owed.skip_startup, io.worker, io.out)?;
        Store::new(&proof, home)?.complete(code == 2)?;
        Ok(())
    }

    fn recover(
        &self,
        input: &mut Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Option<Resolution>> {
        let home = input.home;
        let archive = input.payload;
        let mut prior = false;
        for name in [PHASE, JOURNAL, PICK] {
            prior |= home.inspect(Path::new(name))?.is_some();
        }
        // Beside a whole installation of this layout the copies are what a finished
        // update could not remove. Anything else may still need them.
        if !prior && links(home)?.is_empty() && !home::payload(home)? {
            prior = home.inspect(Path::new(SETTINGS_BACKUP))?.is_some();
            for root in ROOTS {
                prior |= home.inspect(Path::new(&root.backup()))?.is_some();
            }
        }
        if !prior {
            return Ok(None);
        }
        linked(home, io.out)?;
        let flags = Request::switches(&input.origin, input.switches)
            .map_err(|e| end(io.out, Outcome::Refused(e)))?;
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
        let (checked, moved) = check_request(home, archive, &input.origin, &flags, io.out)?;
        // Install another version was used after that cut, and cut short in turn.
        let picked = checked
            .as_ref()
            .is_some_and(|c| c.progress.phase == Verified)
            && home.inspect(Path::new(PICK))?.is_some();
        if moved && !picked && whole(home, checked.as_ref()) {
            // Re-enter the ordinary preflight. No old answers or side effects.
            return Ok(None);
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
                _ => return Err(unclaimed(home, &[], io.out)),
            }
        };
        proof.protect_moved(home, input.profile)?;
        require(
            check_request(home, archive, &input.origin, &flags, io.out)?
                == (checked.clone(), moved),
        )?;
        if picked {
            // Nothing had been changed yet. Only the pick is left to settle.
            Records::retire(home, PHASE)?;
        } else if moved {
            moved::take_over(home, checked.as_ref().ok_or(Fault::Damaged)?, &proof)?;
            return Ok(None);
        }
        let site = Installation {
            proof: &proof,
            catalog: io.environment,
            search: io.search,
            clock: io.environment,
        };
        let store = Store::inspect_only(&proof, home)?;
        let mut record = store.coordinator()?;
        if let Some(over) = record.take_if(|_| checked.is_none()) {
            moved::let_go(home, &over, io.out)?;
            if store.pick()?.is_none() {
                return Ok(None);
            }
        }
        let Some(record) = record else {
            // It names only the two trees and one stamp, whatever folder they were in.
            if let Some((bytes, _)) = home.read(JOURNAL, 1024 * 1024)?
                && let Some(ours) =
                    Journal::rebased(&bytes, home.path().to_str().ok_or(Fault::Damaged)?)?
            {
                // A cut in this very write has left its part, and no other publication has been cleared yet.
                home.discard(JOURNAL)?;
                home.write(JOURNAL, &ours, true)?;
            }
            store.journal()?;
            store.pick()?;
            let store = Store::new(&proof, home)?;
            retained(home, io.out);
            return historical::recover(&site, home, &store, input.stamp, input.goes_on, io);
        };
        let target = record.intent.target.clone().ok_or(Fault::Damaged)?;
        require(
            version(archive).as_ref() == Some(&target.version)
                && edition(archive)? == target.edition,
        )?;
        store.journal()?;
        store.pick()?;
        let store = Store::new(&proof, home)?;
        retained(home, io.out);
        let other_startup = flags.other_startup(&record.intent, input.answers.sign_in_answered);
        if record.progress.phase == Verified {
            require(store.journal()?.is_none())?;
            if other_startup.is_some() {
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
        };
        io.worker.counted_steps(input.answers.progress);
        let result = run.resolve(io);
        if matches!(result, Ok(None))
            && run.upgrade()
            && run.intent().running
            && let Some(followed) = &mut input.followed
        {
            followed.owed = Some(Owed {
                root: proof.root.clone(),
                skip_startup: run.intent().skip_startup,
            });
        }
        input.reopen = run.reopen.take();
        result.map_err(|mut stop| {
            stop.recovery.get_or_insert_with(|| run.recovery());
            stop
        })
    }
}
fn idle(site: &Installation<'_>, home: &Folder, child: Option<Identity>) -> Result<()> {
    let scan = site.settled()?;
    if let Some(who) = child {
        require(!scan.still_running(who)?)?;
    }
    for path in [CORE, home::REQUIRED[1], home::REQUIRED[2]] {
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
        idle(self.site, self.home, self.record.progress.child)?;
        self.check_journal()?;
        if self.saved()?.rollback == Undo::Kept {
            return self.keep_new(io.out);
        }
        if let Some(result) = self.record.progress.result {
            if !self.whole()? {
                // Accepted, and a file of it has gone since. Waiting cannot bring it
                // back: settle this record and install over what is left. Where another
                // version stands there, what was approved for this one is not done to it.
                let other = version(self.home).is_some_and(|there| {
                    there != self.target.version
                        || edition(self.home).ok() != Some(self.target.edition)
                });
                if !other {
                    self.owed_accounts(io.out)?;
                }
                return self.keep_new(io.out);
            }
            if self.other_startup.is_some() {
                // Set up with the earlier answer. This run sets it up again with its own.
                self.owed_accounts(io.out)?;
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
        if self.saved()?.rollback == Undo::Registering {
            // The version that follows sets itself up in its place, and starts the watcher that is still owed.
            let code = if back
                && !self.goes_on
                && (changed
                    || self.record.progress.stop_requested
                    || self.record.progress.conversion_possible)
            {
                require(home::can_restart(self.home))?;
                let old = &self.intent().source.as_ref().ok_or(Fault::Damaged)?.version;
                require(version(self.home).unwrap_or_default() == *old)?;
                reader::register(
                    self.site,
                    old,
                    self.intent().running,
                    self.intent().skip_startup,
                    io.worker,
                    io.out,
                )?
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
                Some(unstarted) => F::EngineStart(unstarted.why(), stage),
                None if moved && !changed => F::CopyRestored,
                None => F::Rollback(Rollback::Restored),
            }),
        );
        Ok(Some(Resolution::Restored(if unconfirmed {
            Registration::Unconfirmed
        } else if changed
            || self.record.progress.stop_requested
            || self.record.progress.conversion_possible
        {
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
        let anew = !self.upgrade() && self.other_startup.is_some();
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
        self.store.save(&pending, self.choice)?;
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
