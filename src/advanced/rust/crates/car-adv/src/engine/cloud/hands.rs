//! What the Cloud steps ask of Codex. The one place of them that starts a program.
use std::path::Path;
use std::sync::{Arc, Mutex};

use car_adv_policy::cloud::ID;
use car_adv_policy::cloud_time::{LOOK_AGE, Look, Owner};
use car_codex::system::System;
use car_codex::transport::{Backend, LaunchScope};
use car_config::Paths;
use car_machine::json::Value;
use car_platform::spawn::Spawn;

use crate::codex::cloud_apart::Apart;
use crate::codex::cloud_exec::{self, Answer, Claim, Engine, Refusal, Seen};
use crate::codex::cloud_list::{Confirmed, Coverage, confirm, scan};
use crate::codex::session::{Channel, Session};
use crate::codex::{account, credits, inuse};
use crate::engine::supervise::lock;
use crate::state::cloud::Recovery;

/// Every conversation of a list with the look its row made.
pub type Listed<'a> = &'a [(&'a str, Option<Look<'a>>)];

/// The one message of a claimed row.
pub struct Message {
    pub row: Recovery,
    pub now: i64,
    /// Whether it ends with the marker of this program.
    pub marked: bool,
}

pub trait Hands: Send + Sync {
    /// The Codex home the watcher drives.
    fn home(&self) -> Option<String>;
    /// The replies about the account and its usage, of one session. None too while the account is being switched.
    fn usage(&self) -> Option<(Value, Value)>;
    /// Whether the account may still be the one of the last reading. No program begins where it is not.
    fn stands(&self) -> bool;
    /// `take` is told once: whether the list is whole, and every conversation of it.
    fn list(
        &self,
        owner: &Owner,
        stopped: &dyn Fn() -> bool,
        take: &mut dyn FnMut(bool, Listed<'_>),
    );
    /// `take` is told once: what the search for this one conversation showed.
    fn look(
        &self,
        owner: &Owner,
        thread: &str,
        stopped: &dyn Fn() -> bool,
        take: &mut dyn FnMut(Option<&Look<'_>>),
    );
    /// The one message of a claimed row.
    fn send(
        &self,
        message: Message,
        armed: &dyn Fn() -> bool,
        guard: &mut LaunchScope<'_>,
        stopped: &dyn Fn() -> bool,
        seen: &mut dyn FnMut(Seen),
    ) -> Answer;
    /// Ask the watcher for its next tick now.
    fn wake(&self);
}

pub type BackendOf = Arc<dyn Fn(&Paths) -> Option<Backend> + Send + Sync>;

/// The Codex the watcher told. Every program here starts from what `backend` gives.
pub struct Codex {
    paths: Paths,
    backend: BackendOf,
    apart: Apart,
    /// The conversations the picker named by its own search a moment ago. The sender takes the one of its claim.
    confirmed: Mutex<Vec<Confirmed>>,
}

impl Codex {
    pub fn new(paths: &Paths) -> Self {
        Self::over(
            paths,
            Arc::new(|paths| {
                inuse::told(Some(&paths.home))?;
                crate::engine::usage::system_backend(paths).ok()
            }),
        )
    }

    pub fn over(paths: &Paths, backend: BackendOf) -> Self {
        Codex {
            paths: paths.clone(),
            backend,
            apart: Apart::new(Path::new(&paths.home)),
            confirmed: Mutex::default(),
        }
    }

    fn found(&self) -> Option<Backend> {
        (self.backend)(&self.paths)
    }
}

impl Hands for Codex {
    fn home(&self) -> Option<String> {
        inuse::told(Some(&self.paths.home)).map(|(_, home)| home.to_lowercase())
    }

    fn usage(&self) -> Option<(Value, Value)> {
        let mut session = Session::new(self.found()?, None, Some(ID), Vec::new()).ok()?;
        self.apart.reading(|| {
            let asked = session.enter().and_then(|()| {
                let account = session.call(account::READ, Some(credits::detailed()))?;
                Ok((
                    account,
                    session.call(credits::READ, Some(credits::detailed()))?,
                ))
            });
            session.exit();
            asked.ok()
        })
    }

    fn stands(&self) -> bool {
        self.apart.stands()
    }

    fn list(
        &self,
        owner: &Owner,
        stopped: &dyn Fn() -> bool,
        take: &mut dyn FnMut(bool, Listed<'_>),
    ) {
        let Some(codex) = self.found() else {
            return take(false, &[]);
        };
        let home = Path::new(&codex.codex_home);
        let begin = |system: &dyn System, spawn: &Spawn| self.apart.start(system, spawn);
        let census = scan(
            codex.system.as_ref(),
            &codex.codex_exe,
            home,
            &begin,
            stopped,
        );
        take(census.coverage == Coverage::Complete, &census.seen(owner));
    }

    fn look(
        &self,
        owner: &Owner,
        thread: &str,
        stopped: &dyn Fn() -> bool,
        take: &mut dyn FnMut(Option<&Look<'_>>),
    ) {
        let begin = |system: &dyn System, spawn: &Spawn| self.apart.start(system, spawn);
        let found = self.found().and_then(|codex| {
            let home = Path::new(&codex.codex_home);
            confirm(
                codex.system.as_ref(),
                &codex.codex_exe,
                home,
                thread,
                &begin,
                stopped,
            )
        });
        let now = found.as_ref().map_or(0, |found| found.row().at());
        let look = found
            .as_ref()
            .and_then(|found| found.row().look(owner, &[]).ok());
        take(look.as_ref());
        let mut confirmed = lock(&self.confirmed);
        confirmed.retain(|each| each.id() != thread && each.row().at() + LOOK_AGE >= now);
        confirmed.extend(found);
    }

    fn send(
        &self,
        message: Message,
        armed: &dyn Fn() -> bool,
        guard: &mut LaunchScope<'_>,
        stopped: &dyn Fn() -> bool,
        seen: &mut dyn FnMut(Seen),
    ) -> Answer {
        let Message { row, now, marked } = message;
        let mut confirmed = std::mem::take(&mut *lock(&self.confirmed));
        confirmed.retain(|each| each.id() == row.thread);
        let claim = confirmed.pop().and_then(|each| Claim::of(row, &each, now));
        let Some((claim, codex)) = claim.and_then(|claim| Some((claim, self.found()?))) else {
            return Answer::Refused(Refusal::NotStarted);
        };
        let home = Path::new(&codex.codex_home);
        let begin = |system: &dyn System, spawn: &Spawn| self.apart.start(system, spawn);
        let engine = Engine {
            start: &begin,
            marked,
            ..Engine::new(codex.system.as_ref(), &codex.codex_exe, home, armed)
        };
        cloud_exec::send(&engine, claim, guard, stopped, seen)
    }

    fn wake(&self) {
        let _ = crate::control::sendnow::wake(&self.paths);
    }
}
