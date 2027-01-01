//! Removal is always entered under the installer mutex. On replay validate
//! the request, home and holders again before trusting any completed step.
use super::{data, names, purge, saved_accounts};
use crate::event::{Answer, EngineRole as Role, EngineSource as Source, Event, Output, Unreadable};
use crate::forward::{self, Environment, Services, Stop, Worker, end, failed, lines, say};
use crate::home::{self, Authority, Home, OWNER, REMOVING, unreadable};
use crate::outcome::{Failure as F, Outcome};
use crate::output::{Detail, Location, Message as M, Stream};
use crate::plan::{Checkpoint, Phase, REMOVE};
use crate::plugin::{Check, Core, Discovery, Plugin, Removed, transport::Transport};
use crate::records::{
    self, Fault, KEPT, Records, Store,
    journal::Stamp,
    phase::{Coordinator, Intent, PHASE, Release, RemovalProof},
};
use crate::request::{
    Answers, Archive, Asked, Desktop, Edition, ObservedHome, Operation, Origin, Refusal, Removal,
    Request,
};
use crate::transaction::{Installer, Locked};
use crate::windows::{self, Installation};
use Checkpoint::{Completed, Intent as Before};
use Phase::*;
use car_platform::{
    addremove,
    deployment::{Folder, Kind},
    registry::Registry,
    spawn::removal::Temporary,
};
use std::path::Path;

#[path = "locks.rs"]
mod locks;
#[path = "programs.rs"]
mod programs;
#[path = "proof.rs"]
mod proof;

type Result<T> = std::result::Result<T, Stop>;

pub enum Route<'a> {
    /// The verified payload, never an aside or an installed path.
    Archive(&'a Folder),
    /// The script beside the installation. No executable comes from its arguments.
    Retained(&'a Path),
}

pub struct Input<'a> {
    pub home: &'a Path,
    pub route: Route<'a>,
    pub switches: &'a [&'a str],
    pub confirmation: Option<&'a str>,
    pub progress: bool,
    pub registry: &'a dyn Registry,
    /// Absolute LocalAppData, if available. Only used after a purge.
    pub local: Option<&'a Path>,
    pub transaction: u128,
    pub stamp: Stamp,
}

fn kept(home: &Folder, named: &Path) -> Answer<()> {
    let expected = home.path().join(KEPT);
    if home::canonical(named)? != home::canonical(&expected)?
        || home
            .evidence(Path::new(KEPT))
            .map_err(unreadable)?
            .directory()
    {
        return Err(Unreadable::Changed);
    }
    Ok(())
}

/// Prepare only. The Dashboard keeps its existing handle transfer, parent
/// wait, cleanup and launch checks. It must release this pin before waiting.
pub fn retained(
    home: &Folder,
    named: &Path,
    temp: &Path,
    notes: Option<&Path>,
) -> Answer<Temporary> {
    kept(home, named)?;
    let exe = Path::new(addremove::WINDOW);
    let id = home.evidence(exe).map_err(unreadable)?;
    if id.directory() || home::inside(&home::canonical(temp)?, &home::canonical(home.path())?) {
        return Err(Unreadable::Invalid);
    }
    let copy =
        Temporary::prepare(&home.path().join(exe), home.path(), temp, notes).map_err(unreadable)?;
    home.check_entry(exe, &id).map_err(unreadable)?;
    Ok(copy)
}

