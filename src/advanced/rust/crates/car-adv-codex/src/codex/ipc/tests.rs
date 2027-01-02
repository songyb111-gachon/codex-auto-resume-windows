//! What a pipe that breaks says of the one request that was being made on it.

use super::*;

/// An app that answers who it is and who owns the conversation, and whose pipe breaks at `at`.
struct App {
    at: &'static str,
    owed: Vec<Value>,
    written: Vec<String>,
}

const INTERRUPT: &str = "thread-follower-interrupt-turn";

impl Wire for App {
    fn write(&mut self, message: &Value) -> Result<(), Fail> {
        let Value::Object(message) = message else {
            unreachable!("a request is an object")
        };
        let method = pyval::text(get(message, "method")).unwrap().to_owned();
        self.written.push(method.clone());
        if self.at == format!("write {method}") {
            return Err(Fail::Word(Stop::Broken));
        }
        let mut reply = Map::new();
        reply.insert(Str::from("type"), "response".into());
        reply.insert(Str::from("resultType"), "success".into());
        reply.insert(Str::from("requestId"), get(message, "requestId").clone());
        reply.insert(Str::from("handledByClientId"), "the-owner".into());
        let mut result = Map::new();
        result.insert(Str::from("clientId"), "ours".into());
        reply.insert(Str::from("result"), Value::Object(result));
        self.owed.push(Value::Object(reply));
        Ok(())
    }
    fn read(&mut self, _: f64) -> Result<Map, Fail> {
        let last = self.written.last().unwrap();
        if self.at == format!("read {last}") {
            return Err(Fail::Word(Stop::Broken));
        }
        Ok(self.owed.pop().unwrap().into_object().unwrap())
    }
    fn close(&mut self) {}
}

/// Core's guard: what it permits, and whether it can be asked at all.
struct Guard(Result<Value, GateRaised>);

impl Gate for Guard {
    fn enter(&mut self) -> Result<Value, GateRaised> {
        self.0.clone()
    }
    fn exit(&mut self) -> Result<(), GateRaised> {
        Ok(())
    }
}

fn stop_with(at: &'static str, gate: Option<&mut dyn Gate>) -> (&'static str, bool) {
    let mut app = App {
        at,
        owed: Vec::new(),
        written: Vec::new(),
    };
    let mut next = 0;
    let mut ids = || {
        next += 1;
        format!("request-{next}")
    };
    let (thread, turn) = (Value::from("a-thread"), Value::from("a-turn"));
    let word = stop_turn_on(&mut app, &thread, &turn, gate, &mut ids);
    (word, app.written.iter().any(|method| method == INTERRUPT))
}

#[test]
fn a_pipe_that_breaks_after_the_interrupt_does_not_say_it_failed() {
    let unknown = Stop::Unconfirmed.as_str();
    for at in [
        "read thread-follower-interrupt-turn",
        "write thread-follower-interrupt-turn",
    ] {
        assert_eq!(stop_with(at, None), (unknown, true), "{at}");
        let mut permits = Guard(Ok(Value::Bool(true)));
        assert_eq!(stop_with(at, Some(&mut permits)), (unknown, true), "{at}");
    }
}

#[test]
fn a_stop_that_was_never_written_keeps_its_word() {
    let broken = Stop::Broken.as_str();
    for at in ["read initialize", "write thread-owner-discovery"] {
        assert_eq!(stop_with(at, None), (broken, false), "{at}");
    }
    let mut refuses = Guard(Ok(Value::Bool(false)));
    let mut raises = Guard(Err(GateRaised));
    assert_eq!(stop_with("", Some(&mut refuses)), ("held", false));
    assert_eq!(stop_with("", Some(&mut raises)), (broken, false));
}
