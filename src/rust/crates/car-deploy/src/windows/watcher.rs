//! The outgoing watcher's handover. The process scan never authorizes a
//! forced stop. Only the installation's own engine may ask it to finish.
use super::*;
use crate::event::{Engine, EngineRole as RoleCall, EngineSource, Event, Output};
use crate::output::Message;
use std::time::Duration;

fn say(out: &mut dyn Output, m: Message<'_>) {
    let _ = out.emit(Event::Line(m.line()));
}

#[derive(Default, Clone, Copy)]
struct Seen {
    host: bool,
    runtime: bool,
}
impl Seen {
    fn any(self) -> bool {
        self.host || self.runtime
    }
    fn watching(
        self,
        home: &VerifiedHome,
        engine: &mut dyn Engine,
        out: &mut dyn Output,
    ) -> Answer<bool> {
        Ok(self.host
            || (self.runtime
                && engine.run(EngineSource::Installed(home), RoleCall::WatcherRunning, out)? == 0))
    }
}

/// The observation precedes the durable pending publication. Consume it
/// only after that publication, even when a runtime was merely a candidate.
pub struct Watch<'a> {
    site: &'a Installation<'a>,
    seen: Seen,
    running: bool,
    upgrade: bool,
    was_running: bool,
}
impl Installation<'_> {
    fn candidates(&self) -> Answer<Seen> {
        let mut seen = Seen::default();
        for row in self.scan()?.rows {
            seen.host |= row.host;
            seen.runtime |= row.runtime;
        }
        Ok(seen)
    }
    pub fn watch(
        &self,
        upgrade: bool,
        pending: Option<bool>,
        owed: bool,
        picked: bool,
        engine: &mut dyn Engine,
        out: &mut dyn Output,
    ) -> Answer<Watch<'_>> {
        let seen = self.candidates()?;
        let running = seen.watching(self.proof, engine, out)?;
        Ok(Watch {
            site: self,
            seen,
            running,
            upgrade,
            was_running: running
                || pending == Some(true)
                || (upgrade && pending.is_none() && (owed || picked)),
        })
    }

    /// Rollback waits for the image and, once that has gone, the mutex.
    pub fn watcher_ended(&self, mut query_core: impl FnMut() -> Option<i32>) -> Answer<bool> {
        let deadline = self.clock.now().saturating_add(Duration::from_secs(60));
        for tick in 0..=120 {
            let scan = self.settled()?;
            if scan.occupants(crate::event::Role::Watcher)?.is_empty()
                && scan.runtime_candidates()?.is_empty()
                && query_core() == Some(1)
            {
                return Ok(true);
            }
            if tick == 120 || self.clock.now() >= deadline {
                return Ok(false);
            }
            self.clock.pause(Duration::from_millis(500));
        }
        unreachable!()
    }
}

impl<'a> Watch<'a> {
    pub fn was_running(&self) -> bool {
        self.was_running
    }
    pub(crate) fn stop_needed(&self) -> bool {
        self.seen.any()
    }
    pub fn stop(
        self,
        engine: &mut dyn Engine,
        out: &mut dyn Output,
    ) -> Result<Handover<'a>, StopFailure<'a>> {
        let mut hand = Handover {
            home: self.site.proof,
            was_running: self.was_running,
            finishing: false,
            restart: self.upgrade && self.running,
        };
        match self.request_stop(engine, out) {
            Ok(finishing) => {
                hand.finishing = finishing;
                hand.restart &= !finishing;
                Ok(hand)
            }
            Err(error) => Err(StopFailure {
                error,
                hand,
                site: self.site,
            }),
        }
    }
    fn request_stop(&self, engine: &mut dyn Engine, out: &mut dyn Output) -> Answer<bool> {
        let site = self.site;
        let mut finishing = false;
        if self.seen.any() {
            say(out, Message::StopWatcher);
            let deadline = site.clock.now().saturating_add(Duration::from_secs(60));
            let _ = engine.run(EngineSource::Installed(site.proof), RoleCall::Stop, out);
            for _ in 0..120 {
                if site.clock.now() >= deadline {
                    break;
                }
                let seen = site.candidates()?;
                if !seen.watching(site.proof, engine, out)? {
                    break;
                }
                let delay = Duration::from_millis(if seen.runtime { 5000 } else { 500 });
                let left = deadline.saturating_sub(site.clock.now());
                if !left.is_zero() {
                    site.clock.pause(left.min(delay));
                }
            }
            finishing =
                site.candidates()?.any() && site.candidates()?.watching(site.proof, engine, out)?;
            say(
                out,
                if finishing {
                    Message::PreviousRunning
                } else {
                    Message::PreviousStopped
                },
            );
        }
        Ok(finishing)
    }
}

