//! The Cloud steps with another capability on beside them: both do their work.
use super::stand::*;
#[path = "restart.rs"]
mod restart;

use car_adv::capabilities::Reply;
use car_adv::engine::markerfree;
use car_adv::engine::usage::{UsagePause, World};
use car_adv::product::courier::CoreLayer;
use car_adv_courier::courier::remote;
use car_policy::plug::Answer as Told;

pub fn shipped(id: &str) -> CapabilityDef {
    let all = car_adv_policy::registry::shipped(false).unwrap();
    all.get(id).unwrap().clone()
}

struct Idle;

impl Code for Idle {
    fn tick(&mut self, _: &dyn View) -> Reply<Box<dyn Errand>> {
        Ok(Told::Defer)
    }
}

fn idle(id: &str) -> Beside {
    Beside(shipped(id), Arc::new(|_| Box::new(Idle)))
}

pub fn both(folder: &Folder, others: &[Beside]) -> Watcher {
    let watcher = Watcher::beside(folder, AT, others);
    for each in others {
        switch_of(&watcher.state(), &each.0, "armed", AT - 60);
    }
    switch(&watcher.state(), "armed", AT - 60);
    watcher
}

pub fn messages(watcher: &Watcher) -> usize {
    watcher.stand.sim().messages
}

/// The week is held at the percentage a person chose while the five hours are open again. A hold may last longer than the
/// day a conversation has after the opening: that day begins when the hold ends.
#[test]
fn a_message_waits_for_the_pause_near_a_limit_and_goes_when_it_ends() {
    for (name, ends) in [("short", OPENS + 5400), ("long", OPENS + 26 * 3600)] {
        let folder = Folder::new(&format!("pause-{name}"));
        let pause = Beside(
            shipped("usage_pause"),
            Arc::new(|paths| {
                let world = World {
                    switched: Arc::new(|_| None),
                    ..World::installed()
                };
                Box::new(UsagePause::new(paths.clone(), world))
            }),
        );
        let watcher = both(&folder, &[idle("usage_meter"), pause]);
        watcher.run(CLOSES);
        let week = format!(
            r#"[{{"bucket":"codex","window_minutes":10080,"used_percent":98,"reset_at":{ends}}}]"#
        );
        let week = car_machine::compat::loads(&week).unwrap();
        watcher
            .state()
            .save_meter(&week, &watcher.now().into())
            .unwrap();
        watcher.run(OPENS + 1200);
        watcher.run_by(240, ends);
        let sim = watcher.stand.sim();
        assert_eq!((sim.messages, sim.looks), (0, 0), "{name}");
        drop(sim);
        assert!(!watcher.words().contains(&"claimed".to_owned()));
        watcher.run(ends + 900);
        assert_eq!(messages(&watcher), 1, "{name} {:?}", watcher.words());
        assert_eq!(watcher.words().last().unwrap(), "done");
    }
}

#[test]
fn quiet_hours_and_a_policy_hold_a_message_only_for_as_long_as_they_last() {
    let folder = Folder::new("quiet");
    let watcher = Watcher::armed(&folder);
    watcher.kept_back.store(true, SeqCst);
    let morning = OPENS + 9 * 3600;
    watcher.run(OPENS + 600);
    watcher.run_by(240, morning);
    assert_eq!(messages(&watcher), 0);
    watcher.kept_back.store(false, SeqCst);
    watcher.run(morning + 600);
    assert_eq!(messages(&watcher), 1);
}

#[test]
fn a_message_carries_the_marker_only_where_no_other_does_without_it() {
    for (name, others, marked) in [
        ("alone", vec![], true),
        ("free", vec![idle(markerfree::CAPABILITY)], false),
    ] {
        let folder = Folder::new(&format!("marker-{name}"));
        let watcher = both(&folder, &others);
        watcher.run(END);
        assert_eq!(messages(&watcher), 1, "{name}");
        assert_eq!(watcher.stand.sim().marked, Some(marked), "{name}");
    }
}

