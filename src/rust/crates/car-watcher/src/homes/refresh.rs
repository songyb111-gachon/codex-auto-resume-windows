//! Commit a replacement only when its engine and backend are both ready.
use super::*;
use crate::join::maker::{ELSEWHERE_FIRST_WAIT, ELSEWHERE_LONGEST_WAIT};

pub(super) struct Retry {
    due: f64,
    wait: f64,
    common: bool,
}

impl Homes {
    // Release the old path lock first. Never give the old engine a replacement lock.
    fn relock(
        &mut self,
        index: usize,
        app: &mut dyn HomesApp,
        store: &Rc<Store>,
        exe: &str,
    ) -> Res<()> {
        let run = &mut self.runs[index];
        run.close();
        let unavailable = || Fault::new(car_machine::lax::FaultKind::Io, "home_lock_unavailable");
        let path = run.path.clone();
        let key = run.key.clone();
        let os = app.path_os();
        if configured::problem(&*os, &Str::from(path.as_str())).is_some() {
            return Err(unavailable());
        }
        let mut lock = app.extra_home_lock(&path).map_err(|_| unavailable())?;
        let id = lock.identity();
        if !lock.held()
            || id == app.default_lock_identity()
            || self
                .runs
                .iter()
                .enumerate()
                .any(|(i, r)| i != index && r.lock.borrow().identity() == id)
            || configured::key(&*os, &Str::from(path.as_str())).as_deref() != Ok(key.as_str())
        {
            lock.exit();
            return Err(unavailable());
        }
        let held = Rc::new(std::cell::RefCell::new(lock));
        let backend = app.home_backend(&path, exe)?;
        let engine = app.home_engine(store, &path, exe, &key, Rc::clone(&held))?;
        let run = &mut self.runs[index];
        replace(&mut run.engine, engine);
        run.backend = backend;
        run.lock = held;
        run.other_home = false;
        run.asked_at = f64::NEG_INFINITY;
        Ok(())
    }

    pub(super) fn refresh_runs(
        &mut self,
        app: &mut dyn HomesApp,
        store: &Rc<Store>,
        exe: &str,
        now: f64,
    ) -> Res<()> {
        let changed = self.exe.as_deref() != Some(exe);
        self.failed
            .retain(|key, _| self.runs.iter().any(|run| run.key == *key));
        for index in 0..self.runs.len() {
            let run = &self.runs[index];
            let retry = self.failed.get_mut(&run.key);
            if let Some(retry) = retry {
                retry.common |= changed;
                if now < retry.due {
                    continue;
                }
            }
            let old = self.failed.get(&run.key);
            let previous_wait = old.map(|retry| retry.wait);
            let common = changed || old.is_some_and(|r| r.common);
            // Once a local retry is due, let the existing pair observe and
            // refund. HomeRun::refresh skips local rebuilds during retirement.
            if run.retiring && !common && old.is_none() {
                continue;
            }
            let lost = !run.retiring && !run.lock.borrow().held();
            let result = guarded(|| {
                if lost {
                    self.relock(index, app, store, exe)?;
                }
                self.runs[index].refresh(app, store, exe, now, common && !lost)
            });
            let run = &mut self.runs[index];
            match result {
                Ok(()) => {
                    self.failed.remove(&run.key);
                    run.engine.set_retiring(run.retiring);
                    run.engine.set_removal_pending(self.saved.busy);
                }
                Err(error) if error.is_newer() => return Err(error),
                Err(error) => {
                    app.record_failure("other Codex homes", &error);
                    let wait = previous_wait.map_or(ELSEWHERE_FIRST_WAIT, |wait| {
                        (2. * wait).min(ELSEWHERE_LONGEST_WAIT)
                    });
                    self.failed.insert(
                        run.key.clone(),
                        Retry {
                            due: app.monotonic() + wait,
                            wait,
                            common,
                        },
                    );
                }
            }
        }
        if changed {
            self.exe = Some(exe.to_owned());
        }
        Ok(())
    }
}
impl HomeRun {
    fn refresh(
        &mut self,
        app: &mut dyn HomesApp,
        store: &Rc<Store>,
        exe: &str,
        now: f64,
        common: bool,
    ) -> Res<()> {
        if common {
            let backend = app.home_backend(&self.path, exe)?;
            let engine =
                app.home_engine(store, &self.path, exe, &self.key, Rc::clone(&self.lock))?;
            replace(&mut self.engine, engine);
            self.backend = backend;
            self.other_home = false;
            self.asked_at = f64::NEG_INFINITY;
        }
        if !self.retiring {
            self.backend.refresh(now, &mut || {
                let new =
                    app.home_engine(store, &self.path, exe, &self.key, Rc::clone(&self.lock))?;
                replace(&mut self.engine, new);
                self.other_home = false;
                self.asked_at = f64::NEG_INFINITY;
                Ok(())
            })?;
        }
        Ok(())
    }
}
