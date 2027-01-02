use super::r7_tick::{Engine, isolated};
use car_machine::json::{Map, Value};
use car_policy::{plug::Guarded, settings::managed::Managed};
use car_store::session::Store;
use car_watcher::{
    app::{App, EngineMaker},
    fail::Res,
    watchloop::{self, Loop, TickEngine},
};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

struct Discovery {
    save: Rc<RefCell<Option<PathBuf>>>,
    calls: Rc<RefCell<Vec<Value>>>,
}

impl EngineMaker for Discovery {
    fn engine(
        &mut self,
        store: &Rc<Store>,
        _: &Map,
        _: &Managed,
        _: Arc<Guarded>,
    ) -> Res<Box<dyn TickEngine>> {
        if let Some(path) = self.save.borrow_mut().take() {
            std::fs::write(
                path,
                r#"{"quiet_hours_start":"00:00","quiet_hours_end":"23:59"}"#,
            )
            .unwrap();
        }
        Ok(Box::new(Engine {
            store: store.clone(),
            failure: None,
            policy: Some(self.calls.clone()),
            usage: None,
        }))
    }
}

pub(super) fn check(test: &str, edit: bool) {
    let save = Rc::default();
    let calls = Rc::default();
    let maker = Discovery {
        save: Rc::clone(&save),
        calls: Rc::clone(&calls),
    };
    let Some(start) = isolated::start(test, Box::new(maker)) else {
        return;
    };
    if edit {
        *save.borrow_mut() = Some(start.paths.path(car_config::Which::SettingsFile).to_owned());
    }
    assert_eq!(
        watchloop::run(&mut App::new(start), &mut Loop::new(), false, None),
        0
    );
    let expected = if edit {
        vec![Value::from("00:00"), "tick".into()]
    } else {
        vec!["tick".into()]
    };
    assert_eq!(*calls.borrow(), expected);
}

/// An engine with one usage reading, and a store whose first heartbeat fails.
struct Reading {
    state: Rc<RefCell<Option<PathBuf>>>,
    read: Rc<RefCell<(f64, Value)>>,
}

impl EngineMaker for Reading {
    fn engine(
        &mut self,
        store: &Rc<Store>,
        _: &Map,
        _: &Managed,
        _: Arc<Guarded>,
    ) -> Res<Box<dyn TickEngine>> {
        let busy = "CREATE TRIGGER busy BEFORE INSERT ON watcher_status
            BEGIN SELECT RAISE(ABORT,'busy'); END";
        if self
            .state
            .borrow_mut()
            .replace(store.path.clone())
            .is_none()
        {
            let db = car_store::session::connect(&store.path).unwrap();
            db.execute_batch(busy).unwrap();
        }
        let (at, used) = self.read.borrow().clone();
        let window = Map::from([
            ("bucket".into(), "codex".into()),
            ("window".into(), "primary".into()),
            ("used_percent".into(), used),
            ("window_minutes".into(), 300.into()),
            ("reset_at".into(), 1_800_010_000.into()),
        ]);
        let windows = Value::Array(vec![Value::Object(window)]);
        Ok(Box::new(Engine {
            store: store.clone(),
            failure: None,
            policy: None,
            usage: Some((at.into(), windows)),
        }))
    }
}

/// A heartbeat that was not written told nobody anything: the next one carries the reading. One the state would never
/// take costs one heartbeat, not every one from then on.
pub(super) fn reading(test: &str) {
    let state = Rc::new(RefCell::new(None));
    let read = Rc::new(RefCell::new((1_800_000_000.0, Value::from(12))));
    let maker = Reading {
        state: Rc::clone(&state),
        read: Rc::clone(&read),
    };
    let Some(start) = isolated::start(test, Box::new(maker)) else {
        return;
    };
    let (mut app, mut every) = (App::new(start), Loop::new());
    let mut told = || {
        assert_eq!(watchloop::run(&mut app, &mut every, false, None), 0);
        let path = state.borrow().clone().unwrap();
        let db = car_store::session::connect(&path).unwrap();
        db.execute_batch("DROP TRIGGER IF EXISTS busy").unwrap();
        db.query_row(
            "SELECT max(last_tick_at), max(usage_at) FROM watcher_status",
            [],
            |row| Ok((row.get::<_, Option<f64>>(0)?, row.get::<_, Option<f64>>(1)?)),
        )
        .unwrap()
    };
    assert_eq!(told(), (None, None));
    let first = told();
    assert_eq!(first.1, Some(1_800_000_000.0));
    let huge = car_machine::json::from_str(&"9".repeat(400)).unwrap();
    read.replace((1_800_000_060.0, huge));
    assert_eq!(told(), first);
    let next = told();
    assert!(next.0 > first.0);
    assert_eq!(next.1, first.1);
}
