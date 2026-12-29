use super::*;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant};

struct ClockTimer {
    at: Option<f64>,
    inspected: SyncSender<()>,
}

impl Timer for ClockTimer {
    fn due(&self) -> Option<f64> {
        if self.at.is_some() {
            let _ = self.inspected.try_send(());
        }
        self.at
    }
    fn set(&mut self, at: f64) -> Result<bool, Raised> {
        self.at = Some(at);
        Ok(true)
    }
    fn cancel(&mut self) -> Result<bool, Raised> {
        Ok(self.at.take().is_some())
    }
    fn allowed(&mut self) -> Result<bool, Raised> {
        Ok(true)
    }
}

fn armed(name: &str) -> (Case, std::path::PathBuf) {
    let home = scratch(name);
    let made = case(&home, true);
    made.held
        .state
        .move_capability(
            &Value::from(made.held.capability.as_str()),
            &Value::from("armed"),
            &car_adv_store::state::arming::Move {
                actor: Value::from("dashboard"),
                ..Default::default()
            },
        )
        .unwrap();
    (made, home)
}

fn watched(made: &Case) -> (WakeForReset, Receiver<()>, Receiver<()>) {
    let (inspected, looks) = sync_channel(2);
    let (ended, done) = sync_channel(2);
    let code = WakeForReset::new(
        made.paths.clone(),
        Some(Box::new(ClockTimer {
            at: None,
            inspected,
        })),
        Some(Box::new(move |target| {
            let ended = ended.clone();
            std::thread::spawn(move || {
                target();
                let _ = ended.send(());
            });
            Ok(())
        })),
    );
    code.bind_to(made.bound());
    (code, looks, done)
}

#[test]
fn without_another_tick_the_first_deadline_after_resume_takes_back_a_stale_timer() {
    let (made, home) = armed("stale-wait");
    let (code, looks, done) = watched(&made);
    code.apply(Some((NOW + 3600) as f64)).unwrap();
    looks.recv_timeout(Duration::from_secs(3)).unwrap();
    let start = Instant::now();
    // Let the immediate look finish, then advance the wall clock without another tick.
    std::thread::sleep(Duration::from_secs(1));
    *lock(&made.clock) = (NOW + 180) as f64;
    done.recv_timeout(Duration::from_secs(20)).unwrap();
    let elapsed = start.elapsed();
    let outcome = (looks.try_iter().count(), code.due());
    made.close();
    std::fs::remove_dir_all(home).unwrap();
    eprintln!("stale timer retired after {elapsed:?}");
    assert_eq!(outcome, (1, None));
    assert!((Duration::from_secs(14)..Duration::from_secs(21)).contains(&elapsed));
}

#[test]
fn cancelling_a_timer_releases_its_wait_and_the_next_timer_gets_a_watch() {
    let (made, home) = armed("cancel-wait");
    let (code, looks, done) = watched(&made);
    let mut delays = Vec::new();
    for idle in [Duration::from_secs(10), Duration::from_millis(40)] {
        code.apply(Some((NOW + 3600) as f64)).unwrap();
        looks.recv_timeout(Duration::from_secs(3)).unwrap();
        std::thread::sleep(idle);
        let wakes = looks.try_iter().count();
        assert_eq!(
            (wakes, done.try_recv()),
            (0, Err(std::sync::mpsc::TryRecvError::Empty))
        );
        let start = Instant::now();
        code.apply(None).unwrap();
        code.apply(None).unwrap();
        done.recv_timeout(Duration::from_secs(18)).unwrap();
        eprintln!(
            "after {idle:?} idle, {wakes} scheduled wakes, cancelled in {:?}",
            start.elapsed()
        );
        delays.push(start.elapsed());
    }
    made.close();
    std::fs::remove_dir_all(home).unwrap();
    assert!(
        delays.iter().all(|d| *d < Duration::from_secs(2)),
        "{delays:?}"
    );
}

#[test]
fn a_clock_jump_past_stale_and_a_live_timer_on_resume() {
    let (made, home) = armed("resume-clock");
    let (inspected, _) = sync_channel(1);
    let code = WakeForReset::new(
        made.paths.clone(),
        Some(Box::new(ClockTimer {
            at: None,
            inspected,
        })),
        Some(Box::new(|_| Ok(()))),
    );
    code.bind_to(made.bound());
    let now = NOW as f64;
    let mut trace = Vec::new();
    for elapsed in [179.999, 180.0, 7200.0] {
        *lock(&made.clock) = now;
        code.apply(Some(now + 3600.0)).unwrap();
        *lock(&made.clock) = now + elapsed;
        trace.push((code.look().unwrap(), code.due()));
    }
    made.close();
    std::fs::remove_dir_all(home).unwrap();
    assert_eq!(
        trace,
        [(true, Some(now + 3480.0)), (false, None), (false, None)]
    );
}
