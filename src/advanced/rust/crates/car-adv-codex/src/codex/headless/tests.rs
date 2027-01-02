//! How a followed run ends when what it is read through goes, and when nobody can follow it.

use super::*;
use std::time::{Duration, Instant};

/// Codex's side of a session: the notifications it gives, one look after another, and whether its output has closed.
struct Said {
    looks: VecDeque<Vec<Value>>,
    ended: bool,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Channel for Said {
    fn enter(&mut self) -> Result<(), SessionError> {
        Ok(())
    }
    fn submit(&mut self, method: &str, _: Option<Value>) -> Result<i64, SessionError> {
        self.asked.lock().unwrap().push(method.to_owned());
        Ok(1)
    }
    fn receive(&mut self, method: &str, _: i64, _: Option<&Value>) -> Result<Value, SessionError> {
        let answer = match method {
            method if method.ends_with("/resume") => {
                r#"{"sandbox":{"type":"readOnly"},"approvalPolicy":"never","approvalsReviewer":"user","model":"its-own"}"#
            }
            "model/list" => r#"{"data":[{"model":"the-default","isDefault":true}]}"#,
            method if method.ends_with("/start") => {
                r#"{"turn":{"id":"0a1b2c3d-0001-7000-8000-00000000000b"}}"#
            }
            _ => "{}",
        };
        Ok(car_machine::json::from_str(answer).unwrap())
    }
    fn drain_events(&mut self) -> Vec<Value> {
        self.looks.pop_front().unwrap_or_default()
    }
    fn ended(&self) -> bool {
        self.ended && self.looks.is_empty()
    }
    fn exit(&mut self) {
        self.asked.lock().unwrap().push("exit".to_owned());
    }
}

fn run(seconds: f64) -> Run {
    Run {
        key: Value::from("a-record"),
        capability: "headless_run".into(),
        thread_id: Value::from("a-thread"),
        turn_id: Some(Value::from("a-turn")),
        seconds,
        mode: TURN,
        restore: None,
        app_running: None,
    }
}

fn done(status: &str) -> Value {
    let text = format!(
        r#"{{"method":"turn/completed","params":{{"threadId":"a-thread","turn":{{"id":"a-turn","status":"{status}"}}}}}}"#
    );
    car_machine::json::from_str(&text).unwrap()
}

/// How a run ends whose Codex says `looks` and then closes its output, and how long that took.
fn followed(looks: Vec<Vec<Value>>) -> (RunEnd, Duration) {
    let follower = Follower::new(Arc::new(monotonic), 0.01);
    let asked = Arc::default();
    let said = Said {
        looks: looks.into(),
        ended: true,
        asked: Arc::clone(&asked),
    };
    let began = Instant::now();
    assert!(follower.start(Box::new(said), run(5.0), &|| 0.0).is_ok());
    while follower.live().is_some() {
        std::thread::sleep(Duration::from_millis(10));
    }
    let took = began.elapsed();
    while asked
        .lock()
        .unwrap()
        .last()
        .is_none_or(|last| last != "exit")
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let ends = loop {
        let ends = follower.drain("headless_run");
        if !ends.is_empty() {
            break ends;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    (ends[0].end, took)
}

#[test]
fn a_closed_output_ends_the_run_with_what_is_known() {
    let (end, took) = followed(vec![Vec::new()]);
    assert_eq!(end, RunEnd::Lost);
    assert!(took < Duration::from_secs(3), "{took:?}");
    let (end, _) = followed(vec![Vec::new(), vec![done("failed")]]);
    assert_eq!(end, RunEnd::Failed);
}

/// Codex has begun the turn and Windows has no thread to follow it on: what became of the message is not known, the
/// conversation's own model is put back, and the session is ended.
#[test]
fn a_run_that_nobody_follows_is_cleaned_up_and_not_handed_over() {
    for mode in [TURN, FALLBACK] {
        let follower = Follower::new(Arc::new(monotonic), 0.01);
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let said = Arc::clone(&asked);
        let open: Opener = Box::new(move |_| {
            Ok(Box::new(Said {
                looks: VecDeque::new(),
                ended: false,
                asked: Arc::clone(&said),
            }))
        });
        let key = Value::from("a-record");
        let mut route = HeadlessRun::new("headless_run", key, open, Arc::clone(&follower));
        route.mode = mode;
        let thread = Value::from("0a1b2c3d-0001-7000-8000-00000000000a");
        handover::NO_THREAD.set(true);
        let done = route.resume(&thread, None, None, &Value::from("go on"), &Value::Null);
        handover::NO_THREAD.set(false);
        assert_eq!(done, unknown(), "{mode}");
        assert_eq!(follower.live(), None, "{mode}");
        let asked = asked.lock().unwrap();
        let times = |wanted: &str| asked.iter().filter(|method| *method == wanted).count();
        let started = asked.iter().filter(|method| method.ends_with("/start"));
        assert_eq!((started.count(), times("exit")), (1, 1), "{mode}");
        assert_eq!(asked.last().unwrap(), "exit", "{mode}");
        let told = follower.drain("headless_run");
        if mode == FALLBACK {
            assert_eq!(times("thread/settings/update"), 1);
            assert_eq!((told.len(), told[0].end), (1, RunEnd::Lost));
        } else {
            assert!(told.is_empty());
        }
    }
}
