use super::*;
use car_policy::plug::Channel;
use std::cell::Cell;

type Answer = Result<Value, &'static str>;
struct Check<'a> {
    replies: [Option<&'a Answer>; 2],
    prepared: Cell<usize>,
    entered: Cell<usize>,
}

impl LaunchGuard for Check<'_> {
    fn prepared(&self) -> bool {
        let index = self.prepared.get();
        self.prepared.set(index + 1);
        self.replies[index].is_some()
    }
    fn enter(&self, body: &mut dyn FnMut(bool) -> Value) -> Answer {
        let index = self.entered.get();
        self.entered.set(index + 1);
        match self.replies[index].unwrap() {
            Ok(Bool(allowed)) => Ok(body(*allowed)),
            other => other.clone(),
        }
    }
}

#[derive(Default)]
struct Delivery {
    opened: Cell<usize>,
    sent: Cell<usize>,
}
impl Channel for Delivery {
    fn send(
        &self,
        id: &str,
        prompt: &Str,
        client: Option<&str>,
        still: &dyn Fn() -> bool,
    ) -> Value {
        assert_eq!(
            (id, prompt, client),
            ("thread", &Str::lit("message"), Some("client"))
        );
        self.opened.set(self.opened.get() + 1);
        if !still() {
            return refused_launch();
        }
        self.sent.set(self.sent.get() + 1);
        Value::lit("sent")
    }
}

fn before(channel: &Delivery, guard: &Check<'_>) -> Answer {
    if !guard.prepared() || guard.enter(&mut Bool)? != Bool(true) {
        return Ok(refused_launch());
    }
    Ok(
        channel.send("thread", &Str::lit("message"), Some("client"), &|| {
            guard.prepared() && guard.enter(&mut Bool) == Ok(Bool(true))
        }),
    )
}

#[test]
fn only_two_literal_permissions_allow_delivery() {
    let cases = [
        None,
        Some(Ok(Bool(false))),
        Some(Ok(Bool(true))),
        Some(Err("broken")),
        Some(Ok(Value::Null)),
        Some(Ok(Value::from(1))),
        Some(Ok(Value::lit("true"))),
        Some(Ok(Value::Object(Map::new()))),
    ];
    for first in &cases {
        for second in &cases {
            let run = |typed: bool| {
                let guard = Check {
                    replies: [first.as_ref(), second.as_ref()],
                    prepared: Cell::new(0),
                    entered: Cell::new(0),
                };
                let channel = Delivery::default();
                let reply = if typed {
                    guarded_send(
                        &channel,
                        "thread",
                        &Str::lit("message"),
                        Some("client"),
                        &guard,
                    )
                    .map_err(|fault| fault.class())
                } else {
                    before(&channel, &guard)
                };
                (
                    reply,
                    guard.prepared.get(),
                    guard.entered.get(),
                    channel.opened.get(),
                    channel.sent.get(),
                )
            };
            let old = run(false);
            assert_eq!(run(true), old);
            let granted = Some(Ok(Bool(true)));
            assert_eq!(old.4, usize::from(first == &granted && second == &granted));
        }
    }
}