impl Installer {
    pub fn uninstall(
        &self,
        input: Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> i32 {
        match self.enter(|_| Ok(())) {
            Err(_) => end(io.out, Outcome::Refused(Refusal::Busy)).code,
            Ok(lock) => lock.uninstall(input, io),
        }
    }
}

impl Locked<'_> {
    pub fn uninstall(
        &self,
        input: Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> i32 {
        match self.remove(&input, io) {
            Ok((mode, saved)) => {
                if mode == Removal::Purge {
                    locks::clean(input.local, io.out);
                }
                end(
                    io.out,
                    Outcome::Removed(mode, Location(&input.home.to_string_lossy()), saved),
                )
                .code
            }
            Err(stop) => {
                if stop.fault == Some(Fault::Unreadable(Unreadable::Changed)) {
                    say(io.out, M::Changed);
                } else if stop.fault.is_some() {
                    say(io.out, M::CannotRecordRemoval);
                }
                stop.code
            }
        }
    }

    fn remove(
        &self,
        input: &Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<(Removal, bool)> {
        let origin = Origin::Script {
            expected: None,
            updating: false,
            confirmation: input.confirmation,
        };
        let flags = Request::switches(&origin, input.switches)
            .map_err(|e| end(io.out, Outcome::Refused(e)))?;
        let binding = flags.binding(&origin);
        let keep_binding = flags.binding_for(&origin, false);
        lines(io.out, [M::Blank, M::Title, M::Blank].map(M::line));
        let dir = input.home.to_string_lossy();
        let root =
            Folder::open(input.home).map_err(|_| failed(io.out, F::NoRuntime(Location(&dir))))?;
        let home = &root;
        let _alone = self
            .alone(home)
            .ok_or_else(|| end(io.out, Outcome::Refused(Refusal::Busy)))?;
        let changed = |out: &mut dyn Output| end(out, Outcome::Refused(Refusal::RemovalChanged));
        let version = forward::version(home).unwrap_or_default();
        let now =
            proof::observe(home, &version, input.confirmation).map_err(|_| changed(io.out))?;
        let bound = Request::gate(
            origin,
            flags,
            Archive {
                edition: Edition::Standard,
                version: "",
            },
            &now,
            Answers {
                progress: input.progress,
                ..Answers::default()
            },
        )
        .map_err(|e| end(io.out, Outcome::Refused(e)))?;
        let Asked::Transaction(request) = bound
            .after_checks(|_| Err(F::RemovalStart))
            .map_err(|e| end(io.out, e))?
        else {
            return Err(failed(io.out, F::RemovalStart));
        };
        let Operation::Remove(mode) = request.operation() else {
            return Err(failed(io.out, F::RemovalStart));
        };
        if mode == Removal::Purge {
            programs::check_data(home, io.out)?;
        }
        let archive = match input.route {
            Route::Archive(folder) => {
                let payload = home::canonical(folder.path())?;
                let path = home::canonical(home.path())?;
                if home::inside(&path, &payload) || home::inside(&payload, &path) {
                    return Err(changed(io.out));
                }
                proof::file(folder, home::REQUIRED[0])?
            }
            Route::Retained(named) => {
                kept(home, named).map_err(|_| failed(io.out, F::RemovalStart))?;
                false
            }
        };
        let (prior, unfinished) =
            proof::prior(home, &binding, &keep_binding, mode).map_err(|_| changed(io.out))?;
        let saved = mode == Removal::Keep && saved_accounts(home).unwrap_or(false);
        // A cut between the last two markers has no authority to do any
        // earlier work. The completed receipt can only retire those markers.
        if let Some(ref record) = prior
            && record.progress.phase == FinishRemoval
            && record.progress.checkpoint == Completed
        {
            proof::finish(home, record, io.out)?;
        } else {
            let installed = proof::file(home, home::REQUIRED[0])?;
            let note = proof::note(home)?;
            let finishing = prior.as_ref().is_some_and(|r| {
                matches!(
                    r.progress.phase,
                    RemovePrograms | RemoveEntry | FinishRemoval
                )
            }) || (!archive && !installed);
            let verified = if finishing {
                if note.is_none() || !proof::file(home, OWNER)? {
                    return Err(failed(io.out, F::NoRuntime(Location(&dir))));
                }
                self.verify(home, Authority::InterruptedRemoval)
            } else {
                let path = proof::verify(home, archive, io.worker, io.out)?;
                self.verify(home, Authority::Core(&path))
            }
            .map_err(|_| failed(io.out, F::Unverified(Location(&dir))))?;
            let site = Installation {
                proof: &verified,
                catalog: io.environment,
                search: io.search,
                clock: io.environment,
            };
            let store = Store::inspect_only(&verified, home)?;
            proof::discard_stage(home, PHASE)?;
            if unfinished.is_some() {
                // They waited for their deletion by a change that will never end now.
                forward::accounts_back(home, io.out)?;
            }
            let record = match prior {
                Some(saved) if saved.intent.operation != Operation::Remove(mode) => {
                    // An explicit purge supersedes a keep attempt. Publish
                    // the fresh proof atomically, without a window in which
                    // either policy can be inferred from an absent receipt.
                    let next = proof::begin(&store, home, input, &now, binding, mode)?;
                    if store.coordinator()?.as_ref() != Some(&saved) {
                        return Err(changed(io.out));
                    }
                    home.write(PHASE, &next.bytes()?, true)?;
                    next
                }
                Some(saved) => saved,
                None => {
                    let next = proof::begin(&store, home, input, &now, binding, mode)?;
                    if unfinished.is_some() {
                        home.write(PHASE, &next.bytes()?, true)?;
                    }
                    next
                }
            };
            let mut run = Run {
                home,
                site: &site,
                store,
                record,
                mode,
                request,
            };
            if let Err(stop) = run.execute(input, finishing, installed, &now, io) {
                // Nothing was asked to stop. Do not turn a refused first
                // attempt into an obligation to uninstall on the next visit.
                if matches!(
                    run.record.progress.phase,
                    Confirm | VerifyOwner | CheckHolders
                ) && run.store.coordinator()?.as_ref() == Some(&run.record)
                {
                    match &unfinished {
                        // That one is as unfinished as it was.
                        Some(bytes) => drop(home.write(PHASE, bytes, true)?),
                        None => data::retire(home, Path::new(PHASE))?,
                    }
                }
                return Err(stop);
            }
        }
        if mode == Removal::Purge {
            programs::remaining(root, io.out);
        }
        Ok((mode, saved))
    }
}

struct Run<'a> {
    home: &'a Folder,
    site: &'a Installation<'a>,
    store: Store<'a>,
    record: Coordinator,
    mode: Removal,
    request: Request<'a>,
}

impl Run<'_> {
    // A completed boundary skips its effect, never a new safety check.
    fn mark(&mut self, phase: Phase, checkpoint: Checkpoint, out: &mut dyn Output) -> Result<bool> {
        let step = REMOVE
            .0
            .iter()
            .position(|s| s.phase == phase)
            .ok_or(Fault::Damaged)?;
        let index = step * 2 + usize::from(checkpoint == Completed);
        if self.record.position()? > index {
            return Ok(false);
        }
        self.record.progress.phase = phase;
        self.record.progress.checkpoint = checkpoint;
        self.store.checkpoint(&self.record)?;
        let _ = out.emit(Event::Boundary(phase, checkpoint));
        #[cfg(test)]
        crate::points::at(&format!("{phase:?}"), &format!("{checkpoint:?}"))?;
        Ok(true)
    }

