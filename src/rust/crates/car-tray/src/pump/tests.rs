use super::*;
use crate::wire::{get, object};
use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Default)]
struct Fake {
    replies: Mutex<VecDeque<Option<String>>>,
    stops: AtomicUsize,
    actions: Mutex<Vec<Action>>,
}
impl Core for Fake {
    fn next(&self, ms: u32) -> Option<String> {
        assert_eq!(ms, 250);
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("no pull past ended")
    }
    fn stop(&self) -> i32 {
        self.stops.fetch_add(1, Ordering::Relaxed);
        -1
    }
    fn post(&self, action: Action) -> Value {
        self.actions.lock().unwrap().push(action);
        object([("ok", false.into())])
    }
}
#[derive(Default)]
struct Seen(Vec<String>);
impl Surfaces for Seen {
    fn openings(&self) -> u64 {
        self.0.len() as u64
    }
    fn start(&mut self, e: &Value) {
        self.0.push(text(e, "edition").into())
    }
    fn snapshot(&mut self, s: &Value, p: &Value) {
        self.0
            .push(format!("{}{}", text(s, "state"), text(p, "id")))
    }
    fn strings(&mut self, e: &Value) {
        self.0.push(text(e, "locale").into())
    }
    fn settings(&mut self, s: &Value) {
        self.0.push(text(s, "theme").into())
    }
    fn notice(&mut self, e: &Value) {
        self.0.push(text(e, "id").into())
    }
    fn close(&mut self) {
        self.0.push("close".into())
    }
}
#[test]
fn timeouts_failed_pulls_and_the_stop_do_not_end_the_loop() {
    let fake = Fake::default();
    fake.replies.lock().unwrap().extend([
        None,
        Some("bad".into()),
        Some(r#"{"ok":false,"error":"panic"}"#.into()),
    ]);
    fake.replies.lock().unwrap().extend(
        [
            r#"{"kind":"surfaces","edition":"standard"}"#,
            r#"{"kind":"snapshot","snapshot":{"state":"monitoring"},"popup":{"id":"1"}}"#,
            r#"{"kind":"settings","settings":{"theme":"dark"}}"#,
            r#"{"kind":"strings","locale":"ko"}"#,
            r#"{"kind":"notice","notice":{"id":"card"}}"#,
            r#"{"kind":"demo","notice":{"id":"demo"}}"#,
            r#"{"kind":"close"}"#,
            r#"{"kind":"ended","exit_code":4}"#,
        ]
        .map(|s| Some(s.into())),
    );
    let mut seen = Seen::default();
    let mut exit = None;
    pull(
        &fake,
        || true,
        |v| {
            exit = deliver(&v, &mut seen);
            true
        },
    );
    assert_eq!(exit, Some(4));
    assert_eq!(fake.stops.load(Ordering::Relaxed), 1);
    assert_eq!(
        seen.0,
        [
            "standard",
            "monitoring1",
            "dark",
            "ko",
            "card",
            "demo",
            "close"
        ]
    );
    assert_eq!(deliver(&decode(r#"{"kind":"ended"}"#), &mut seen), Some(1));
}
#[test]
fn the_last_log_lines_are_drained_in_order_even_if_the_core_refuses() {
    let core = Arc::new(Fake::default());
    let (tx, rx) = mpsc::channel();
    let log = Log::start(core.clone(), move |s| tx.send(s).unwrap());
    log.write("one");
    log.write("two");
    log.flush(Duration::from_secs(5));
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["one", "two"]);
    assert_eq!(
        *core.actions.lock().unwrap(),
        [Action::Log("one".into()), Action::Log("two".into())]
    );
}
#[test]
fn popup_fields_cannot_replace_the_action() {
    let req = Action::Popup(
        crate::wire::PopupCall::ListPending,
        object([("action", "stop".into())]),
    )
    .request();
    assert_eq!(text(&req, "action"), "popup");
    assert_eq!(text(get(&req, "args"), "action"), "stop");
}

#[test]
fn idle_is_not_a_dead_reader_and_ended_wins_over_disconnect() {
    let mut seen = Seen::default();
    for last in [None, Some(0), Some(1), Some(4)] {
        let (tx, rx) = mpsc::channel();
        let read = || panic!("unexpected failure");
        assert_eq!(drain(&rx, &mut seen, read), Drain::Wait);
        if let Some(code) = last {
            tx.send(object([
                ("kind", "ended".into()),
                ("exit_code", code.into()),
            ]))
            .unwrap();
        }
        drop(tx);
        assert_eq!(
            drain(&rx, &mut seen, read),
            last.map_or(Drain::Lost, Drain::Exit)
        );
    }
}
#[test]
fn stalled_file_writer_does_not_block_a_second_log_or_flush() {
    let (entered, inside) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let log = Log::start(Arc::new(Fake::default()), move |line| {
        if line == "one" {
            entered.send(()).unwrap();
            let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(6));
        }
    });
    log.write("one");
    inside.recv_timeout(Duration::from_secs(5)).unwrap();
    let start = Instant::now();
    log.write("two");
    log.flush(Duration::from_millis(25));
    let _ = release.send(());
    assert!(start.elapsed() < Duration::from_secs(3));
}
#[test]
fn an_unanswered_log_call_cannot_leave_the_tail_unwritten() {
    struct Stalled(mpsc::Sender<()>, Mutex<mpsc::Receiver<()>>);
    impl Core for Stalled {
        fn post(&self, _: Action) -> Value {
            self.0.send(()).unwrap();
            self.1.lock().unwrap().recv().unwrap();
            Value::Null
        }
        fn next(&self, _: u32) -> Option<String> {
            unreachable!()
        }
        fn stop(&self) -> i32 {
            unreachable!()
        }
    }
    let (entered, inside) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let core = Arc::new(Stalled(entered, Mutex::new(wait)));
    let (tx, rx) = mpsc::channel();
    let log = Log::start(core, move |s| tx.send(s).unwrap());
    log.write("one");
    inside.recv_timeout(Duration::from_secs(5)).unwrap();
    log.write("two");
    log.flush(Duration::ZERO);
    log.write("late");
    release.send(()).unwrap();
    drop(log);
    assert_eq!(rx.into_iter().collect::<Vec<_>>(), ["one", "two", "late"]);
}

#[test]
fn a_card_transition_precedes_the_acknowledgement_and_absent_cards_are_not_claimed() {
    let core = Arc::new(Fake::default());
    let log = Log::start(core.clone(), |_| panic!("unexpected log"));
    for (cards, ack) in [
        (None, Action::TrayStarted),
        (None, Action::Closed),
        (Some(Action::CardsAttached), Action::TrayStarted),
        (Some(Action::CardsDetached), Action::Closed),
    ] {
        acknowledge(&*core, cards, ack, &log);
    }
    assert_eq!(
        *core.actions.lock().unwrap(),
        [
            Action::TrayStarted,
            Action::Closed,
            Action::CardsAttached,
            Action::TrayStarted,
            Action::CardsDetached,
            Action::Closed
        ]
    );
    log.flush(Duration::from_secs(1));
}

#[test]
fn ledger_minute_and_whole_numbers() {
    let mut ui = Seen::default();
    let start = Instant::now();
    let mut next = start + MINUTE;
    let mut sent = vec![];
    for (seconds, openings, wait) in [
        (59, 1, 1),
        (60, 2, 60),
        (61, 3, 59),
        (120, 4, 60),
        (250, 5, 60),
    ] {
        ui.0.resize(openings, String::new());
        let due = numbers_due(&mut next, start + Duration::from_secs(seconds), &ui, |a| {
            sent.push(a)
        });
        assert_eq!(due, Duration::from_secs(wait));
    }
    assert_eq!(
        sent,
        [Action::Numbers(2), Action::Numbers(4), Action::Numbers(5)]
    );
    for n in [0, 7, 9_007_199_254_740_993u64] {
        let message = encode(&Action::Numbers(n).request())
            .unwrap()
            .replace(' ', "");
        assert_eq!(
            message,
            format!(r#"{{"action":"numbers","managed":0,"collections":0,"popups":{n}}}"#)
        );
    }
}
#[test]
fn ledger_numbers_failure_does_not_break_actions() {
    struct Refuse(mpsc::Sender<Action>);
    impl Core for Refuse {
        fn next(&self, _: u32) -> Option<String> {
            None
        }
        fn stop(&self) -> i32 {
            0
        }
        fn post(&self, a: Action) -> Value {
            if matches!(a, Action::Numbers(_)) {
                panic!("refused")
            }
            self.0.send(a).unwrap();
            object([("ok", true.into())])
        }
    }
    let (tx, rx) = mpsc::channel();
    let a = Actions::isolated(Arc::new(Refuse(tx)));
    a.post(Action::Numbers(3));
    let limit = Duration::from_secs(3);
    assert_eq!(
        rx.recv_timeout(limit).unwrap(),
        Action::Log("tray action failed (RuntimeError)".into())
    );
    a.post(Action::Stop);
    assert_eq!(rx.recv_timeout(limit).unwrap(), Action::Stop);
    a.log.flush(limit);
}

#[test]
fn closed_waits_for_a_write_that_is_still_running() {
    let core = Arc::new(Fake::default());
    let actions = Actions::isolated(core.clone());
    let (release, wait) = mpsc::channel();
    let (entered, inside) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    actions.ask(Action::Toggle(false), move |_| {
        entered.send(()).unwrap();
        let _ = wait.recv_timeout(Duration::from_secs(5));
        done.send(()).unwrap();
    });
    inside.recv_timeout(Duration::from_secs(5)).unwrap();
    actions.acknowledge(None, Action::Closed);
    let closed = || core.actions.lock().unwrap().contains(&Action::Closed);
    let start = Instant::now();
    while !closed() && start.elapsed() < Duration::from_millis(100) {
        std::thread::yield_now();
    }
    let early = closed();
    let _ = release.send(());
    assert!(!early);
    while !closed() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::yield_now();
    }
    assert!(finished.recv_timeout(Duration::from_secs(5)).is_ok());
}
