//! The stop event: one failure at each call.

use std::sync::Arc;

use car_adv_platform::win::stopflag::{StopFlag, WAIT_OBJECT_0};
use car_platform::wake::{EventKernel, Handle, Raised};

use crate::Calls;

/// Every call in order, the one at `fails` not answered. The event is always signalled.
struct Script {
    fails: Option<&'static str>,
    calls: Calls,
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

impl EventKernel for Script {
    fn create_event(&mut self, _: bool, _: bool, _: &str) -> Result<Handle, Raised> {
        self.call("create", 7)
    }
    fn open_event(&mut self, _: u32, _: bool, _: &str) -> Result<Handle, Raised> {
        self.call("open", 7)
    }
    fn wait_for_single_object(&mut self, _: Handle, _: u32) -> Result<u32, Raised> {
        self.call("wait", WAIT_OBJECT_0)
    }
    fn close_handle(&mut self, _: Handle) -> Result<bool, Raised> {
        self.call("close", true)
    }
}

#[test]
fn a_failure_at_any_call_reads_as_no_stop_and_the_opened_event_is_closed() {
    for (fails, held, stopped, asked) in [
        (None, false, true, &["open", "wait", "close"][..]),
        (Some("open"), false, false, &["open"]),
        (Some("wait"), false, false, &["open", "wait", "close"]),
        (Some("close"), false, false, &["open", "wait", "close"]),
        (None, true, true, &["create", "wait"]),
        (
            Some("create"),
            true,
            true,
            &["create", "open", "wait", "close"],
        ),
        (Some("wait"), true, false, &["create", "wait"]),
    ] {
        let calls = Calls::default();
        let script = Script {
            fails,
            calls: Arc::clone(&calls),
        };
        let mut flag = StopFlag::named("event".into(), Box::new(script));
        if held {
            assert_eq!(flag.hold(), fails != Some("create"), "{fails:?}");
        }
        assert_eq!(flag.signalled(), stopped, "{fails:?} {held}");
        assert_eq!(*calls.lock().unwrap(), asked, "{fails:?} {held}");
    }
}

#[test]
fn a_failed_wait_on_the_held_event_looks_again() {
    let calls = Calls::default();
    let script = Script {
        fails: Some("wait"),
        calls: Arc::clone(&calls),
    };
    let mut flag = StopFlag::named("event".into(), Box::new(script));
    assert!(flag.hold());
    assert!(!flag.wait(0.0));
    assert_eq!(*calls.lock().unwrap(), ["create", "wait", "wait"]);
}
