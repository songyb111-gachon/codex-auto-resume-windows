//! What wakes this PC, keeps it awake and turns it off counts the conversations of Codex Cloud.
use super::pairs::{both, messages, shipped};
use super::stand::*;

use car_adv::capabilities::Raised;
use car_adv::engine::wake::{Timer, WakeForReset};
use car_policy::classify::power::waiting;
use car_policy::settings::poweraction::{Facts, decide};

/// When the timer is set for, and whether this PC is kept awake.
#[derive(Clone, Default)]
struct Alarm(Arc<Mutex<(Option<f64>, bool)>>);

impl Timer for Alarm {
    fn due(&self) -> Option<f64> {
        self.0.lock().unwrap().0
    }
    fn set(&mut self, at: f64) -> Result<bool, Raised> {
        self.0.lock().unwrap().0 = Some(at);
        Ok(true)
    }
    fn cancel(&mut self) -> Result<bool, Raised> {
        Ok(self.0.lock().unwrap().0.take().is_some())
    }
    fn allowed(&mut self) -> Result<bool, Raised> {
        Ok(true)
    }
    fn stay(&mut self, on: bool) {
        self.0.lock().unwrap().1 = on;
    }
    fn staying(&self) -> bool {
        self.0.lock().unwrap().1
    }
}

#[test]
fn this_pc_wakes_for_a_conversation_and_stays_awake_until_its_message_went() {
    let folder = Folder::new("wake");
    let alarm = Alarm::default();
    let timer = alarm.clone();
    let wake = Beside(
        shipped("wake_for_reset"),
        Arc::new(move |paths| {
            let timer = Box::new(timer.clone());
            Box::new(WakeForReset::new(
                paths.clone(),
                Some(timer),
                Some(Box::new(|_| Ok(()))),
            ))
        }),
    );
    let watcher = both(&folder, &[wake]);
    watcher.run(STOPS + 900);
    assert_eq!(watcher.rows().len(), 1);
    assert_eq!(alarm.due(), Some((OPENS - 120) as f64));
    assert!(!alarm.staying());
    // It sleeps until the timer.
    watcher.stand.clock.store(OPENS - 120, SeqCst);
    while messages(&watcher) == 0 {
        watcher.run(watcher.now() + 1);
        assert!(alarm.staying() || messages(&watcher) == 1);
        assert!(watcher.now() < OPENS + 600);
    }
    watcher.run(OPENS + 700);
    assert_eq!(messages(&watcher), 1);
    assert!(!alarm.staying());
    assert_eq!(alarm.due(), None);
}

/// How many recoveries keep this PC awake, and what the power action that is armed since `AT` does.
fn asked(watcher: &Watcher) -> (i64, String) {
    let rows = watcher
        .shared
        .enter(|runtime| runtime.recoveries())
        .unwrap();
    let rows: Vec<Value> = rows.iter().map(|each| each.row().into()).collect();
    let count = waiting(&Value::Array(rows.clone())).unwrap();
    let armed = format!(
        r#"{{"armed":{{"nonce":"aaaaaaaaaaaaaaaa","action":"sleep","after":"all_recovered","repeat":"once",
            "grace_seconds":60,"armed_at":{AT},"since":{AT},"carried":[],"stop_at":null}}}}"#
    );
    let mut facts = Facts::new(Value::from(watcher.now()));
    facts.read = "ok".into();
    facts.document = car_machine::compat::loads(&armed).unwrap();
    facts.rows = rows;
    facts.saw_open = true;
    let found = decide(&facts).unwrap();
    (count, found.word.unwrap_or(found.verdict).to_owned())
}

#[test]
fn this_pc_is_not_turned_off_before_the_message_of_a_conversation_went() {
    let folder = Folder::new("power");
    let watcher = Watcher::armed(&folder);
    let said = |count, word: &str| (count, word.to_owned());
    assert_eq!(asked(&watcher), said(0, "no_batch"));
    watcher.run(STOPS + 900);
    assert_eq!(asked(&watcher), said(1, "recovery_open"));
    // Its turn goes on in the Cloud and holds nothing.
    let (reached, held) = channel();
    let (go, on) = channel();
    watcher.stand.sim().hold = Some((Answering, reached, on));
    while held.try_recv().is_err() {
        assert_eq!(asked(&watcher), said(1, "recovery_open"));
        assert!(watcher.now() < END);
        watcher.tick();
        if messages(&watcher) == 0 {
            watcher.rest();
        } else {
            held.recv_timeout(std::time::Duration::from_secs(60))
                .unwrap();
            break;
        }
        watcher.stand.takes(30);
    }
    assert_eq!(asked(&watcher), said(0, "go"));
    go.send(()).unwrap();
    watcher.rest();
    assert_eq!(asked(&watcher), said(0, "go"));
    switch(&watcher.state(), "off", watcher.now());
    watcher.stand.takes(60);
    assert_eq!(asked(&watcher), said(0, "no_batch"));
}

/// Nothing waits for an account that is not signed in, and what it left did not go on.
#[test]
fn a_conversation_of_another_account_keeps_this_pc_neither_on_nor_awake() {
    let folder = Folder::new("power-other");
    let watcher = Watcher::armed(&folder);
    watcher.run(STOPS + 900);
    let other = Scope::new("somebody", "workspace").unwrap();
    let reading = car_adv_policy::cloud_time::Reading {
        owner: Owner::new(&other, "home").unwrap(),
        usage: car_adv_policy::cloud_time::Usage::Open,
        at: watcher.now(),
    };
    watcher.state().note_cloud_usage(reading, 0).unwrap();
    assert_eq!(asked(&watcher), (0, "not_met".to_owned()));
}
