//! A settings file put back from a copy can have the length and the time of the one it replaces. The watcher sees the
//! other file all the same: at its tick, and at the last look before a continuation is handed over.
use car_machine::json::{Map, Value};
use car_policy::plug::Guarded;
use car_policy::settings::managed::Managed;
use car_watcher::app::{App, EngineMaker};
use car_watcher::events::Events;
use car_watcher::fail::Res;
use car_watcher::join::Bound;
use car_watcher::watchloop::{TickEngine, World};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

#[path = "r7_tick/isolated.rs"]
mod isolated;

type Check = Rc<RefCell<Option<Box<dyn Fn(bool) -> bool>>>>;

struct Engine(Check);
impl car_watcher::waking::Sleeper for Engine {
    fn watch_stop(&mut self, check: Box<dyn Fn(bool) -> bool>) {
        *self.0.borrow_mut() = Some(check);
    }
    fn after_sleep(&mut self, _: f64, _: f64, _: f64) -> Res<()> {
        Ok(())
    }
}
impl car_watcher::afterwork::Activity for Engine {
    fn activity(&mut self, _: &[String]) -> Res<Value> {
        Ok(Value::Null)
    }
    fn follow_option(&self) -> Option<Value> {
        None
    }
}
impl TickEngine for Engine {
    fn tick(&mut self) -> Res<()> {
        Ok(())
    }
    fn watch_needed(&mut self) -> Res<bool> {
        Ok(false)
    }
    fn watch(&mut self) -> Res<()> {
        Ok(())
    }
    fn last_usage(&mut self) -> Res<Option<(Value, Value)>> {
        Ok(None)
    }
    fn detection_failed(&self) -> Option<bool> {
        Some(false)
    }
    fn handed_waits(&self) -> Map {
        Map::new()
    }
    fn apply_policy(&mut self, _: &Value, _: &Managed) {}
    fn set_retiring(&mut self, _: bool) {}
    fn latest_failures(&mut self, _: f64) -> Res<Vec<Value>> {
        Ok(Vec::new())
    }
}

struct Make(Check);
impl EngineMaker for Make {
    fn bind(&mut self, _: Bound) {}
    fn refresh_codex_exe(&mut self, _: Option<String>) {}
    fn engine(
        &mut self,
        _: &Rc<car_store::Store>,
        _: &Map,
        _: &Managed,
        _: Arc<Guarded>,
    ) -> Res<Box<dyn TickEngine>> {
        Ok(Box::new(Engine(self.0.clone())))
    }
}

fn quiet_from(app: &App) -> Option<Value> {
    app.harness_settings().1.get("quiet_hours_start").cloned()
}

#[test]
fn another_file_of_the_same_length_and_time_is_another_file() {
    let last_look: Check = Rc::default();
    let Some(mut start) = isolated::start(
        "another_file_of_the_same_length_and_time_is_another_file",
        Box::new(Make(last_look.clone())),
    ) else {
        return;
    };
    // This watcher was not asked to stop.
    start.events = Arc::new(Events::new());
    let file = std::path::PathBuf::from(&start.paths.settings_file);
    let text = |from: &str| {
        format!(r#"{{"config_version":2,"quiet_hours_start":"{from}","quiet_hours_end":"07:00"}}"#)
    };
    std::fs::write(&file, text("23:00")).unwrap();
    let mut app = App::new(start);
    let (store, _) = app.open_store().unwrap();
    app.enter_home_lock().unwrap();
    let _engine = app.engine(&store).unwrap();
    let refuses = || last_look.borrow().as_ref().unwrap()(true);
    assert_eq!(quiet_from(&app), Some("23:00".into()));
    assert!(!refuses(), "the file the watcher read lets a send through");

    let before = std::fs::metadata(&file).unwrap();
    let written_over = |from: &str| std::fs::write(&file, text(from)).unwrap();
    let put_in_place = |from: &str| {
        let copy = file.with_file_name("restored");
        std::fs::write(&copy, text(from)).unwrap();
        std::fs::rename(&copy, &file).unwrap();
    };
    for (from, replace) in [
        ("21:00", &written_over as &dyn Fn(&str)),
        ("20:00", &put_in_place),
    ] {
        // Past one step of the clock a volume keeps.
        std::thread::sleep(std::time::Duration::from_millis(30));
        replace(from);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(before.modified().unwrap())
            .unwrap();
        let now = std::fs::metadata(&file).unwrap();
        assert_eq!(
            (now.len(), now.modified().unwrap()),
            (before.len(), before.modified().unwrap())
        );
        assert!(refuses(), "sent on the quiet hours of a file that is gone");
        app.refresh_settings(None);
        assert_eq!(quiet_from(&app), Some(from.into()));
        assert!(!refuses(), "read again, and the same since");
    }
    app.exit_home_lock();
}
