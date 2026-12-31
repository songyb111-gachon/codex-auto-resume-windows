//! A run handed to the process's one follower: followed on a thread of its own, or handed back.

use super::*;

#[cfg(test)]
thread_local! {
    /// Windows has no thread to give to what this thread starts.
    pub(super) static NO_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The thread a run is followed on.
fn thread(body: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    #[cfg(test)]
    if NO_THREAD.get() {
        return Err(std::io::ErrorKind::OutOfMemory.into());
    }
    car_machine::stack::try_spawn_deep("car-headless", body).map(drop)
}

impl Follower {
    /// `start(session, ...)`: follow the session's turn on a thread of its own; the session handed back where a run is
    /// live already (one at a time), and where there is no thread to follow it on.
    pub fn start(
        self: &Arc<Self>,
        session: Box<dyn Channel>,
        run: Run,
        wall: &dyn Fn() -> f64,
    ) -> Result<(), Box<dyn Channel>> {
        {
            let mut state = self.held();
            if state.run.is_some() {
                return Err(session);
            }
            let now = wall();
            state.run = Some(Live {
                stop: None,
                shown: Shown {
                    key: run.key.clone(),
                    capability: run.capability.clone(),
                    thread_id: run.thread_id.clone(),
                    started_at: now,
                    ends_by: now + run.seconds,
                },
            });
        }
        let handed = Arc::new(Mutex::new(Some((session, run))));
        let take = |handed: &Mutex<Option<(Box<dyn Channel>, Run)>>| {
            handed.lock().unwrap_or_else(PoisonError::into_inner).take()
        };
        let (follower, given) = (Arc::clone(self), Arc::clone(&handed));
        let followed = thread(move || {
            let Some((session, run)) = take(&given) else {
                return;
            };
            // D15: what escapes the follower (`told`, as the reference calls it unguarded) ends its thread quietly
            let _ = car_machine::caught::catch(|| follower.follow(session, run));
        });
        if followed.is_ok() {
            return Ok(());
        }
        self.held().run = None;
        take(&handed).map_or(Ok(()), |(session, _)| Err(session))
    }
}
