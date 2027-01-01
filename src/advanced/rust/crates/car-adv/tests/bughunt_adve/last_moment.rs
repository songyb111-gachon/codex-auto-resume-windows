//! What happens between the look at a stopped conversation and the one request that continues it: the app is found and
//! answers in its own time.
use super::*;
use car_adv::engine::usagestop::Ipc;
use car_adv_codex::codex::ipc::Gate;
use std::sync::Mutex;
#[path = "carry_choice.rs"]
mod carry_choice;

type Meanwhile = Box<dyn FnMut() + Send>;

/// The scripted app, `meanwhile` run once while a start is prepared.
struct Slow(Arc<dyn Ipc>, Mutex<Option<Meanwhile>>);

impl Ipc for Slow {
    fn stop_turn(
        &self,
        thread: &Value,
        turn: &Value,
        gate: &mut dyn Gate,
    ) -> Result<String, car_adv::capabilities::Raised> {
        self.0.stop_turn(thread, turn, gate)
    }
    fn start_turn(
        &self,
        thread: &Value,
        text: &Value,
        gate: &mut dyn Gate,
    ) -> Result<String, car_adv::capabilities::Raised> {
        let taken = self.1.lock().unwrap().take();
        if let Some(mut act) = taken {
            act();
        }
        self.0.start_turn(thread, text, gate)
    }
}

/// How many starts were written, where `meanwhile` happened while the first was prepared.
fn started(name: &str, meanwhile: impl FnOnce(&Case, &Arc<Shared>) -> Meanwhile) -> usize {
    let log = usage_case(name, |made, shared| {
        let state = &made.held.state;
        state
            .add_continuation(
                &Value::from("a".repeat(64)),
                &Value::from("usage_pause"),
                &Value::from("after_reset"),
                &Value::from(THREAD),
                &Value::from("Continue."),
                &Value::from(42),
                &Value::from(300),
                &Value::Null,
            )
            .unwrap();
        shared.merge(&turns("interrupted"));
        *common::lock(&made.clock) = 1800003700.0;
        let slow = stop(made, shared);
        slow.with(|inner| {
            let act = Mutex::new(Some(meanwhile(made, shared)));
            inner.core.world.ipc = Arc::new(Slow(inner.core.world.ipc.clone(), act));
            inner
                .after_reset(&ScriptView(shared), &mut shared.guards())
                .unwrap();
        });
        drop(slow);
    });
    log.iter()
        .filter(|entry| {
            let entry = list(entry);
            entry[0] == Value::from("ipc.start") && entry.last() == Some(&Value::Bool(true))
        })
        .count()
}

#[test]
fn a_turn_the_person_started_meanwhile_is_not_followed_by_another() {
    assert_eq!(started("quiet", |_, _| Box::new(|| {})), 1);
    let newer = |_: &Case, shared: &Arc<Shared>| -> Meanwhile {
        let shared = shared.clone();
        Box::new(move || {
            merged(
                &shared,
                "turns",
                &format!(
                    r#"{{"latest":{{"{THREAD}":{{"status":"inProgress","ordinal":43,
                    "turn_id":"44444444-4444-4444-8444-444444444444"}}}}}}"#
                ),
            )
        })
    };
    assert_eq!(started("newer", newer), 0);
}

#[test]
fn two_watchers_that_read_the_same_one_start_it_once() {
    let both = |made: &Case, shared: &Arc<Shared>| -> Meanwhile {
        let second = Mutex::new(stop(made, shared));
        let shared = shared.clone();
        Box::new(move || {
            second.lock().unwrap().with(|inner| {
                merged(&shared, "ipc", r#"{"start":["unconfirmed","started"]}"#);
                inner
                    .after_reset(&ScriptView(&shared), &mut shared.guards())
                    .unwrap();
            });
        })
    };
    assert_eq!(started("two", both), 1);
}
