//! Recoveries an edition keeps in a place of its own count as core's do where this PC is kept awake or turned off.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use car_machine::domain::states::RecordState;
use car_machine::json::{Map, Value};
use car_policy::plug::{Guarded, HookFailed, KeptRecovery, Plug};
use car_policy::settings::managed::Managed;
use car_store::Store;
use car_watcher::afterwork::{Activity, AfterWork, Look, PowerControl, Powerdown};
use car_watcher::fail::Res;
use car_watcher::waking::{Counts, Listener, PowerPort, Waking};

const NOW: f64 = 1_800_000_000.0;

fn json(text: &str) -> Value {
    car_machine::json::from_str(text).unwrap()
}

fn kept(state: RecordState, ended_at: Option<i64>) -> KeptRecovery {
    KeptRecovery {
        id: "one".into(),
        state,
        detected_at: NOW as i64,
        reset_at: NOW as i64,
        submitted_at: None,
        ended_at,
        work_at: None,
    }
}

/// The state of the one recovery the edition keeps: None says nothing, "" keeps none.
fn rows(state: Option<&str>) -> Option<Vec<KeptRecovery>> {
    let state = state?;
    let ended = (state == "recovered").then_some(NOW as i64 + 60);
    let found = RecordState::parse(state).map(|state| kept(state, ended));
    Some(found.into_iter().collect())
}

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> (Scratch, Store) {
        let name = format!("car-edition-recoveries-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        let store = Store::open(&path, Arc::new(car_watcher::app::Probe)).unwrap();
        store.set_enabled(true, 1.0).unwrap();
        (Scratch(path), store)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Kept = Rc<RefCell<Option<&'static str>>>;

struct Control(Kept);

impl PowerControl for Control {
    fn read_power_action(&self, _: f64) -> Res<(String, Value)> {
        let armed = format!(
            r#"{{"armed":{{"nonce":"aaaaaaaaaaaaaaaa","action":"sleep","after":"all_recovered","repeat":"once",
                "grace_seconds":60,"armed_at":{NOW},"since":{NOW},"carried":["one"],"stop_at":null}}}}"#
        );
        Ok(("ok".into(), json(&armed)))
    }
    fn power_batch_end(&self, _: &Value, _: &str, _: f64) -> Res<bool> {
        Ok(true)
    }
    fn power_batch_finish(&self, _: &Value, _: f64) -> Res<Option<String>> {
        Ok(Some("done".into()))
    }
    fn power_refused(&self, _: f64) -> Res<bool> {
        Ok(true)
    }
    fn power_withheld(&self, _: f64, _: bool, _: f64) -> Res<bool> {
        Ok(true)
    }
    fn power_show(&self, _: &Value, _: &Value) -> Res<bool> {
        Ok(true)
    }
    fn plug_power(&self, _: &Value) -> Res<Option<Value>> {
        Ok(None)
    }
    fn plug_recoveries(&self) -> Option<Vec<KeptRecovery>> {
        rows(*self.0.borrow())
    }
}

struct Pc(Rc<Cell<bool>>);

impl Powerdown for Pc {
    fn available(&self, _: &Value) -> Res<(bool, Option<String>)> {
        Ok((true, None))
    }
    fn other_sessions(&self) -> Res<Value> {
        Ok(0.into())
    }
    fn idle_seconds(&self) -> Res<Value> {
        Ok(6000.into())
    }
    fn act(&self, _: &Value) -> Res<Value> {
        self.0.set(true);
        Ok(true.into())
    }
    fn last_error(&self) -> Res<Value> {
        Ok(Value::Null)
    }
}

struct Still;

