mod r6_world;
use car_machine::json::{Map, Value};
use r6_world::{NOW, World, for_thread};

fn failure(thread: &str, turn: &str, age: f64) -> Map {
    let mut row = for_thread(thread.into());
    row.insert("turn_id".into(), turn.into());
    row.insert("completed_at".into(), Value::Float(NOW - age));
    row.insert("category".into(), "usage_limit".into());
    row
}

#[test]
fn disabled_stops_follow_only_the_latest_read_in_this_engine() {
    let world = World::default();
    world.disabled.set(true);
    let mut engine = world.engine();
    world
        .failures
        .replace(vec![failure("a", "one", 10.), failure("b", "two", 5.)]);
    engine.tick().unwrap();
    assert_eq!(engine.disabled_stops().len(), 2);
    assert!(world.current.borrow().is_none());
    assert!(world.sent.borrow().is_none());
    let mut engine = world.engine();
    assert!(engine.disabled_stops().is_empty());
    engine.tick().unwrap();
    assert_eq!(engine.disabled_stops().len(), 2);
    world.failures.replace(vec![failure("a", "three", 1.)]);
    engine.tick().unwrap();
    let stops = engine.disabled_stops();
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0].turn, "three");
    assert_eq!(stops[0].category, "usage_limit");
    world
        .failures
        .replace(vec![failure("a", "three", 365. * 86400.)]);
    engine.tick().unwrap();
    assert!(engine.disabled_stops().is_empty());
    world.failures.replace(vec![failure("b", "two", 5.)]);
    engine.tick().unwrap();
    assert_eq!(engine.disabled_stops().len(), 1);
    world.disabled.set(false);
    world.current.replace(Some(failure("b", "two", 5.)));
    engine.tick().unwrap();
    assert!(engine.disabled_stops().is_empty());
}

#[test]
fn disabled_stops_keep_the_newest_within_the_bound() {
    let world = World::default();
    world.disabled.set(true);
    let mut engine = world.engine();
    world.failures.replace(
        (0..100)
            .rev()
            .map(|i| failure(&format!("t{i}"), "turn", f64::from(i)))
            .collect(),
    );
    engine.tick().unwrap();
    assert_eq!(engine.disabled_stops().len(), 16);
    assert_eq!(engine.disabled_stops()[0].thread, "t0");
}

#[test]
fn only_unrecorded_enabled_kinds_are_explained() {
    let world = World::default();
    world.disabled.set(true);
    let mut engine = world.engine();
    world.failures.replace(vec![failure("a", "one", 10.)]);
    engine.options.recoverable_categories = Some(Default::default());
    engine.tick().unwrap();
    assert!(engine.disabled_stops().is_empty());
    engine.options.recoverable_categories = None;
    world.current.replace(Some(failure("a", "one", 10.)));
    engine.tick().unwrap();
    assert!(engine.disabled_stops().is_empty());
}