    fn stopped(&self, out: &mut dyn Output) -> Result<()> {
        if self.site.confirmed_stopped() != Ok(true) {
            return Err(failed(out, F::StopUnconfirmed));
        }
        Ok(())
    }

    fn execute(
        &mut self,
        input: &Input<'_>,
        finishing: bool,
        installed: bool,
        now: &ObservedHome,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<()> {
        let home = self.home;
        let version = now.manifest;
        let site = self.site;
        let out = &mut *io.out;
        if finishing {
            self.stopped(out)?;
        }
        self.mark(Confirm, Before, out)?;
        proof::confirm(home, input.confirmation, now)?;
        self.mark(Confirm, Completed, out)?;
        self.mark(VerifyOwner, Before, out)?;
        site.proof.check(home)?;
        proof::check(home, &self.record)?;
        self.mark(VerifyOwner, Completed, out)?;
        self.mark(CheckHolders, Before, out)?;
        let closed = site
            .close_dashboards(home, io.environment, windows::Purpose::Removal, out)
            .map_err(|_| failed(out, F::StopUnconfirmed))?;
        lines(out, closed.messages);
        let blockers = site
            .blockers(home, closed.unsaved != 0, closed.stuck != 0)
            .map_err(|_| failed(out, F::StopUnconfirmed))?;
        if !blockers.is_empty() {
            let count = blockers.len() - 1;
            lines(out, blockers.into_iter().take(count));
            return Err(failed(out, F::Blocked));
        }
        self.mark(CheckHolders, Completed, out)?;
        for name in [REMOVING, OWNER] {
            proof::discard_stage(home, name)?;
        }
        if finishing {
            say(out, M::ResumeRemoval);
        }
        if self.mark(Phase::Stop, Before, out)? {
            proof::check(home, &self.record)?;
            proof::confirm(home, input.confirmation, now)?;
            self.store
                .mark_root()
                .map_err(|_| failed(out, F::RemovalRecord))?;
            if !finishing {
                say(out, M::Unregister);
                let legacy = !installed && proof::legacy(home)?;
                let source = if installed || legacy {
                    Source::Installed(site.proof)
                } else {
                    Source::Archive
                };
                if self.mode == Removal::Purge && proof::note(home)?.is_some() {
                    self.store.removing(self.mode)?;
                }
                self.ask_engine(source, io.worker, out)?;
            }
            self.stopped(out)?;
            self.mark(Phase::Stop, Completed, out)?;
        } else {
            self.stopped(out)?;
        }
        if self.mark(Unregister, Before, out)? {
            self.store.removing(self.mode)?;
            // A choice that cannot be read is none.
            let choice = !matches!(self.store.pick(), Err(Fault::Damaged | Fault::Newer(_)));
            if self.mode == Removal::Keep && !version.is_empty() && choice {
                forward::restore_pick(home, &self.store, site, io.worker, version, out)?;
            }
            Records::retire(home, records::PENDING)?;
            let _ = Records::retire(home, records::CHOICE);
            self.mark(Unregister, Completed, out)?;
        }
        if !proof::file(home, OWNER)? || proof::note(home)?.is_none() {
            return Err(failed(out, F::RemovalRecord));
        }
        if self.mark(ResolvePlugin, Before, out)? {
            if let Discovery::Ready(cli) =
                Discovery::find(io.environment, Check::Now(Core::Verifier))
            {
                let plugin = Plugin {
                    home: site.proof,
                    name: self.request.plugin(),
                };
                match plugin.remove(&cli, io.transport, out) {
                    Ok(Removed::KeepRuntime(f)) => return Err(failed(out, f)),
                    Ok(_) => {}
                    Err(_) => {
                        say(out, M::PluginUnreadable);
                        return Err(failed(out, F::Plugin));
                    }
                }
            }
            self.mark(ResolvePlugin, Completed, out)?;
        }
        say(out, M::RemoveFiles);
        self.stopped(out)?;
        proof::check(home, &self.record)?;
        if self.mark(PurgeRemainder, Before, out)? {
            if self.mode == Removal::Purge {
                if let Err(stop) =
                    proof::check(home, &self.record).and_then(|_| self.restore_markers())
                {
                    programs::report_data(home, out);
                    return Err(stop);
                }
                let left = purge(site.proof, home)?;
                if !left.is_empty() {
                    say(out, M::StateHeld);
                    names(&left, &mut |m| say(out, m));
                    programs::report_data(home, out);
                    return Err(failed(out, F::StateHeld));
                }
            }
            self.mark(PurgeRemainder, Completed, out)?;
        }
        if self.mark(RemovePrograms, Before, out)? {
            site.release_launchers(windows::Reason::Uninstall, io.environment, out)?;
            self.stopped(out)?;
            self.programs(out)?;
            self.store.retire_journal()?;
            self.mark(RemovePrograms, Completed, out)?;
        }
        if self.mark(RemoveEntry, Before, out)? {
            proof::check(home, &self.record)?;
            self.stopped(out)?;
            if let Err(e) = super::unregister(site.proof, input.registry, out) {
                say(out, M::EntryFailed(Detail(e.0)));
                return Err(failed(out, F::Entry));
            }
            #[cfg(test)]
            crate::points::at("removed", "entry")?;
            self.mark(RemoveEntry, Completed, out)?;
        }
        self.mark(FinishRemoval, Before, out)?;
        self.finish_files(out)?;
        self.mark(FinishRemoval, Completed, out)?;
        proof::finish(home, &self.record, out)
    }
}
