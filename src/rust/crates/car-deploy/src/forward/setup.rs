use super::*;
use Phase::*;

struct Doctor<'a> {
    output: &'a mut dyn Output,
    problem: Option<String>,
}

impl Output for Doctor<'_> {
    fn emit(&mut self, event: Event) -> Answer<()> {
        const PREFIX: &str = "    health check     : problem - ";
        if let Event::Line(line) = &event
            && let Some((prefix, reason)) = line.text.split_at_checked(PREFIX.len())
            && prefix.eq_ignore_ascii_case(PREFIX)
        {
            self.problem = Some(reason.to_owned());
        }
        self.output.emit(event)
    }
}

fn missing(out: &mut dyn Output, path: &str, doctor: bool) {
    let what = if doctor {
        M::MissingAfterDoctor(Location(path))
    } else {
        M::MissingAfterSetup(Location(path))
    };
    let then = if doctor { M::CannotWatch } else { M::CannotRun };
    lines(
        out,
        [
            what,
            M::Incomplete(leaf(path), Detail("it was installed")),
            then,
            M::Unsigned,
            M::SigningLink,
        ]
        .map(M::line),
    );
}

/// Saved accounts under a staged name go back to where they are kept, or beside those that are there now.
pub(super) fn set_back(home: &Folder, staged: &Path) -> Result<std::path::PathBuf> {
    let mut name = std::path::PathBuf::from("accounts");
    if home.inspect(&name)?.is_some() {
        name = Folder::retained_name("accounts")?.into();
    }
    let proof = home.evidence(staged)?;
    home.move_sibling(staged, &name, &proof)?;
    Ok(name)
}

