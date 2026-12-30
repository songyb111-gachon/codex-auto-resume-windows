//! The wake timer: one failure at each call.

use std::sync::Arc;

use car_adv_platform::win::waketimer::{ENABLE, WakeTimer};
use car_platform::wake::{Handle, PowerSettings, Raised, Scheme, TimerKernel};

use crate::Calls;

/// Every call in order, the one at `fails` not answered.
struct Script {
    fails: Option<&'static str>,
    calls: Arc<Mutex<Vec<&'static str>>>,
}

impl Script {
    fn call<T>(&self, name: &'static str, answer: T) -> Result<T, Raised> {
        self.calls.lock().unwrap().push(name);
        if self.fails == Some(name) {
            Err(Raised)
        } else {
            Ok(answer)
        }
    }
}

impl TimerKernel for Script {
    fn create_waitable_timer(&mut self, _: u32) -> Result<Handle, Raised> {
        self.call("create", 7)
    }
    fn set_waitable_timer(&mut self, _: Handle, _: i64, _: i32, _: bool) -> Result<bool, Raised> {
        self.call("set", true)
    }
    fn cancel_waitable_timer(&mut self, _: Handle) -> Result<bool, Raised> {
        self.call("cancel", true)
    }
    fn close_handle(&mut self, _: Handle) -> Result<bool, Raised> {
        self.call("close", true)
    }
    fn system_power_status(&mut self) -> Result<Option<u8>, Raised> {
        self.call("status", Some(1))
    }
    fn local_free(&mut self, _: &Scheme) -> Result<(), Raised> {
        self.call("free", ())
    }
}

impl PowerSettings for Script {
    fn active_scheme(&mut self) -> Result<(u32, Option<Scheme>), Raised> {
        let scheme = Scheme {
            pointer: 1,
            guid: 7,
        };
        self.call("scheme", (0, Some(scheme)))
    }
    fn read_value_index(
        &mut self,
        _: bool,
        _: &Scheme,
        _: u128,
        _: u128,
    ) -> Result<(u32, u32), Raised> {
        self.call("read", (0, ENABLE))
    }
}

fn scripted(fails: Option<&'static str>) -> (WakeTimer, Calls) {
    let calls = Calls::default();
    let script = || Script {
        fails,
        calls: Arc::clone(&calls),
    };
    let timer = WakeTimer::new(Box::new(script()), Box::new(script()));
    (timer, calls)
}

#[test]
fn a_failure_at_any_call_is_a_no_and_the_calls_keep_their_order() {
    for (fails, allowed, asked) in [
        (None, true, &["status", "scheme", "read", "free"][..]),
        (Some("status"), false, &["status"]),
        (Some("scheme"), false, &["status", "scheme"]),
        (Some("read"), false, &["status", "scheme", "read", "free"]),
        (Some("free"), false, &["status", "scheme", "read", "free"]),
    ] {
        let (mut timer, calls) = scripted(fails);
        assert_eq!(timer.allowed(), allowed, "{fails:?}");
        assert_eq!(*calls.lock().unwrap(), asked, "{fails:?}");
        assert_eq!(timer.on_battery().is_err(), fails == Some("status"));
    }
    for (fails, at, taken, asked) in [
        (None, 1.0, true, &["create", "set", "cancel", "close"][..]),
        (Some("create"), 1.0, false, &["create"]),
        (Some("set"), 1.0, false, &["create", "set", "close"]),
        (
            Some("cancel"),
            1.0,
            true,
            &["create", "set", "cancel", "close"],
        ),
        (
            Some("close"),
            1.0,
            true,
            &["create", "set", "cancel", "close"],
        ),
        (None, f64::NAN, false, &["create", "close"]),
        (None, f64::INFINITY, false, &["create", "close"]),
    ] {
        let (mut timer, calls) = scripted(fails);
        assert_eq!(timer.set(at), taken, "{fails:?} {at}");
        assert_eq!(timer.due, taken.then_some(at), "{fails:?} {at}");
        assert_eq!(timer.cancel(), taken, "{fails:?} {at}");
        timer.close();
        assert_eq!(*calls.lock().unwrap(), asked, "{fails:?} {at}");
    }
}
