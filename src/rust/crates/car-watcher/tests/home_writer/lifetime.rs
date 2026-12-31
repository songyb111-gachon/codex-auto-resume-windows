//! One Homes instance across a refusal, a failed write and a writer change.
use super::*;
use car_engine::{Backend as Port, LaunchGuard};
use car_machine::{json::Str, pyval::Py};
use car_store::{Options, Store, session::Links};
use car_watcher::{
    fail::{Fault, Res},
    homes::{HeldLock, Homes, HomesApp},
    join::engine::Driven,
    watchloop::{Adapter, TickEngine},
};
use r6_world::{NOW, World};
use std::{cell::RefCell, path::Path};

#[derive(Debug)]
struct NoLinks;

impl Links for NoLinks {
    fn is_symlink(&self, _path: &Path) -> bool {
        false
    }
}
struct Lock(bool);
impl HeldLock for Lock {
    fn identity(&self) -> Option<String> {
        Some("extra".into())
    }
    fn held(&self) -> bool {
        self.0
    }
    fn exit(&mut self) {
        self.0 = false;
    }
}

#[derive(Clone)]
struct App {
    path: String,
    exe: String,
    writer: String,
    lock: String,
    system: Arc<Stand>,
    transport: Arc<Transport>,
    world: World,
    now: Rc<Cell<f64>>,
    starts: Rc<Cell<u32>>,
    mode: &'static str,
}
impl Port for App {
    fn usage_image(&self) -> Option<car_engine::seam::UsageImage> {
        self.transport.usage_image()
    }

    fn app_identity(&self) -> Py<Value> {
        self.transport.app_identity()
    }
    fn seek_writer(&self, thread: &str) -> Py<()> {
        assert_eq!(thread, "fixture-thread");
        self.transport.seek_writer(THREAD)
    }
    fn app_for_thread(&self, thread: &str) -> Py<Value> {
        assert_eq!(thread, "fixture-thread");
        self.transport.app_for_thread(THREAD)
    }
    fn loaded(&self, thread: &str, app: &Value) -> Py<Value> {
        assert_eq!(thread, "fixture-thread");
        self.transport.loaded(THREAD, app)
    }
    fn usage(&self) -> Py<Value> {
        self.transport.0.lock().unwrap().compatible().unwrap();
        let mut answer = self.world.usage()?;
        if matches!(self.mode, "cache" | "late")
            && self.now.get() > NOW
            && let Value::Object(map) = &mut answer
        {
            map.insert("available".into(), false.into());
        }
        Ok(answer)
    }
    fn delete_queue(&self, _: &str, _: &str) -> Py<Value> {
        panic!()
    }
    fn send(&self, _: &str, _: &Str, guard: &dyn LaunchGuard) -> Py<Value> {
        if self.mode == "twice" {
            // Same writer, different image immediately before the final consent.
            self.now.set(NOW + 6.);
            change_image(&self.exe);
        } else {
            self.system.set_lock(&self.lock, vec![(30, 120)]);
        }
        if !guard.prepared() {
            return Ok(Value::Object(car_engine::py::row(vec![
                ("outcome", "not_started".into()),
                ("error_code", "queue_consent_refused".into()),
            ])));
        }
        self.starts.set(self.starts.get() + 1);
        panic!("unexpected submission")
    }
}
impl HomesApp for App {
    fn values(&self) -> Value {
        let entry = Value::Object(car_engine::py::row(vec![
            ("path", self.path.as_str().into()),
            ("alias", "extra".into()),
        ]));
        Value::Object(car_engine::py::row(vec![(
            "codex_homes",
            Value::Array(vec![entry]),
        )]))
    }
    fn info(&self, _: &str) {}
    fn record_failure(&self, _: &str, f: &Fault) {
        panic!("{f:?}")
    }
    fn now(&mut self) -> f64 {
        self.now.get()
    }
    fn monotonic(&mut self) -> f64 {
        self.now.get()
    }
    fn path_os(&self) -> Arc<dyn car_policy::settings::os::Os + Send + Sync> {
        Arc::new(car_control::host::PlatformOs)
    }
    fn default_codex_exe(&mut self) -> Option<String> {
        Some(self.exe.clone())
    }
    fn default_app_identity(&mut self) -> Res<Value> {
        Ok(Value::Null)
    }
    fn default_lock_identity(&self) -> Option<String> {
        None
    }
    fn codex_home(&self) -> String {
        String::new()
    }
    fn extra_home_lock(&mut self, _: &str) -> Result<Box<dyn HeldLock>, Adapter> {
        Ok(Box::new(Lock(true)))
    }
    fn home_backend(&mut self, _: &str, _: &str) -> Res<Box<dyn HomeBackend>> {
        Ok(Box::new(HomeTransport::new(self.transport.clone(), |_| {
            true
        })))
    }
    fn home_engine(
        &mut self,
        _: &Rc<Store>,
        _: &str,
        _: &str,
        _: &str,
        _: Rc<RefCell<Box<dyn HeldLock>>>,
    ) -> Res<Box<dyn TickEngine>> {
        let mut engine = self.world.engine();
        engine.backend = Box::new(self.clone());
        let now = self.now.clone();
        engine.clock = Box::new(move || now.get());
        let elapsed = self.now.clone();
        engine.monotonic = Box::new(move || elapsed.get() - NOW);
        if matches!(self.mode, "cache" | "late" | "twice") && self.now.get() == NOW {
            engine.usage().unwrap();
        }
        if self.mode == "blocked" {
            let transport = self.transport.clone();
            let default = self.exe.clone();
            engine.engine_state = Box::new(move || {
                Ok(if transport.0.lock().unwrap().codex_exe == default {
                    "incompatible"
                } else {
                    "verified"
                }
                .into())
            });
        }
        Ok(Box::new(Driven(engine)))
    }
}
fn change_image(path: &str) {
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(&[0])
        .unwrap();
}

