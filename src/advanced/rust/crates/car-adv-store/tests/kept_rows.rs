//! Both read shapes use one snapshot and retain the old entry's validation order.
use std::{path::PathBuf, sync::Arc};

use car_adv_store::state::{
    AdvancedState,
    seam::Tokens,
    sql::{int, string},
};
use car_machine::json::{self, Options, Value};

#[derive(Debug)]
struct Fixed;

impl Tokens for Fixed {
    fn hex(&self, _: usize) -> String {
        unreachable!()
    }
}

impl car_config::Links for Fixed {
    fn is_symlink(&self, _: &std::path::Path) -> bool {
        false
    }
}

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn wire(value: Value) -> String {
    json::to_string(&value, &Options::wire()).unwrap()
}

#[test]
fn absent_then_ordered_and_visible_on_the_next_read() {
    let root = std::env::temp_dir().join(format!("car-kept-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let home = Home(root);
    let path = home.0.to_str().unwrap();
    let paths = car_config::Paths::new(
        Some(path),
        path,
        &|_| None,
        car_config::Os::here(false, Arc::new(Fixed)),
    )
    .unwrap();
    let state = AdvancedState::new(
        paths,
        Arc::new(car_adv_policy::registry::shipped(false).unwrap()),
        Box::new(|| 0.0),
        Arc::new(Fixed),
    );
    assert!(state.kept_threads().unwrap().is_empty());
    assert!(state.kept_thread(&int(7)).unwrap().is_none());
    assert_eq!(state.keep_going(&int(7)).unwrap(), Value::Null);
    assert!(!state.exists());

    let a = string("11111111-1111-4111-8111-111111111111");
    let b = string("22222222-2222-4222-8222-222222222222");
    state.set_keep_going(&b, &int(4), &int(20)).unwrap();
    state.set_keep_going(&a, &int(3), &int(20)).unwrap();
    assert!(state.kept_thread(&int(7)).is_err());

    let first = state.kept_thread(&a).unwrap().unwrap();
    let second = state.kept_thread(&b).unwrap().unwrap();
    assert_eq!(
        wire(state.keep_going(&a).unwrap()),
        wire(Value::Object(first.clone()))
    );
    let before = state.kept_threads().unwrap();
    assert_eq!(before, [first.clone(), second]);
    let writer = rusqlite::Connection::open(&state.path).unwrap();
    writer.busy_timeout(std::time::Duration::ZERO).unwrap();
    writer
        .execute("DELETE FROM keep_going WHERE count=4", [])
        .unwrap();
    assert!(state.kept_thread(&b).unwrap().is_none());
    assert_eq!(state.kept_threads().unwrap(), [first]);
    let all = Value::Array(
        state
            .kept_threads()
            .unwrap()
            .into_iter()
            .map(Value::Object)
            .collect(),
    );
    assert_eq!(wire(state.keep_going(&Value::Null).unwrap()), wire(all));
}
