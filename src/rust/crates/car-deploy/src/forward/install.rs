use super::*;
use Phase::*;

impl Run<'_> {
    pub(super) fn install(
        &mut self,
        watch: windows::Watch<'_>,
        committed: bool,
        support: Support,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        let mut snapshot = self.snapshot()?;
        snapshot.manifests = [self.home, self.archive]
            .map(|folder| recover::moved::manifest(folder).unwrap_or_else(|_| "-".into()));
        self.record.progress.evidence = Some(snapshot);
        self.begin(Verified, io.out)?;
        self.site.proof.check(self.home)?;
        if self.store.inventory()? != self.intent().inventory
            || version(self.archive).as_ref() != Some(&self.target.version)
            || edition(self.archive)? != self.target.edition
        {
            return Err(Unreadable::Changed.into());
        }
        self.confirm_snapshot()?;
        self.done(Verified, io.out)?;
        self.record.progress.owed_start = self.intent().running;
        self.record.progress.removing = file(self.home, REMOVING)?;
        self.begin(IntentRecorded, io.out)?;
        let provisional = self.choice == Choice::New && !self.intent().skip_startup && !committed;
        let pending = |choice| {
            Pending::new(
                self.origin,
                self.intent().running,
                self.intent().skip_startup,
                self.intent().source.as_ref().map_or("", |r| &r.version),
                choice,
            )
        };
        self.store
            .save(&pending((!provisional).then_some(self.choice)), self.choice)?;
        if self.record.progress.removing {
            Records::retire(self.home, REMOVING)?;
        }
        say(
            io.out,
            if self.upgrade() {
                M::Updating
            } else {
                M::Installing
            },
        );
        if provisional {
            self.store.save(&pending(Some(self.choice)), self.choice)?;
        }
        self.record.progress.pending = true;
        self.record.progress.tagged = self.intent().inventory.app;
        self.record.progress.removing = false;
        self.done(IntentRecorded, io.out)?;

        self.sweep(true)?;
        self.record.progress.stop_requested = watch.stop_needed();
        self.begin(Quiescing, io.out)?;
        let mut watcher = watch.stop(io.worker, io.out).map_err(|e| {
            e.settle(
                self.intent()
                    .source
                    .as_ref()
                    .map_or("", |v| v.version.as_str()),
                self.intent().skip_startup,
                io.worker,
                io.out,
            )
        })?;
        #[cfg(test)]
        crate::points::at("stop", "watcher")?;
        let mut closed = Closed::default();
        let result = (|| {
            if self.upgrade() {
                closed = self.site.close_dashboards(
                    self.home,
                    io.environment,
                    windows::Purpose::Update,
                    io.out,
                )?;
                lines(io.out, closed.messages.drain(..));
                #[cfg(test)]
                crate::points::at("closed", "dashboard")?;
            }
            // What was asked is whether the accounts saved in this installation may
            // go, not whether a list of files may. The watcher that writes them has
            // ended here, so this is the first moment that names them all: a sign-in
            // it refreshed since the question is one of them, not a new one.
            if self.deletes_accounts() {
                let accounts = self.snapshot()?.accounts;
                if let Some(proof) = &mut self.record.progress.evidence {
                    proof.accounts = accounts;
                }
            }
            self.done(Quiescing, io.out)?;
            let itself = self.prepare(watcher.finishing(), io.worker, io.out)?;
            self.replace(itself, &mut watcher, io.worker, io.out)?;
            self.configure(support, &mut watcher, &mut closed, io)
        })();
        let mut stop = match result {
            Ok(success) => return Ok(success),
            Err(stop) => stop,
        };
        if self.recovery() == Recovery::Reconcile {
            let _ = watcher.on_failure(
                || {
                    self.intent()
                        .source
                        .as_ref()
                        .map_or_else(String::new, |r| r.version.clone())
                },
                self.intent().skip_startup,
                io.worker,
                io.out,
            );
            lines(io.out, closed.reopen(io.environment, false));
        } else {
            stop.reopen = closed.owe();
        }
        // The setup step has said it already where it was the one that stopped.
        if stop.recovery.is_none()
            && self.restore()
            && matches!(
                self.recovery(),
                Recovery::UndoMigration | Recovery::ResolveChild
            )
        {
            say(io.out, M::Interrupted);
        }
        Err(stop)
    }

    /// Whether the version that is being left settles what it has under way itself: that is asked of it once the new one
    /// has been seen to run ([`Self::take_back`]), because what it takes back is gone.
    fn settles_itself(&self) -> Result<bool> {
        Ok(file(self.home, CORE)?
            && edition(self.home)? == Edition::Advanced
            && self
                .home
                .read(r"app\scripts\bootstrap.ps1", 4 * 1024 * 1024)?
                .is_some_and(|(bytes, _)| {
                    String::from_utf8_lossy(&bytes)
                        .to_ascii_lowercase()
                        .contains("'prepare-change'")
                }))
    }

    /// Up to here a run that stops gives the version that was installed back with everything it was waiting for.
    fn take_back(&mut self, worker: &mut dyn Worker, out: &mut dyn Output) -> Result<()> {
        self.record.progress.conversion_possible = true;
        self.store.checkpoint(&self.record)?;
        let source = Source::Aside(self.site.proof, self.intent().stamp);
        if worker.run(source, Role::PrepareChange, out) == Ok(0) {
            return Ok(());
        }
        Err(self.not_taken_over(Unstarted::Unsettled))
    }

    fn not_taken_over(&self, why: Unstarted) -> crate::forward::Stop {
        let mut stop = crate::forward::Stop::new(Some(self.recovery()), None);
        stop.unstarted = Some(why);
        stop
    }

    fn prepare(
        &mut self,
        finishing: bool,
        worker: &mut dyn Worker,
        out: &mut dyn Output,
    ) -> Result<bool> {
        self.begin(Prepared, out)?;
        for path in ["app", "runtime"] {
            if Home::inspect(self.archive, Path::new(path))? != Some(Kind::Directory) {
                return Err(failed(out, F::InvalidPayload(Location(path))));
            }
        }
        for path in home::REQUIRED {
            if !file(self.archive, path)? {
                return Err(failed(out, F::InvalidPayload(Location(path))));
            }
        }
        let mut itself = false;
        if self.from() == Some(Edition::Advanced)
            && (finishing || file(self.home, Path::new(SETTINGS).join("advanced.sqlite"))?)
        {
            if finishing {
                return Err(failed(out, F::Conversion));
            }
            itself = self.settles_itself()?;
            if !itself {
                // The archive's core of another edition takes nothing back. It only looks whether anything is under way.
                self.record.progress.conversion_possible = true;
                self.store.checkpoint(&self.record)?;
                if worker.run(Source::Archive, Role::PrepareChange, out) != Ok(0) {
                    return Err(failed(out, F::Conversion));
                }
            }
        }
        if self.entering() {
            if self.legacy {
                self.save_settings()?;
            }
            if worker.run(Source::Archive, Role::Enter(Edition::Standard), out) != Ok(0) {
                let settings = self.home.path().join(SETTINGS);
                return Err(failed(
                    out,
                    F::Disarm(Location(&settings.to_string_lossy())),
                ));
            }
        }
        self.done(Prepared, out)?;
        Ok(itself)
    }

    pub(super) fn save_settings(&mut self) -> Result<()> {
        self.store.save_settings(&self.intent().inventory)?;
        self.record.progress.migration = self.store.migration()?;
        self.remember_settings()?;
        self.store.checkpoint(&self.record)?;
        Ok(())
    }

    pub(super) fn backup(&mut self, file: RootFile) -> Result<()> {
        self.confirm_root(file)?;
        // A home that a removal left half taken away is installed as a new one and has originals all the same.
        self.store.save_original(&self.intent().inventory, file)?;
        self.record.progress.migration = self.store.migration()?;
        self.store.checkpoint(&self.record)?;
        Ok(())
    }

    fn replace(
        &mut self,
        itself: bool,
        watcher: &mut Handover<'_>,
        worker: &mut dyn Worker,
        out: &mut dyn Output,
    ) -> Result<()> {
        if let Some(proof) = &mut self.record.progress.evidence {
            proof.finishing = watcher.finishing();
        }
        self.begin(MovePlanned, out)?;
        let journal = self
            .intent()
            .inventory
            .moves(self.intent().stamp, self.written)?;
        say(out, M::CopyFiles);
        self.originals(journal.as_ref())?;
        if let Some(plan) = &journal {
            self.store.publish_journal(plan)?;
        }
        self.done(MovePlanned, out)?;
        self.confirm_snapshot()?;
        self.record.progress.cleanup_due = true;
        self.begin(TreesMoving, out)?;
        // Once replacement starts, only recovery can prove a complete old tree.
        watcher.relinquish();
        if let Some(plan) = &journal {
            self.move_trees(plan)?;
        }
        self.done(TreesMoving, out)?;
        self.begin(Copying, out)?;
        self.copy_trees(out)?;
        self.record.progress.tagged = true;
        self.done(Copying, out)?;
        self.begin(TreesCopied, out)?;
        // Whether this PC lets the new core run is asked where it stays, while everything it replaces is still there.
        // One that has gone from the copy is told below.
        let there = file(self.home, CORE)?;
        if there {
            if let Some(why) = worker.first_start(self.home)? {
                return Err(self.not_taken_over(why));
            }
            if itself {
                self.take_back(worker, out)?;
            }
        } else if itself {
            // Nothing was taken back, so no later run may find this copy finished.
            return Err(self.lost_core(out));
        }
        // Whoever finds this word goes on with the new version: it is written once nothing is left to be settled.
        if let Some(plan) = &journal {
            let copied = Journal::new(plan.stamp(), plan.trees(), self.written, true)?;
            self.store.publish_journal(&copied)?;
        }
        self.done(TreesCopied, out)?;
        self.begin(RootsReplacing, out)?;
        for file in [RootFile::Dashboard, RootFile::Icon] {
            self.backup(file)?;
            self.replace_root(file, out)?;
        }
        self.sweep(false)?;
        if !(there && file(self.home, CORE)?) {
            return Err(self.lost_core(out));
        }
        say(out, M::InPlace);
        Ok(())
    }

    fn lost_core(&self, out: &mut dyn Output) -> crate::forward::Stop {
        failed(
            out,
            F::LostCore {
                restoring: self.restore(),
                upgrade: self.upgrade(),
            },
        )
    }
}