impl Run<'_> {
    fn register(
        &self,
        cli: Option<&crate::plugin::Cli>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<()> {
        let plugin = Plugin {
            home: self.site.proof,
            name: self.request.plugin(),
        };
        plugin.register(
            cli,
            io.transport,
            io.out,
            self.from(),
            self.request.display().progress,
            |out| {
                self.site
                    .release_launchers(Reason::CacheBusy, io.environment, out)
            },
        )?;
        Ok(())
    }

    pub(super) fn configure(
        &mut self,
        support: Support,
        watcher: &mut Handover<'_>,
        closed: &mut Closed<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        let cli = support
            .after_copy(io.environment, io.out)
            .map_err(|f| failed(io.out, f))?;
        self.record.progress.registration_due = true;
        self.store.checkpoint(&self.record)?;
        if !self.restore() {
            self.register(cli.as_ref(), io)?;
            self.record.progress.registration_due = false;
        }
        self.site
            .release_launchers(Reason::Stale, io.environment, io.out)?;
        if let Some(bytes) = self.uninstaller {
            self.backup(RootFile::Uninstaller)?;
            if let Err(e) = self.store.keep_uninstaller(bytes) {
                say(io.out, M::CannotKeep(Detail(&crate::entry::reason(e))));
            }
        }
        if self.legacy && self.target.edition == Edition::Advanced && !self.entering() {
            self.save_settings()?;
        }
        self.done(RootsReplacing, io.out)?;
        let result = self.setup(io.worker, io.out)?;

        self.commit(result, cli.as_ref(), watcher, closed, io)
    }

    pub(super) fn commit(
        &mut self,
        result: SetupResult,
        cli: Option<&crate::plugin::Cli>,
        watcher: &Handover<'_>,
        closed: &mut Closed<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        if self.record.progress.phase == SetupAccepted {
            self.record.progress.deletion_due = self.deletes_accounts();
            self.record.progress.owed_start = watcher.need_start(self.keep());
            self.begin(Committing, io.out)?;
        }
        if self.record.progress.phase == Committing
            && self.record.progress.checkpoint == Checkpoint::Intent
        {
            if self.record.progress.cleanup_due {
                self.cleanup(io.out)?;
                self.record.progress.cleanup_due = false;
                self.record.progress.migration = Default::default();
                self.store.checkpoint(&self.record)?;
            }
            if self.record.progress.deletion_due {
                self.remove_accounts(io.out)?;
                #[cfg(test)]
                crate::points::at("deleted", "accounts")?;
                self.record.progress.deletion_due = false;
                self.store.checkpoint(&self.record)?;
            } else if self.request.warn_accounts() {
                say(io.out, M::AccountsKept);
            }
            let pending = Pending::new(
                Origin::Existing(self.target.edition),
                self.record.progress.owed_start,
                self.intent().skip_startup,
                &self.target.version,
                None,
            );
            if self.published()?.is_none() {
                self.store.save(&pending, Choice::Set)?;
            }
            if self.record.progress.registration_due {
                self.register(cli, io)?;
                self.record.progress.registration_due = false;
            }
            let _ = Records::retire(self.home, "watcher-launcher.py");
            #[cfg(test)]
            crate::points::at("settled", "plugin")?;
            self.store.forget_notes();
            self.store.retire_pick()?;
            if !self.first_here {
                let runtimes = Path::new("runtimes");
                if let Ok(proof) = self.home.evidence(runtimes) {
                    say(
                        io.out,
                        if self.retire_tree(runtimes, &proof).is_ok() {
                            M::RuntimesRemoved
                        } else {
                            M::RuntimeInUse
                        },
                    );
                }
            }
            self.done(Committing, io.out)?;
        }
        self.check(result, watcher, closed, io)
    }

    fn setup(&mut self, worker: &mut dyn Worker, out: &mut dyn Output) -> Result<SetupResult> {
        self.confirm_files()?;
        say(out, M::Setup);
        self.record.progress.conversion_possible = true;
        self.begin(SetupStarting, out)?;
        let from = self
            .from()
            .or_else(|| self.entering().then_some(Edition::Standard));
        let role = Role::Setup {
            keep: self.keep(),
            skip_startup: self.intent().skip_startup,
            stopped: self.keep() && !self.intent().running,
            from,
        };
        let child = match worker.start_setup(self.site.proof, role)? {
            Launch::Started(child) => child,
            Launch::Refused(code) => {
                // Only a definite refusal can disprove the durable launch intent.
                self.record.progress.conversion_possible = false;
                self.store.checkpoint(&self.record)?;
                lines(
                    out,
                    [
                        crate::output::refusal(leaf(CORE), code),
                        M::Unsigned,
                        M::SigningLink,
                    ]
                    .map(M::line),
                );
                return Err(self.not_set_up(F::SetupReplaced, out));
            }
        };
        #[cfg(test)]
        crate::points::at("started", "setup")?;
        self.record.progress.child = Some(child);
        self.done(SetupStarting, out)?;
        self.begin(SetupAccepted, out)?;
        let code = worker.wait_setup(child, out)?;
        #[cfg(test)]
        crate::points::at("exit", "setup")?;
        let lost = home::missing_watcher(self.home)?;
        if let Some(path) = lost {
            missing(out, path, false);
        }
        let Ok(result) = SetupResult::try_from(if lost.is_some() { 1 } else { code }) else {
            let failure = if lost.is_some() {
                F::SetupFirst
            } else {
                F::Setup
            };
            return Err(self.not_set_up(failure, out));
        };
        if version(self.home).as_ref() != Some(&self.target.version)
            || edition(self.home)? != self.target.edition
        {
            return Err(Unreadable::Changed.into());
        }
        self.record.progress.child = None;
        self.record.progress.result = Some(result);
        self.done(SetupAccepted, out)?;
        Ok(result)
    }

    /// Setup answered, or never started. Where the previous version comes back,
    /// say that and nothing about an installation that stays.
    fn not_set_up(&self, failure: F<'_>, out: &mut dyn Output) -> super::Stop {
        if self.restore() {
            say(
                out,
                if self.legacy {
                    M::RestoreLegacy
                } else {
                    M::RestorePrevious
                },
            );
            return super::Stop::new(Some(Recovery::UndoMigration), None);
        }
        let mut stop = failed(out, failure);
        stop.recovery = Some(Recovery::Reconcile);
        stop
    }

    pub(super) fn deletes_accounts(&self) -> bool {
        matches!(
            self.intent().operation,
            Operation::ToStandard {
                delete_accounts: true
            }
        )
    }

    /// The approved deletion of a transaction that ends without its commit.
    pub(super) fn owed_accounts(&mut self, out: &mut dyn Output) -> Result<()> {
        let due = match self.record.progress.phase {
            SetupAccepted => self.deletes_accounts(),
            _ => self.record.progress.deletion_due,
        };
        if due {
            self.remove_accounts(out)?;
        }
        Ok(())
    }

    fn remove_accounts(&mut self, out: &mut dyn Output) -> Result<()> {
        use super::replace::approval;
        let approved = self
            .record
            .progress
            .evidence
            .as_ref()
            .ok_or(Fault::Damaged)?;
        let id = approved.accounts.clone();
        let kept = |out: &mut dyn Output, path: &Path| {
            say(
                out,
                M::AccountsChanged(Location(&self.home.path().join(path).to_string_lossy())),
            );
        };
        if id == "-" {
            let path = Path::new("accounts");
            if !matches!(self.home.inspect(path), Ok(None)) {
                kept(out, path);
            }
            return Ok(());
        }
        let name = format!(".accounts-{:032x}", self.intent().transaction);
        let staged = Path::new(&name);
        let current = Path::new("accounts");
        let mut path = current;
        let done = approved.staged;
        let started = done || matches!(self.home.inspect(staged), Ok(Some(_)));
        if started && !matches!(self.home.inspect(current), Ok(None)) {
            kept(out, current);
        }
        // Once the approval is recorded only our own unfinished deletion or a file
        // put beside it can have changed the folder. Its removal is still due.
        let checked = if started { staged } else { current };
        if !done
            && let Ok(now) = approval(self.home, checked.to_str().ok_or(Fault::Damaged)?)
            && now != id
        {
            // A name under .accounts- is deleted by the next setup. What was never
            // approved goes back under a name that nothing deletes.
            let stays = if started {
                set_back(self.home, staged)?
            } else {
                current.to_owned()
            };
            kept(out, &stays);
            return Ok(());
        }
        let mut remove = || -> Result<()> {
            if !done {
                if self.home.inspect(staged)?.is_none() {
                    let proof = self.home.evidence(current)?;
                    if approval(self.home, "accounts")? != id {
                        return Err(Fault::Damaged.into());
                    }
                    self.home.move_sibling(current, staged, &proof)?;
                }
                path = staged;
                if approval(self.home, &name)? != id {
                    return Err(Fault::Damaged.into());
                }
                self.record
                    .progress
                    .evidence
                    .as_mut()
                    .ok_or(Fault::Damaged)?
                    .staged = true;
            }
            Ok(())
        };
        if remove().is_ok() {
            #[cfg(test)]
            crate::points::at("staged", "accounts")?;
            self.store.checkpoint(&self.record)?;
            path = staged;
            if self.home.inspect(staged)?.is_none() {
                return Ok(());
            }
            match super::replace::retire_approved(self.home, staged, &id) {
                Ok(false) => {
                    say(out, M::AccountsDeleted);
                    return Ok(());
                }
                // Saved after the approval. A later setup deletes whatever still
                // stands under the staged name, so it goes back to its own.
                Ok(true) => {
                    let stays = set_back(self.home, staged)?;
                    kept(out, &stays);
                    return Ok(());
                }
                // The record ends with this setup. What was approved has to outlive it.
                Err(_) => {
                    let note = format!("{name}{}", home::APPROVED);
                    let _ = self.home.publish(Path::new(&note), id.as_bytes(), true);
                }
            }
        }
        let path = self.home.path().join(path);
        lines(
            out,
            [
                M::AccountsLeft(Location(&path.to_string_lossy())),
                M::DeleteFolder,
            ]
            .map(M::line),
        );
        Ok(())
    }

    fn shortcut(&self, worker: &mut dyn Worker, out: &mut dyn Output) {
        if self.intent().desktop == Desktop::Preserve {
            return;
        }
        let make = self.intent().desktop == Desktop::Make;
        let source = Source::Installed(self.site.proof);
        let m = match worker.run(source, Role::Shortcut { make }, out) {
            Ok(0) if make => M::ShortcutMade,
            Ok(0) => M::ShortcutGone,
            Ok(3) => M::ShortcutTaken,
            _ => M::ShortcutFailed,
        };
        say(out, m);
    }

    fn check(
        &mut self,
        result: SetupResult,
        watcher: &Handover<'_>,
        closed: &mut Closed<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        let checking = self.record.progress.phase == Committing
            || (self.record.progress.phase == Checking
                && self.record.progress.checkpoint == Checkpoint::Intent);
        if checking {
            self.begin(Checking, io.out)?;
        }
        if checking {
            self.shortcut(io.worker, io.out);
        }
        #[cfg(test)]
        crate::points::at("shortcut", "")?;
        say(io.out, M::Check);
        let mut doctor = Doctor {
            output: io.out,
            problem: None,
        };
        let code = io.worker.run(
            Source::Installed(self.site.proof),
            Role::Doctor,
            &mut doctor,
        );
        let gone = code.is_err();
        let problem = if code == Ok(0) {
            None
        } else {
            say(doctor.output, M::DoctorWarning);
            if gone {
                say(doctor.output, M::NoLongerStarts);
            }
            Some(
                doctor
                    .problem
                    .unwrap_or_else(|| "see the lines above".into()),
            )
        };
        let (status, owed) = watcher.after_doctor(result, self.keep(), io.worker, io.out);
        let lost = home::missing_watcher(self.home)?;
        if let Some(path) = lost {
            missing(io.out, path, true);
        }
        lines(io.out, closed.reopen(io.environment, true));
        if let Some(owed) = self.reopen.take() {
            lines(io.out, owed.open(self.home, io.environment, true));
        }
        if gone || lost.is_some() {
            return Err(failed(io.out, F::Problems));
        }
        self.record.progress.owed_start = owed;
        if checking {
            self.done(Checking, io.out)?;
        }
        let revision = if matches!(self.intent().operation, Operation::Repair(_)) {
            Revision::Repair
        } else {
            Revision::Update
        };
        let success =
            if self.upgrade() || !matches!(status, Watcher::Unconfirmed | Watcher::Running) {
                Success::Existing(revision, status)
            } else {
                Success::Fresh {
                    confirmed: matches!(status, Watcher::Running),
                }
            };
        let completed = self.record.progress.phase == Complete
            && self.record.progress.checkpoint == Checkpoint::Completed;
        if !completed {
            self.begin(Complete, io.out)?;
        }
        let outcome = Outcome::Installed(success, problem.as_deref().map(Detail));
        lines(io.out, outcome.last().into_iter().map(M::line));
        {
            // A previous completion may have retired the line but not yet the tag.
            if owed
                && match records::pending(self.home, &self.target.version)? {
                    State::OwedStart => false,
                    State::Interrupted(p, _) => !p.owed(&self.target.version),
                    State::Clear => true,
                }
            {
                self.store.save(
                    &Pending::new(
                        Origin::Existing(self.target.edition),
                        true,
                        self.intent().skip_startup,
                        &self.target.version,
                        None,
                    ),
                    Choice::Set,
                )?;
            }
            if !self.store.complete(owed)? {
                say(io.out, M::TagLeft);
            }
            self.record.progress.pending = owed;
            self.record.progress.tagged = file(self.home, records::TAG)?;
            self.done(Complete, io.out)?;
        }
        self.store.finish()?;
        Ok(success)
    }
}