pub(super) fn check() {
    assert!(run("relock"));
    assert!(run("twice"), "the second image change must stop the launch");
    assert!(run("refund"));
    assert!(run("stop"));
    assert!(run("late"), "replacement after sync reused the old reading");
    let cache = run("cache");
    let writer = run("blocked");
    assert_eq!(
        (cache, writer),
        (true, true),
        "fresh usage, compatible writer"
    );
}

fn run(mode: &'static str) -> bool {
    let root = Scratch(home());
    let extra = Scratch(home());
    let path = extra.0.to_string_lossy().into_owned();
    let image = |name: &str| {
        let file = root.0.join(name);
        fs::copy(std::env::current_exe().unwrap(), &file).unwrap();
        file.to_string_lossy().into_owned()
    };
    let exe = image("codex.exe");
    fs::create_dir(root.0.join("new")).unwrap();
    let writer = image(r"new\codex.exe");
    let locks = extra.0.join("thread-writer-locks");
    fs::create_dir(&locks).unwrap();
    let lock = locks
        .join(format!("{THREAD}.lock"))
        .to_string_lossy()
        .into_owned();
    fs::write(&lock, []).unwrap();
    let mut stand = Stand::new(
        vec![
            row(10, 1, &main_path("26.1218.6710.0"), 100, true),
            row(20, 10, &exe, 110, true),
            row(30, 10, &writer, 120, true),
        ],
        &[],
    );
    stand.signed_engines = vec![exe.clone(), writer.clone()];
    stand.set_lock(&lock, vec![(20, 110)]);
    let system = Arc::new(stand);
    let transport = Arc::new(Transport::new(Backend::new(
        system.clone(),
        &path,
        &exe,
        true,
        "1",
    )));
    let world = World {
        during_preflight: Some("busy_refund"),
        ..World::default()
    };
    let mut app = App {
        mode,
        path,
        exe,
        writer,
        lock,
        system,
        transport,
        world,
        now: Rc::new(Cell::new(NOW)),
        starts: Default::default(),
    };
    let mut options = Options::new(Arc::new(NoLinks));
    options.migrate = true;
    let store = Rc::new(Store::open_with(&root.0, options).unwrap());
    app.world.home_key = Homes::configured(&app)[0].0.clone();
    let mut record = r6_world::record();
    record.insert("home_key".into(), app.world.home_key.as_str().into());
    let mut homes = Homes::new();
    homes.sync(&mut app, &store).unwrap();
    if mode == "relock" {
        let old = homes.runs[0].lock.clone();
        let state = |homes: &Homes, app: &App| {
            let Value::Array(rows) = &homes.heartbeat(app) else {
                panic!()
            };
            let Value::Object(row) = &rows[1] else {
                panic!()
            };
            row["state"].clone()
        };
        assert_eq!(state(&homes, &app), "watched".into());
        old.borrow_mut().exit();
        let lost = state(&homes, &app);
        app.now.set(NOW + 60.);
        homes.sync(&mut app, &store).unwrap();
        assert_eq!(lost, "unavailable".into());
        assert_eq!(state(&homes, &app), "watched".into());
        assert!(!Rc::ptr_eq(&old, &homes.runs[0].lock));
        assert!(!old.borrow().held());
        return homes.runs[0].lock.borrow().held();
    }
    if mode == "twice" {
        let original = fs::metadata(&app.exe).unwrap().len();
        app.now.set(NOW + 5.);
        change_image(&app.exe);
        homes.sync(&mut app, &store).unwrap();
        app.world.current.replace(Some(record));
        homes.runs[0].engine.tick().unwrap();
        assert_eq!(fs::metadata(&app.exe).unwrap().len(), original + 2);
        let calls = app.world.calls.borrow();
        assert_eq!(
            calls.iter().filter(|s| *s == "usage").count(),
            2,
            "{calls:?}"
        );
        assert!(calls.iter().any(|s| s == "release_claim"), "{calls:?}");
        return app.starts.get() == 0;
    }
    if matches!(mode, "cache" | "late") {
        app.now.set(NOW + 4.);
        homes.sync(&mut app, &store).unwrap();
        assert_eq!(
            app.world
                .calls
                .borrow()
                .iter()
                .filter(|s| *s == "usage")
                .count(),
            1
        );
        app.now.set(NOW + 5.);
        if mode == "late" {
            homes.sync(&mut app, &store).unwrap();
        }
        change_image(&app.exe);
        if mode == "cache" {
            homes.sync(&mut app, &store).unwrap();
        }
        app.world.current.replace(Some(record));
        homes.runs[0].engine.tick().unwrap();
        let calls = app.world.calls.borrow();
        return calls.iter().filter(|s| *s == "usage").count() == 2
            && !calls.iter().any(|s| s == "reserve_ledgered");
    }
    if mode == "blocked" {
        app.system.set_lock(&app.lock, vec![(30, 120)]);
        app.world.current.replace(Some(record));
        homes.runs[0].engine.tick().unwrap();
        assert_eq!(
            app.world.current.borrow().as_ref().unwrap()["last_error"],
            "engine_incompatible".into()
        );
        assert!(
            !app.world
                .calls
                .borrow()
                .iter()
                .any(|s| s == "usage" || s == "reserve_ledgered")
        );
        app.now.set(NOW + 60.);
        homes.sync(&mut app, &store).unwrap();
        let found = app.transport.0.lock().unwrap().codex_exe == app.writer;
        return found && app.transport.app_for_thread(THREAD).unwrap() != Value::Null;
    }
    app.world.current.replace(Some(record));
    homes.runs[0].engine.tick().unwrap();
    let calls = app.world.calls.clone();
    let releases = || {
        calls
            .borrow()
            .iter()
            .filter(|s| *s == "release_claim")
            .count()
    };
    assert_eq!(releases(), 1, "{:?}", app.world.calls);
    if mode == "stop" {
        let mut state = car_watcher::watchloop::Loop::new();
        state.homes = homes;
        state.flush_refunds(None, &app.world);
        state.homes.close(&mut app);
        assert_eq!(releases(), 2);
        assert_eq!(app.starts.get(), 0);
        return app.world.current.borrow().as_ref().unwrap()["state"] != Value::from("submitting");
    }
    assert!(!homes.runs[0].engine.watch_needed().unwrap());
    assert!(
        app.transport.0.lock().unwrap().home_writer_pending(),
        "{:?}",
        calls
    );
    app.now.set(NOW + 60.);
    homes.sync(&mut app, &store).unwrap();
    assert_eq!(app.transport.0.lock().unwrap().codex_exe, app.writer);
    homes.runs[0].engine.watch().unwrap();
    assert_eq!(releases(), 2);
    assert_ne!(
        app.world.current.borrow().as_ref().unwrap()["state"],
        Value::from("submitting")
    );
    assert_eq!(app.starts.get(), 0);
    true
}