pub struct StopFailure<'a> {
    pub error: Unreadable,
    hand: Handover<'a>,
    site: &'a Installation<'a>,
}
impl std::fmt::Debug for StopFailure<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}
impl StopFailure<'_> {
    pub fn settle(
        mut self,
        version: &str,
        skip: bool,
        engine: &mut dyn Engine,
        out: &mut dyn Output,
    ) -> Unreadable {
        if self.hand.restart {
            match self.site.candidates() {
                Ok(seen)
                    if !seen.any()
                        && engine.run(
                            EngineSource::Installed(self.site.proof),
                            RoleCall::WatcherRunning,
                            out,
                        ) == Ok(1) =>
                {
                    self.hand.on_failure(|| version.into(), skip, engine, out);
                }
                Ok(seen) if seen.host => say(out, Message::PreviousRunning),
                _ => {
                    say(out, Message::RestartFailed);
                    say(out, Message::StartAtSignIn);
                }
            }
        }
        self.error
    }
}
#[must_use]
pub struct Handover<'a> {
    home: &'a VerifiedHome<'a>,
    was_running: bool,
    finishing: bool,
    restart: bool,
}
impl<'a> Handover<'a> {
    pub(crate) fn resumed(home: &'a VerifiedHome<'a>, was_running: bool, finishing: bool) -> Self {
        Self {
            home,
            was_running,
            finishing,
            restart: false,
        }
    }
    pub fn was_running(&self) -> bool {
        self.was_running
    }
    pub fn restart_owed(&self) -> bool {
        self.restart
    }
    pub fn finishing(&self) -> bool {
        self.finishing
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    NotOwed,
    Started,
    LeftStopped,
}

/// v0.5's own setup rejects the later keep switch. Missing or malformed
/// versions use the current contract, as Get-KeepStateSetup does.
pub(crate) fn keep_state(version: &str) -> bool {
    let numeric = match version.split_once('-') {
        Some((_, "")) => return true,
        Some((v, _)) => v,
        None => version,
    };
    let mut parts = numeric.split('.');
    let mut numbers = [0u32; 3];
    for n in &mut numbers {
        let Some(word) = parts.next() else {
            return true;
        };
        if !word.bytes().all(|b| b.is_ascii_digit()) {
            return true;
        }
        let Ok(value) = word.parse() else { return true };
        *n = value;
    }
    parts.next().is_some() || numbers >= [0, 6, 0]
}

impl Handover<'_> {
    /// Called after restoring an interrupted pair of trees.
    pub fn copy_restored(&mut self) {
        self.restart |= self.was_running;
    }

    /// The migration undo or the new setup now owns the restart. A failed
    /// state restore also forbids starting a watcher over that state.
    pub fn relinquish(&mut self) {
        self.restart = false;
    }

    pub fn on_failure(
        &mut self,
        version: impl FnOnce() -> String,
        skip: bool,
        engine: &mut dyn Engine,
        out: &mut dyn Output,
    ) -> Restart {
        if !std::mem::take(&mut self.restart) {
            return Restart::NotOwed;
        }
        if self.home.home.is_some_and(crate::home::can_restart) {
            say(out, Message::Restarting);
            let role = RoleCall::Setup {
                keep: keep_state(&version()),
                skip_startup: skip,
                stopped: false,
                from: None,
            };
            if engine.run(EngineSource::Installed(self.home), role, out) == Ok(0) {
                say(out, Message::Restarted);
                return Restart::Started;
            }
        }
        say(out, Message::RestartFailed);
        say(out, Message::StartAtSignIn);
        Restart::LeftStopped
    }

    /// Save this in the target edition's pending record before registration.
    pub fn need_start(&self, keep_startup: bool) -> bool {
        !keep_startup || self.was_running
    }

    /// Only the unconfirmed result warrants one last engine question.
    /// Return the summary and whether Store::complete must retain the line.
    pub fn after_doctor(
        &self,
        setup: crate::outcome::SetupResult,
        keep_startup: bool,
        engine: &mut dyn Engine,
        out: &mut dyn Output,
    ) -> (crate::outcome::Watcher, bool) {
        use crate::outcome::{SetupResult as S, Watcher as W};
        let unconfirmed = setup == S::Unconfirmed
            && engine.run(
                EngineSource::Installed(self.home),
                RoleCall::WatcherRunning,
                out,
            ) != Ok(0);
        let summary = if unconfirmed {
            W::Unconfirmed
        } else if self.finishing {
            W::PreviousFinishing
        } else if setup == S::LeftStopped {
            W::LeftStopped
        } else if setup == S::StartedAgain {
            W::StartedAgain
        } else {
            W::Running
        };
        (
            summary,
            self.need_start(keep_startup) && (unconfirmed || self.finishing),
        )
    }
}
