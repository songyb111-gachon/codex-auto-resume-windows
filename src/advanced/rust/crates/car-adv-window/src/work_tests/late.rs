//! Answers and clocks that come in another order than they were asked for in.
use super::*;
use crate::schedule::Bar;

/// The clock is set back an hour after the scheduled messages could not be read.
#[test]
fn a_clock_set_back_does_not_hold_the_retry() {
    let mut d = data(r#"{"ok":true,"status":{},"pending":[],"history":[],"week":{}}"#);
    d.snapshot_revision = 1;
    d.now = 100_000.;
    let mut s = ready();
    s.prompts = Map::new();
    let shared: crate::lists::Shared = std::rc::Rc::new(std::cell::RefCell::new(s));
    let bar = |pending| {
        let mut bar = Bar::new(pending);
        bar.shared = shared.clone();
        bar
    };
    let mut first = bar(true);
    let asked = |bar: &mut Bar, d: &Data| {
        calls(send(bar, d, Message::Tick))
            .into_iter()
            .map(|(command, _)| command)
            .collect::<Vec<_>>()
    };
    // Whatever it reads first is answered, and the messages with a failure.
    let mut out = asked(&mut first, &d);
    let mut failed = false;
    for _ in 0..8 {
        let Some(command) = out.pop() else { break };
        let list = shared.borrow().c.list.clone();
        let (key, answer): (&'static str, Map) = match command.as_str() {
            "advanced-prompts" => {
                failed = true;
                ("advanced-prompts", map(r#"{"done":false}"#))
            }
            "advanced-list" => ("advanced-list", list),
            "advanced-resets" => ("advanced-resets", map(r#"{"done":true}"#)),
            other => panic!("{other}"),
        };
        let answer = Message::Reply(key, Ok(Reply::Ok(fields([("result", answer.into())]))));
        out = calls(send(&mut first, &d, answer))
            .into_iter()
            .map(|(command, _)| command)
            .collect();
    }
    assert!(failed);
    d.now += 5.;
    assert!(asked(&mut first, &d).is_empty(), "not before its time");
    d.now -= 3600.;
    // The other list's bar asks as well as the one that failed.
    let mut other = bar(false);
    let mut seen = asked(&mut other, &d);
    for _ in 0..8 {
        if seen.iter().any(|command| command == "advanced-prompts") {
            return;
        }
        d.now += 1.;
        seen = asked(&mut first, &d);
    }
    panic!("the retry waits for the old clock");
}