/// Telegram and the local API pause through the same two calls.
#[test]
fn a_pause_from_afar_and_observe_only_hold_a_message_and_no_longer() {
    for afar in [true, false] {
        let folder = Folder::new(&format!("afar-{afar}"));
        let watcher = Watcher::armed(&folder);
        let layer = CoreLayer::new(folder.paths(), Path::new(&folder.paths().home));
        let hold = |on: bool| match (afar, on) {
            (true, true) => drop(remote::pause(&layer).unwrap()),
            (true, false) => drop(remote::lift_pause(&layer).unwrap()),
            (false, on) => assert!(watcher.store.set_observe_only(on).unwrap()),
        };
        watcher.run(OPENS - 60);
        hold(true);
        watcher.run(OPENS + 900);
        assert_eq!(messages(&watcher), 0, "{afar}");
        hold(false);
        watcher.run(OPENS + 3600);
        assert_eq!(messages(&watcher), 1, "{afar}");
    }
}

/// Asks for core's guard seven times in every tick, while it is told to.
struct Greedy(Arc<AtomicBool>);

impl Errand for Greedy {
    fn run(
        &self,
        _: &dyn View,
        guards: &mut car_policy::plug::Guards<'_>,
    ) -> Result<Value, HookFailed> {
        for _ in 0..7 {
            guards(&mut |_| Value::Null)?;
        }
        Ok(Value::Null)
    }
}

impl Code for Greedy {
    fn tick(&mut self, _: &dyn View) -> Reply<Box<dyn Errand>> {
        Ok(if self.0.load(SeqCst) {
            Told::Is(Box::new(Greedy(Arc::clone(&self.0))))
        } else {
            Told::Defer
        })
    }
}

/// Core gives out eight guards a tick to all of them together. A claim is made only where its message gets one too.
#[test]
fn a_neighbour_that_uses_up_the_guards_of_a_tick_costs_no_message() {
    let folder = Folder::new("guards");
    let asks = Arc::new(AtomicBool::new(true));
    let told = Arc::clone(&asks);
    let greedy = Beside(
        shipped("usage_meter"),
        Arc::new(move |_| Box::new(Greedy(Arc::clone(&told)))),
    );
    let watcher = both(&folder, &[greedy]);
    watcher.run(OPENS + 600);
    assert_eq!(messages(&watcher), 0);
    assert!(!watcher.words().contains(&"claimed".to_owned()));
    asks.store(false, SeqCst);
    watcher.run(OPENS + 1200);
    assert_eq!(messages(&watcher), 1);
}

/// A conversation that core knows too: it waits there, or got its message there since the limit was reached.
#[test]
fn a_conversation_that_core_continues_gets_no_second_message() {
    for sent in [false, true] {
        let folder = Folder::new(&format!("twice-{sent}"));
        let watcher = Watcher::armed(&folder);
        watcher.run(STOPS + 900);
        assert_eq!(watcher.rows().len(), 1);
        let row = format!(
            r#"{{"interruption_id":"{:064x}","thread_id":"{THREAD}","turn_id":"22222222-2222-4222-8222-222222222222",
                "completed_at":{STOPS},"started_at":{AT},"ordinal":2,"reset_at":{OPENS},"limit_type":"codex.primary",
                "uncertain":false,"category":"usage_limit"}}"#,
            7
        );
        let Value::Object(row) = &car_machine::compat::loads(&row).unwrap() else {
            unreachable!()
        };
        let added = watcher
            .store
            .register(row, watcher.now() as f64, &Default::default());
        assert!(added.unwrap());
        if sent {
            let core = Path::new(&folder.paths().state_dir).join("state.sqlite");
            let core = rusqlite::Connection::open(core).unwrap();
            let went = format!("UPDATE interruptions SET state='failed', submitted_at={OPENS}");
            assert_eq!(core.execute(&went, []).unwrap(), 1);
        }
        watcher.run(END);
        assert_eq!(messages(&watcher), 0, "{sent}");
        assert_eq!(watcher.rows()[0].state, Stage::Cancelled, "{sent}");
    }
}