impl Activity for Still {
    fn activity(&mut self, threads: &[String]) -> Res<Value> {
        assert!(threads.is_empty(), "this Codex does not know the task");
        Ok(json(r#"{"history":true,"running":0,"queued":0}"#))
    }
    fn follow_option(&self) -> Option<Value> {
        None
    }
}

/// Whether the PC slept after five minutes of looks. `last`: what the edition says from the last notice on.
fn slept(kept: &Kept, store: &Store, last: Option<&'static str>) -> bool {
    let (acted, clock) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(NOW + 60.0)));
    let (time, elapsed) = (Rc::clone(&clock), Rc::clone(&clock));
    let mut work = AfterWork::new(
        Box::new(Control(Rc::clone(kept))),
        Box::new(Pc(Rc::clone(&acted))),
        Box::new(move || time.get()),
    )
    .elapsed_by(Box::new(move || Some(elapsed.get())));
    for _ in 0..20 {
        let _ = work.look(Look {
            store,
            engine: Some(&mut Still),
            ok: true,
            waking: None,
            settings: &Value::Null,
            managed: &Managed::default(),
            log: &|_| {},
            notice: &|_: &str, _: Map, at_the_end: bool| {
                if at_the_end && last.is_some() {
                    *kept.borrow_mut() = last;
                }
                Ok(())
            },
            clock: &car_watcher::clock::LogClock::here(),
        });
        if acted.get() {
            break;
        }
        clock.set(clock.get() + 15.0);
    }
    acted.get()
}

#[test]
fn a_pc_is_turned_off_only_after_the_recoveries_an_edition_keeps() {
    let (_folder, store) = Scratch::new("power");
    for (state, last, off) in [
        (Some("waiting_reset"), None, false),
        (Some("submitting"), None, false),
        (Some("recovered"), None, true),
        // It did not go on.
        (Some("failed"), None, false),
        // One that begins to wait during the last notice.
        (Some("recovered"), Some("waiting_reset"), false),
        // The edition cannot say.
        (None, None, false),
        (Some(""), None, false),
    ] {
        let kept = Rc::new(RefCell::new(state));
        assert_eq!(slept(&kept, &store, last), off, "{state:?} {last:?}");
    }
    drop(store);
}

struct Keeps(Mutex<Option<&'static str>>);

impl Plug for Keeps {
    fn recoveries(&self) -> Result<Vec<KeptRecovery>, HookFailed> {
        rows(*self.0.lock().unwrap()).ok_or(HookFailed)
    }
}

#[path = "edition_recoveries/allowance.rs"]
mod allowance;
struct Deaf;

impl Listener for Deaf {
    fn start(&mut self) -> bool {
        true
    }
    fn stop(&mut self) {}
}

struct Port;

impl PowerPort for Port {
    fn counts(&self) -> Counts {
        Arc::new(|| Some((1.0, 1.0)))
    }
    fn listener(&self, _: Arc<dyn Fn() + Send + Sync>) -> Box<dyn Listener> {
        Box::new(Deaf)
    }
    fn keep_awake(&self, _: bool) -> bool {
        true
    }
    fn on_mains(&self) -> Option<bool> {
        Some(true)
    }
}

#[test]
fn a_pc_stays_awake_while_a_recovery_an_edition_keeps_waits() {
    let (_folder, store) = Scratch::new("awake");
    let values = json(r#"{"keep_awake":"always"}"#);
    for (state, awake) in [
        (Some("waiting_reset"), true),
        (Some("submitting"), false),
        (Some("recovered"), false),
        (Some(""), false),
        (None, false),
    ] {
        let plug = Guarded::new(Box::new(Keeps(Mutex::new(state))));
        let signal = Arc::new(|| Ok(()));
        let mut waking = Waking::new(Box::new(Port), signal, Box::new(|| NOW));
        let alone = waking.after(&store, &values, true, false, &|_| {});
        assert!(alone.unwrap().is_none(), "{state:?}");
        waking = waking.beside(Arc::new(plug));
        let kept = waking.after(&store, &values, true, false, &|_| {});
        assert_eq!(kept.unwrap().is_some(), awake, "{state:?}");
    }
    drop(store);
}
