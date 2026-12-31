//! The Cloud steps with another capability on beside them: both do their work.
use super::stand::*;

use car_adv::engine::markerfree;
use car_adv::engine::usage::{UsagePause, World};

pub fn shipped(id: &str) -> CapabilityDef {
    let all = car_adv_policy::registry::shipped(false).unwrap();
    all.get(id).unwrap().clone()
}

struct Idle;

impl Code for Idle {}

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
