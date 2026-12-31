//! When the app may be ended: only after it was asked to close, and thirty seconds after that.

use std::cell::{Cell, RefCell};

use super::*;
use car_codex::errors::{Error, Result as Answer};

const CREATED: i64 = 1000;

/// A Windows whose package manager cannot answer: whether this PC has the Codex app is no part of these tests.
struct Stand;

impl System for Stand {
    fn env(&self, _: &str) -> Option<String> {
        None
    }
    fn processes_named(&self, _: &[&str], _: &[&str]) -> Answer<Vec<Value>> {
        Ok(Vec::new())
    }
    fn resource_users(&self, _: &[String]) -> Answer<Vec<Value>> {
        Ok(Vec::new())
    }
    fn process_identity(&self, _: &Value) -> Answer<Value> {
        Err(Error::Os)
    }
    fn signer(&self, _: &str) -> Result<String, Option<&'static str>> {
        Err(None)
    }
    fn own_pid(&self) -> i64 {
        1
    }
    /// Before any reading another test left in the process's cache, so that none of those is taken.
    fn monotonic(&self) -> f64 {
        -1.0
    }
    fn resolve(&self, text: &str) -> Option<String> {
        Some(text.to_owned())
    }
    fn restart_manager_available(&self) -> bool {
        true
    }
    fn package_roots(&self, _: &str) -> Answer<Vec<String>> {
        Err(Error::Os)
    }
}

/// The app on a clock of its own: `answer` is what asking it gives (None: it could not be asked), `asking` how long that takes, `goes` when it is gone.
struct App {
    clock: Cell<f64>,
    answer: Option<bool>,
    asking: f64,
    goes: Option<f64>,
    ended: RefCell<Option<f64>>,
}

impl App {
    fn new(answer: Option<bool>, asking: f64, goes: Option<f64>) -> App {
        App {
            clock: Cell::new(0.0),
            answer,
            asking,
            goes,
            ended: RefCell::new(None),
        }
    }

    fn runs(&self) -> bool {
        self.ended.borrow().is_none() && self.goes.is_none_or(|at| self.clock.get() < at)
    }
}

impl Hands for App {
    fn system(&self) -> &dyn System {
        &Stand
    }
    fn inventory(&self) -> Result<Vec<Value>, Fault> {
        let row = r#"[{"pid":100,"parent":4,"created":1000,"family":"OpenAI.Codex_2p2nqsd0c76g0",
            "path":"C:\\Program Files\\WindowsApps\\OpenAI.Codex_26.0.0.0_x64__2p2nqsd0c76g0\\app\\ChatGPT.exe"}]"#;
        let rows = car_machine::json::from_str(if self.runs() { row } else { "[]" });
        Ok(rows.unwrap().into_array().unwrap())
    }
    fn created(&self, _: &Value) -> Result<Value, Fault> {
        Ok(if self.runs() {
            Value::from(CREATED)
        } else {
            Value::Null
        })
    }
    fn ask_close(&self, _: &Value, _: &Value) -> Result<Value, Fault> {
        self.sleep(self.asking);
        Ok(self.answer.map_or(Value::Null, Value::Bool))
    }
    fn end_process(&self, _: &Value, _: &Value) -> Result<Value, Fault> {
        self.ended.replace(Some(self.clock.get()));
        Ok(Value::Bool(true))
    }
    fn newest_conversation(&self) -> Result<Value, Fault> {
        Ok(Value::Null)
    }
    fn open(&self, _: &str) -> Result<Value, Fault> {
        unreachable!("no conversation to open")
    }
    fn read(&self) -> Result<Value, Fault> {
        unreachable!("not started again")
    }
    fn now(&self) -> f64 {
        self.clock.get()
    }
    fn sleep(&self, seconds: f64) {
        self.clock.set(self.clock.get() + seconds);
    }
}

fn restarted(app: &App) -> ((&'static str, Option<&'static str>), Option<f64>, bool) {
    let mut between = false;
    let outcome = restart(app, Some(&mut || between = true)).unwrap();
    (outcome, *app.ended.borrow(), between)
}

#[test]
fn an_app_that_could_not_be_asked_to_close_is_not_ended() {
    let app = App::new(None, 0.0, None);
    assert_eq!(restarted(&app), ((FAILED, None), None, false));
    // It closed all the same: that is a restart as any other.
    let app = App::new(None, 1.0, Some(1.0));
    let found = restarted(&app);
    assert_eq!(found, ((NOT_STARTED, Some(CLOSED)), None, true));
}

#[test]
fn an_app_that_was_asked_has_thirty_seconds_from_then() {
    // It said that it would not close, or that it has: it is given the same time.
    for (answer, asking) in [(true, 0.0), (true, 12.0), (false, 12.0)] {
        let answer = Some(answer);
        let app = App::new(answer, asking, None);
        let ended = ((NOT_STARTED, Some(ENDED)), Some(END_SECONDS), true);
        assert_eq!(restarted(&app), ended, "{asking}");
        let app = App::new(answer, asking, Some(29.0));
        let closed = ((NOT_STARTED, Some(CLOSED)), None, true);
        assert_eq!(restarted(&app), closed, "{asking}");
    }
}
