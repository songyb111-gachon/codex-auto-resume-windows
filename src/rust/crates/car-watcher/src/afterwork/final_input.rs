use super::*;
use std::{cell::Cell, rc::Rc, sync::Arc};

struct Control;
impl PowerControl for Control {
    fn power_batch_finish(&self, _: &Value, _: f64) -> Res<Option<String>> {
        Ok(Some("done".into()))
    }
    fn read_power_action(&self, _: f64) -> Res<(String, Value)> {
        unreachable!()
    }
    fn power_batch_end(&self, _: &Value, _: &str, _: f64) -> Res<bool> {
        unreachable!()
    }
    fn power_refused(&self, _: f64) -> Res<bool> {
        Ok(true)
    }
    fn power_show(&self, _: &Value, _: &Value) -> Res<bool> {
        Ok(true)
    }
    fn plug_power(&self, _: &Value) -> Res<Option<Value>> {
        unreachable!()
    }
}
#[derive(Default)]
struct Pc {
    active: Cell<bool>,
    acted: Cell<bool>,
}
impl Powerdown for Rc<Pc> {
    fn available(&self, _: &Value) -> Res<(bool, Option<String>)> {
        Ok((true, None))
    }
    fn other_sessions(&self) -> Res<Value> {
        Ok(0.into())
    }
    fn idle_seconds(&self) -> Res<Value> {
        Ok(if self.active.get() { 0 } else { 600 }.into())
    }
    fn act(&self, _: &Value) -> Res<Value> {
        self.acted.set(true);
        Ok(true.into())
    }
    fn last_error(&self) -> Res<Value> {
        Ok(Value::Null)
    }
}
#[test]
fn input_during_the_final_notice_prevents_power() {
    let path = std::env::temp_dir().join(format!("car-v0629-mtry-input-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let store = Store::open(&path, Arc::new(crate::app::Probe)).unwrap();
    store.set_enabled(true, 1.).unwrap();
    let armed = Value::Object(map([
        ("action", "sleep".into()),
        ("nonce", "aaaaaaaaaaaaaaaa".into()),
    ]));
    for (active, stopped) in [(false, false), (true, false), (false, true)] {
        let stop = Rc::new(Cell::new(false));
        let signal = stop.clone();
        let pc = Rc::new(Pc::default());
        let mut work = AfterWork::new(
            Box::new(Control),
            Box::new(AtRequest(pc.clone(), move || signal.get())),
            Box::new(|| 500.),
        );
        let notice = |_: &str, _: Map, last: bool| {
            if last {
                pc.active.set(active);
                stop.set(stopped)
            }
            Ok(())
        };
        let mut look = Look {
            store: &store,
            engine: None,
            ok: true,
            waking: None,
            settings: &Value::Null,
            managed: &Managed::default(),
            log: &|_| {},
            notice: &notice,
            clock: &crate::clock::LogClock::here(),
        };
        work.finish(&armed, 500., &mut look).unwrap();
        if pc.acted.get() != (!active && !stopped) {
            drop(store);
            let _ = std::fs::remove_dir_all(&path);
            panic!("unexpected act after final notice: active={active} stopped={stopped}");
        }
    }
    drop(store);
    let _ = std::fs::remove_dir_all(path);
}
