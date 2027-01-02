//! Use the actual history reader, rollout hints and draft file on a scratch home.
#[path = "repeat/world.rs"]
mod world;
mod meter {
    pub fn passed(_: &str) {}
}

use car_control::host::SystemHost;
use car_machine::json::Value;
use car_policy::plug::Guarded;
use car_watcher::join::engine::Words;
use std::sync::{Arc, atomic::Ordering};
use world::{BASE, World};

#[test]
fn a_newer_turn_blocks_the_old_wait_and_a_fresh_reset_replaces_the_old_hint() {
    let mut w = World::new("conversation-switch", &|_, _, _| Arc::new(Guarded::null()));
    let folder = "a".repeat(64);
    w.engine.default_home_key = folder.clone();
    w.store.note_default_home(&folder).unwrap();
    let draft = w.store.state_dir.join("once-words.json");
    let file = draft.to_str().unwrap();
    let host = Arc::new(SystemHost::new(""));
    w.engine.once_words = Some(Box::new(Words::of(file.into(), host.clone())));
    let words = car_control::oncewords::OnceWords::of(file, host.as_ref());
    let later = w.new_conversation();
    let latest = w.new_conversation();
    let root = w.codex(|home| {
        for thread in [&later, &latest] {
            home.fail_usage(thread, BASE, BASE + 600.);
        }
        home.root.clone()
    });
    w.tick(1.);
    let id = w.record(&latest);
    assert_eq!(w.state(&latest).0, "waiting_reset");
    assert!(
        words
            .put(
                &id,
                &Value::from("For this attempt only"),
                Some(BASE),
                || Ok::<_, ()>(())
            )
            .unwrap()
    );
    for thread in [&later, &latest] {
        w.store.cancel_thread(thread, BASE + 2., "gui").unwrap();
        w.store
            .set_thread_enabled(thread, true, "gui", Some(BASE + 3.))
            .unwrap();
    }
    w.codex(|home| home.complete(&later, BASE + 4.));
    let path = root
        .join("sessions")
        .join(format!("rollout-{latest}.jsonl"));
    let rollout = std::fs::read_to_string(&path).unwrap();
    let corrected = rollout.replace(
        &((BASE + 600.) as i64).to_string(),
        &((BASE + 900.) as i64).to_string(),
    );
    assert_ne!(corrected, rollout);
    std::fs::write(path, corrected).unwrap();
    w.sim.outcome.store(world::QUEUED, Ordering::SeqCst);
    w.tick(5.);
    assert_eq!(w.state(&later).0, "cancelled");
    assert_eq!(w.state(&latest).0, "waiting_reset");
    assert_eq!(w.record(&latest), id);
    assert_eq!(
        w.store.get(&id).unwrap().unwrap()["reset_at"],
        Value::Float(BASE + 900.)
    );
    assert_eq!(words.words(&id).unwrap(), None);
    w.tick(700.);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
    w.tick(300.);
    w.tick(1.);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
    assert_eq!(w.state(&later).0, "cancelled");
    assert_eq!(w.store.all_records().unwrap().len(), 2);
}

#[path = "../../car-control/tests/twin_common/mod.rs"]
mod twin_common;

#[test]
fn cancel_all_after_the_first_return_is_final() {
    let m = twin_common::made("switch-cancel-all");
    let mut w = World::at(&m.folder, BASE, &|_, _, _| Arc::new(Guarded::null()));
    let thread = w.new_conversation();
    w.codex(|home| home.fail_usage(&thread, BASE, BASE + 600.));
    w.tick(1.);
    let id = w.record(&thread);
    let name = Value::from(thread.as_str());
    m.control.cancel_thread(&name, "gui").unwrap();
    m.control.set_thread_enabled(&name, true, "gui").unwrap();
    w.tick(1.);
    assert_eq!(w.state(&thread).0, "waiting_reset");
    m.control.cancel_all_pending("gui").unwrap();
    assert_eq!(w.state(&thread).0, "cancelled");
    m.control.cancel_thread(&name, "gui").unwrap();
    m.control.set_thread_enabled(&name, true, "gui").unwrap();
    w.tick(1000.);
    assert_eq!(w.record(&thread), id);
    assert_eq!(w.state(&thread).0, "cancelled");
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
}

#[test]
fn diagnostics_offers_the_switch_for_the_marked_failure_only() {
    use car_control::host::{Host, PlatformOs};
    let m = twin_common::made("switch-checkup");
    *m.host.moved.lock().unwrap() = BASE + 5. - 1_790_000_000.;
    let mut w = World::at(&m.folder, BASE, &|_, _, _| Arc::new(Guarded::null()));
    w.engine.default_home_key =
        car_policy::settings::homes::key(&PlatformOs, &m.host.codex_home().into()).unwrap();
    let thread = w.new_conversation();
    w.codex(|home| home.fail_usage(&thread, BASE, BASE + 600.));
    w.tick(1.);
    m.control
        .cancel_thread(&thread.as_str().into(), "gui")
        .unwrap();
    let paths = m.control.paths.clone();
    let check = car_watcher::checkhost::WatcherHost::new(
        m.host.clone(),
        Arc::new(Guarded::null()),
        Arc::new(move |_| Ok(paths.clone())),
        Arc::new(|| Ok(Value::Null)),
    )
    .with_key(b"example");
    let home = m.folder.join("home");
    let result = check.window_checkup(&home).unwrap().into_object().unwrap();
    let Some(Value::Object(button)) = result.get("off_conversation") else {
        panic!("{result:?}")
    };
    assert_eq!(button["thread_id"], Value::from(thread.as_str()));
    w.store
        .cancel_interruption(&w.record(&thread), BASE + 6., "gui")
        .unwrap();
    let result = check.window_checkup(&home).unwrap().into_object().unwrap();
    assert!(!result.contains_key("off_conversation"));
}

#[test]
fn a_switch_after_the_usual_draft_sweep_does_not_carry_words_across_cancellation() {
    let mut w = World::new("switch-after-sweep", &|_, _, _| Arc::new(Guarded::null()));
    let draft = w.store.state_dir.join("once-words.json");
    let file = draft.to_str().unwrap();
    let host = Arc::new(SystemHost::new(""));
    w.engine.once_words = Some(Box::new(Words::of(file.into(), host.clone())));
    let words = car_control::oncewords::OnceWords::of(file, host.as_ref());
    let thread = w.new_conversation();
    w.codex(|home| home.fail_usage(&thread, BASE, BASE + 600.));
    w.tick(1.);
    let id = w.record(&thread);
    assert!(
        words
            .put(&id, &Value::from("Old draft"), Some(BASE), || Ok::<_, ()>(
                ()
            ))
            .unwrap()
    );
    w.store.cancel_thread(&thread, BASE + 2., "gui").unwrap();
    w.store
        .set_thread_enabled(&thread, true, "gui", Some(BASE + 3.))
        .unwrap();
    // The watcher already swept drafts while the record was waiting.
    w.clock.turn(4.);
    w.engine.collect().unwrap();
    assert_eq!(w.state(&thread).0, "waiting_reset");
    assert_eq!(words.words(&id).unwrap(), None);
}
