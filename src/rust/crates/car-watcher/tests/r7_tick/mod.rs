//! One real loop, with the icon's waits answered in advance and a scripted engine.
//! Each case has its own process environment, registry, installation and Codex home.
use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

use car_machine::json::{Map, Value};
use car_policy::plug::{Answer, Guarded, Hook, Plug, Surface};
use car_policy::settings::managed::Managed;
use car_store::session::Store;
use car_watcher::app::{App, EngineMaker, Start};
use car_watcher::events::Events;
use car_watcher::fail::{Failed, Res};
use car_watcher::watchloop::{self, Loop, TickEngine};

struct Questions(Arc<Mutex<Vec<Surface>>>);
impl Plug for Questions {
    fn surface(&self, name: Surface, _: &Value) -> Hook<Value> {
        self.0.lock().unwrap().push(name);
        Ok(Answer::Defer)
    }
}

struct Make {
    prepare: fn(&Store),
    build: Option<&'static str>,
    tick: Option<&'static str>,
    store: Rc<RefCell<Weak<Store>>>,
}

impl EngineMaker for Make {
    fn engine(
        &mut self,
        store: &Rc<Store>,
        _: &Map,
        _: &Managed,
        _: Arc<Guarded>,
    ) -> Res<Box<dyn TickEngine>> {
        (self.prepare)(store);
        *self.store.borrow_mut() = Rc::downgrade(store);
        if let Some(word) = self.build {
            return Err(Failed::new(word, "detail"));
        }
        Ok(Box::new(Engine {
            store: store.clone(),
            failure: self.tick,
        }))
    }
}

struct Engine {
    store: Rc<Store>,
    failure: Option<&'static str>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        // When this engine lets go, only the loop's reference may remain for try_unwrap.
        assert_eq!(Rc::strong_count(&self.store), 2);
    }
}
impl car_watcher::waking::Sleeper for Engine {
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
        match self.failure {
            Some(word) => Err(Failed::new(word, "detail")),
            None => Ok(()),
        }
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

pub fn check(
    test: &str,
    build: Option<&'static str>,
    tick: Option<&'static str>,
    verify: impl FnOnce(i32, &str, &[Surface]),
) {
    check_with(test, build, tick, |_| {}, |_| {}, verify)
}

pub fn check_with(
    test: &str,
    build: Option<&'static str>,
    tick: Option<&'static str>,
    before: fn(&mut App),
    prepare: fn(&Store),
    verify: impl FnOnce(i32, &str, &[Surface]),
) {
    const CHILD: &str = "CAR_R7_TICK_CHILD";
    if std::env::var(CHILD).as_deref() != Ok(test) {
        let root = std::env::temp_dir().join(format!("car-v0629-r7-{}-{test}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        for key in [
            "USERPROFILE",
            "HOME",
            "LOCALAPPDATA",
            "APPDATA",
            "CODEX_HOME",
            "CAR_NO_REAL_REGISTRY",
            "CAR_NO_REAL_TOAST",
            "CODEX_AUTO_RESUME_DESKTOP",
        ] {
            child.env(key, root.join(key));
        }
        let output = child
            .args(["--exact", test, "--nocapture"])
            .env(CHILD, test)
            .env("CAR_NO_REAL_IPC", "1")
            .env("CAR_NO_REAL_ENGINE", "1")
            .env("CAR_NO_POWER_ACTION", "1")
            .env(
                "CODEX_AUTO_RESUME_CODEX_EXE",
                root.join("missing/codex.exe"),
            )
            .creation_flags(car_platform::spawn::CREATE_NO_WINDOW)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    car_platform::powerdown::refuse_power_actions();
    let codex_home = std::env::var("CODEX_HOME").unwrap();
    std::fs::create_dir_all(&codex_home).unwrap();
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join("home");
    let project_root = home.join("app").to_string_lossy().into_owned();
    let paths = car_watcher::app::paths(Some(&home.to_string_lossy()), &project_root).unwrap();
    paths.ensure().unwrap();
    let events = Arc::new(Events::new());
    events.tray_started(true);
    events.closed();
    events.ask_stop();
    let store = Rc::new(RefCell::new(Weak::new()));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Start {
        paths,
        codex_home,
        events,
        host: Arc::new(car_control::host::SystemHost::new(&project_root)),
        project_root,
        maker: Box::new(Make {
            prepare,
            build,
            tick,
            store: store.clone(),
        }),
        plug: Arc::new(Guarded::new(Box::new(Questions(calls.clone())))),
        popup: car_watcher::surface::new_popup(),
    });
    before(&mut app);
    let mut state = Loop::new();
    let code = watchloop::run(&mut app, &mut state, false, None);
    let log = std::fs::read_to_string(&app.paths.log_file).unwrap();
    assert!(log.contains("watcher stopped"), "{log}");
    assert_eq!(store.borrow().strong_count(), 0);
    verify(code, &log, &calls.lock().unwrap());
}
