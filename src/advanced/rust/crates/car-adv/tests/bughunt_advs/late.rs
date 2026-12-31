//! What changes between a look and the act that rests on it: a list, a switch, an age, a place in the messages, a write.

use super::*;
use car_adv_courier::courier::api;
use std::collections::VecDeque;
use std::io::{Read, Write};

/// [`Home`] with every remote switch on; `actions` says how many more times the local API's actions read as on.
struct Open {
    home: Arc<Home>,
    actions: AtomicU64,
}
impl Open {
    fn new(home: &Arc<Home>, actions: u64) -> Arc<Open> {
        Arc::new(Open {
            home: home.clone(),
            actions: AtomicU64::new(actions),
        })
    }
}
impl Runtime for Open {
    fn state(&self) -> &AdvancedState {
        self.home.state()
    }
    fn registry(&self) -> &Registry {
        self.home.registry()
    }
    fn paths(&self) -> &Paths {
        self.home.paths()
    }
    fn clock(&self) -> f64 {
        self.home.clock()
    }
    fn states(&self) -> Result<States, ()> {
        let mut states = self.home.states()?;
        states
            .0
            .push(("telegram_continue".into(), ArmingState::Armed));
        let left = self.actions.load(Ordering::SeqCst);
        self.actions.store(left.saturating_sub(1), Ordering::SeqCst);
        let actions = if left > 0 {
            ArmingState::Armed
        } else {
            ArmingState::Off
        };
        states.0.push((api::API_ACTIONS.into(), actions));
        Ok(states)
    }
    fn unreadable(&self) -> bool {
        false
    }
    fn trip(&self, _: &str, _: OffReason) -> Result<bool, ()> {
        unreachable!()
    }
}

/// Core's side: what waits can be another recovery at any moment, and what was done is noted.
#[derive(Default)]
struct Core {
    waits: Mutex<Vec<&'static str>>,
    done: Mutex<Vec<String>>,
    /// The recovery ends between the look at the list and the cancel.
    ended: AtomicBool,
}
impl Core {
    fn with(waits: &[&'static str]) -> Arc<Core> {
        let core = Core::default();
        core.now(waits);
        Arc::new(core)
    }
    fn now(&self, waits: &[&'static str]) {
        *self.waits.lock().unwrap() = waits.to_vec();
    }
    fn note(&self, what: &str, id: &Value) {
        let id = car_machine::scalar::scalar_text(id);
        self.done.lock().unwrap().push(format!("{what} {id}"));
    }
    fn done(&self) -> Vec<String> {
        std::mem::take(&mut *self.done.lock().unwrap())
    }
}
impl Layer for Core {
    fn pending_rows(&self) -> Result<Vec<Value>, Failed> {
        let row = |id: &&str| {
            object([
                ("interruption_id", (*id).into()),
                ("thread_id", "fixture-thread".into()),
                ("state", "waiting_retry".into()),
                ("next_retry_at", Value::Float(NOW as f64 + 60.0)),
            ])
        };
        Ok(self.waits.lock().unwrap().iter().map(row).collect())
    }
    fn status_document(&self, _: f64) -> Result<Value, Failed> {
        unreachable!()
    }
    fn set_enabled(&self, enabled: bool) -> Result<Value, Failed> {
        self.note("enabled", &Value::Bool(enabled));
        Ok(object([("enabled", Value::Bool(enabled))]))
    }
    fn cancel_interruption(&self, id: &Value, _: &str) -> Result<Value, Failed> {
        self.note("cancel", id);
        let changed = !self.ended.load(Ordering::Relaxed);
        Ok(object([("changed", Value::Bool(changed))]))
    }
    fn release_hold(&self, id: &Value, _: &Value, _: &str) -> Result<Value, Failed> {
        self.note("release", id);
        Ok(object([]))
    }
    fn watcher_running(&self) -> Option<bool> {
        Some(true)
    }
}

/// The paired chat: what each read brings, what was answered, and each answer's own number in the chat, if it has one.
#[derive(Default)]
struct Chat {
    reads: Mutex<VecDeque<String>>,
    said: Mutex<Vec<String>>,
    number: Mutex<Option<u64>>,
}
impl Chat {
    fn brings(&self, updates: &[String]) {
        let read = format!(r#"{{"ok":true,"result":[{}]}}"#, updates.join(","));
        self.reads.lock().unwrap().push_back(read);
    }
    fn said(&self) -> Vec<String> {
        std::mem::take(&mut *self.said.lock().unwrap())
    }
    fn service(self: &Arc<Self>) -> impl http::Opener + 'static {
        let chat = self.clone();
        Service(move |r: &http::Request| {
            if r.url.contains("/getUpdates") {
                let read = chat.reads.lock().unwrap().pop_front();
                return accepted(&read.unwrap_or_else(|| r#"{"ok":true,"result":[]}"#.into()));
            }
            let body = std::str::from_utf8(r.body.as_ref().unwrap()).unwrap();
            chat.said.lock().unwrap().push(body.to_owned());
            match *chat.number.lock().unwrap() {
                Some(number) => accepted(&format!(
                    r#"{{"ok":true,"result":{{"message_id":{number}}}}}"#
                )),
                None => accepted(""),
            }
        })
    }
}
/// The paired chat's message `id`, `age` seconds old at NOW.
fn says(id: u64, age: u64, text: &str) -> String {
    let date = NOW - age;
    format!(
        r#"{{"update_id":{id},"message":{{"message_id":{id},"chat":{{"id":42}},"date":{date},"text":"{text}"}}}}"#
    )
}
fn listening(case: &str, core: &Arc<Core>) -> (Arc<Home>, Arc<Chat>, Poller) {
    let home = Arc::new(Home::new(case));
    let chat = Arc::new(Chat::default());
    let tasks = Arc::new(Tasks::default());
    let mut poller = resident(home.clone(), Arc::default(), tasks, chat.service());
    poller.layer = core.clone();
    poller.runtime = Open::new(&home, 0);
    (home, chat, poller)
}
const AGAIN: &str = "The list has changed. Send /list again.";

#[test]
fn a_command_read_with_a_list_is_not_judged_by_the_list_it_never_saw() {
    for (command, done) in [("/cancel", "cancel"), ("/continue", "release")] {
        let core = Core::with(&["first"]);
        let (_home, chat, mut poller) = listening(&format!("together-{done}"), &core);
        chat.brings(&[says(1, 0, "/list")]);
        poller.once(None).unwrap();
        core.now(&["second"]);
        chat.said();
        chat.brings(&[
            says(2, 0, "/list"),
            says(3, 0, &format!("{command} task 1")),
        ]);
        poller.once(None).unwrap();
        assert_eq!(core.done(), [""; 0], "{command}");
        assert!(chat.said()[1].contains(AGAIN), "{command}");
        // the list was sent before this read began
        chat.brings(&[says(4, 0, &format!("{command} task 1"))]);
        poller.once(None).unwrap();
        assert_eq!(core.done(), [format!("{done} second")]);
        // before the next list, it is still the last one
        chat.brings(&[
            says(5, 0, &format!("{command} task 1")),
            says(6, 0, "/list"),
        ]);
        poller.once(None).unwrap();
        assert_eq!(core.done(), [format!("{done} second")]);
    }
}

/// A read brings two messages: what waited behind them was written before the list as well.
#[test]
fn a_command_written_before_the_list_and_read_after_it_asks_for_a_fresh_one() {
    let core = Core::with(&["first"]);
    let (_home, chat, mut poller) = listening("behind", &core);
    chat.brings(&[says(1, 0, "/list")]);
    poller.once(None).unwrap();
    core.now(&["second"]);
    *chat.number.lock().unwrap() = Some(20);
    chat.brings(&[says(11, 0, "hello"), says(12, 0, "/list")]);
    chat.brings(&[says(13, 0, "/cancel task 1")]);
    chat.brings(&[says(21, 0, "/cancel task 1")]);
    poller.once(None).unwrap();
    chat.said();
    poller.once(None).unwrap();
    assert_eq!(core.done(), [""; 0]);
    assert!(chat.said()[0].contains(AGAIN));
    poller.once(None).unwrap();
    assert_eq!(core.done(), ["cancel second"]);
}

#[test]
fn a_command_that_grew_too_old_while_the_one_before_it_was_answered_is_ignored() {
    let core = Core::with(&[]);
    let (_home, chat, mut poller) = listening("aged", &core);
    let clock = Arc::new(AtomicU64::new(NOW));
    let (read, moved, inner) = (clock.clone(), clock.clone(), chat.service());
    poller.clock = Arc::new(move || read.load(Ordering::Relaxed) as f64);
    poller.opener = Arc::new(Service(move |r: &http::Request| {
        if r.url.contains("/sendMessage") {
            moved.fetch_add(5, Ordering::Relaxed);
        }
        http::Opener::open(&inner, r, http::MAX_REPLY).unwrap()
    }));
    chat.brings(&[says(1, 0, "hello"), says(2, 299, "/recovery-on")]);
    poller.once(None).unwrap();
    assert_eq!(core.done(), [""; 0]);
    chat.brings(&[says(3, 0, "/recovery-on")]);
    poller.once(None).unwrap();
    assert_eq!(core.done(), ["enabled True"]);
}

#[test]
fn an_update_is_acted_on_once_and_one_without_a_usable_number_never() {
    let core = Core::with(&[]);
    let (_home, chat, mut poller) = listening("numbered", &core);
    let pause = says(7, 0, "/pause");
    let unnumbered = |number: &str| pause.replace(r#""update_id":7"#, number);
    let odd = [
        unnumbered(r#""other":7"#),
        unnumbered(r#""update_id":"7""#),
        unnumbered(r#""update_id":-7"#),
        unnumbered(&format!(r#""update_id":{}"#, i64::MAX)),
        unnumbered(r#""update_id":99999999999999999999"#),
    ];
    chat.brings(&odd);
    assert!(poller.once(None).unwrap() > 0.0);
    assert_eq!(core.done(), [""; 0]);
    chat.brings(&[pause.clone(), pause.clone()]);
    poller.once(None).unwrap();
    assert_eq!(core.done(), ["enabled False"]);
    chat.brings(&[pause, says(6, 0, "/pause")]);
    assert!(poller.once(None).unwrap() > 0.0, "not asked again at once");
    assert_eq!(core.done(), [""; 0]);
}

#[test]
fn nothing_is_done_where_the_place_in_the_messages_cannot_be_kept() {
    for how in ["ABORT, 'no place'", "IGNORE"] {
        let core = Core::with(&[]);
        let (home, chat, mut poller) = listening(&format!("placeless-{}", how.len()), &core);
        chat.brings(&[says(1, 0, "/pause")]);
        poller.once(None).unwrap();
        assert_eq!(core.done(), ["enabled False"]);
        rusqlite::Connection::open(&home.0.path)
            .unwrap()
            .execute_batch(&format!(
                "CREATE TRIGGER no_place BEFORE UPDATE ON remote BEGIN SELECT RAISE({how}); END;"
            ))
            .unwrap();
        chat.brings(&[says(2, 0, "/pause")]);
        assert!(poller.once(None).is_err(), "{how}");
        assert_eq!(core.done(), [""; 0], "{how}");
    }
}

#[test]
fn a_task_that_had_already_ended_is_not_called_cancelled() {
    let core = Core::with(&["first"]);
    let (_home, chat, mut poller) = listening("ended", &core);
    chat.brings(&[says(1, 0, "/list")]);
    poller.once(None).unwrap();
    core.ended.store(true, Ordering::Relaxed);
    assert_eq!(
        poller.answer(&"/cancel task 1".into()),
        "task 1: that recovery has already finished"
    );
}

/// The actions' switch reads as on once: at the headers, and no more when the body has come.
#[test]
fn an_action_turned_off_while_its_body_comes_is_refused() {
    let home = Arc::new(Home::new("body"));
    let vault = Arc::new(Vault::default());
    let secrets = Secrets::new(home.registry(), vault.clone());
    secrets
        .write(api::API, &"token".into(), &"example-token".into())
        .unwrap();
    let core = Core::with(&["first"]);
    let listed = car_adv_courier::courier::remote::snapshot(&core.pending_rows().unwrap());
    let body = format!(r#"{{"snapshot":"{listed}"}}"#);
    for (path, on, status, done) in [
        ("/cancel/1", 9, "200", "cancel first"),
        ("/cancel/1", 1, "403", ""),
        ("/pause", 9, "200", "enabled False"),
        ("/pause", 1, "403", ""),
    ] {
        let service = api::Service {
            runtime: Open::new(&home, on),
            port: 0,
            lan: false,
            layer: core.clone(),
            backend: vault.clone(),
            clock: Arc::new(|| NOW as f64),
            page: Arc::new(|| Err(())),
            replaced: None,
        };
        let mut server = api::start_on(service, api::LOOPBACK, 0).unwrap();
        let port = server.port;
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
        let length = body.len();
        write!(
            stream,
            "POST {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer example-token\r\n\
             Content-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        car_adv_courier::courier::resident::Served::close(&mut server);
        assert!(
            answer.starts_with(&format!("HTTP/1.0 {status}")),
            "{path} {on}: {answer}"
        );
        assert_eq!(core.done().join(""), done, "{path} {on}");
    }
}

const UNWRITTEN: &str = "CREATE TRIGGER no_success BEFORE UPDATE OF state ON outbox WHEN NEW.state = 'sent' \
                         BEGIN SELECT RAISE(ABORT, 'not written'); END;";

#[test]
fn what_a_service_took_is_not_sent_again_and_counts_where_it_could_not_be_written() {
    let home = Home::new("taken");
    let secrets = Secrets::new(home.registry(), Arc::new(Vault::default()));
    hooked(&home, &secrets);
    let posts = AtomicU64::new(0);
    let service = Service(|_: &http::Request| {
        posts.fetch_add(1, Ordering::Relaxed);
        accepted("")
    });
    for (count, ago) in [(14, 11_000.0), (15, 7_200.0)] {
        for _ in 0..count {
            assert_eq!(enqueue(&home, home.clock() - ago), 1);
        }
    }
    assert_eq!(drain(&home, &secrets, &service), 29);
    let db = rusqlite::Connection::open(&home.0.path).unwrap();
    db.execute_batch(UNWRITTEN).unwrap();
    assert_eq!(enqueue(&home, home.clock() - 3_700.0), 1);
    assert!(pass(&home, &secrets, &service).is_err());
    assert_eq!(posts.load(Ordering::Relaxed), 30);
    // the thirtieth of this hour, though no row says so
    assert_eq!(enqueue(&home, home.clock() - 3_700.0), 1);
    let _ = pass(&home, &secrets, &service);
    assert_eq!(posts.load(Ordering::Relaxed), 30);
    db.execute_batch("DROP TRIGGER no_success").unwrap();
    assert_eq!(drain(&home, &secrets, &service), 0);
    assert_eq!(posts.load(Ordering::Relaxed), 30);
    let found = rows(&home);
    assert_eq!(found[29], ("sent".to_owned(), 1));
    assert_eq!(found[30], ("waiting".to_owned(), 0));
}

#[test]
fn a_success_not_written_at_first_is_written_before_the_pass_ends() {
    let home = Home::new("rewritten");
    let secrets = Secrets::new(home.registry(), Arc::new(Vault::default()));
    hooked(&home, &secrets);
    for _ in 0..2 {
        assert_eq!(enqueue(&home, home.clock()), 1);
    }
    let db = rusqlite::Connection::open(&home.0.path).unwrap();
    db.execute_batch(UNWRITTEN).unwrap();
    let posts = AtomicU64::new(0);
    let service = Service(|_: &http::Request| {
        if posts.fetch_add(1, Ordering::Relaxed) == 1 {
            let db = rusqlite::Connection::open(&home.0.path).unwrap();
            db.execute_batch("DROP TRIGGER no_success").unwrap();
        }
        accepted("")
    });
    assert_eq!(drain(&home, &secrets, &service), 2);
    assert_eq!(rows(&home), vec![("sent".to_owned(), 1); 2]);
}

#[test]
fn a_destination_that_cannot_be_read_holds_back_neither_the_others_nor_the_feed() {
    let home = Arc::new(Home::new("unread"));
    let vault = Arc::new(Vault::default());
    let secrets = Secrets::new(home.registry(), vault.clone());
    let generation = home.0.meta().unwrap().get("generation").unwrap().clone();
    home.0
        .set_option(
            &PUSH.into(),
            &"ntfy".into(),
            &1_i64.into(),
            &generation,
            &"dashboard".into(),
            &Value::Null,
        )
        .unwrap();
    hooked(&home, &secrets);
    *vault.unread.lock().unwrap() = Some("/ntfy_url");
    let null = Value::Null;
    let both = ["ntfy".into(), "webhook".into()];
    let put = outbox::enqueue(
        &home.0,
        &both,
        &"recovered".into(),
        &null,
        &null,
        home.clock(),
    );
    assert_eq!(put.unwrap(), 2);
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = asked.clone();
    let world = World::new(
        &home,
        vault,
        Service(move |r: &http::Request| {
            seen.lock().unwrap().push(r.url.clone());
            accepted("")
        }),
    );
    let _ = world.courier(&["--feed"]);
    assert_eq!(
        *asked.lock().unwrap(),
        [
            "https://first.example/a",
            car_adv_courier::courier::feed::SUMMARY_URL
        ]
    );
    assert_eq!(
        rows(&home),
        [("waiting".to_owned(), 0), ("sent".to_owned(), 1)]
    );
}

#[test]
fn a_notice_that_grew_too_old_during_the_pass_is_dropped() {
    let mut home = Home::new("week");
    let clock = Arc::new(AtomicU64::new(NOW));
    let read = clock.clone();
    home.0.clock = Box::new(move || read.load(Ordering::Relaxed) as f64);
    let secrets = Secrets::new(home.registry(), Arc::new(Vault::default()));
    hooked(&home, &secrets);
    for _ in 0..2 {
        assert_eq!(enqueue(&home, NOW as f64 - outbox::MAX_AGE + 1.0), 1);
    }
    let service = Service(|_: &http::Request| {
        clock.fetch_add(2, Ordering::Relaxed);
        accepted("")
    });
    assert_eq!(drain(&home, &secrets, &service), 1);
    assert_eq!(
        rows(&home),
        [("sent".to_owned(), 1), ("dropped".to_owned(), 0)]
    );
}

/// The code stands behind more messages than one reply holds: many short ones, long ones, ones too long to read alone.
#[test]
fn a_pairing_gets_through_a_full_mailbox() {
    for (units, before, most) in [(50, 300, 30), (4096, 40, 60), (6000, 40, 60)] {
        let home = Home::new(&format!("mailbox-{units}"));
        let secrets = Secrets::new(home.registry(), Arc::new(Vault::default()));
        assert!(save(&home, &secrets, bot(BOT)));
        let long = r"\u00e9".repeat(units);
        let of = |id: u64| {
            let (chat, text) = if id > before {
                (42, "123456")
            } else {
                (7, &*long)
            };
            format!(
                r#"{{"update_id":{id},"message":{{"chat":{{"id":{chat}}},"text":"{text}","reply_to_message":{{"text":"{text}"}}}}}}"#
            )
        };
        let reads = AtomicU64::new(0);
        let service = Service(|r: &http::Request| {
            assert!(
                reads.fetch_add(1, Ordering::Relaxed) < most,
                "{units}: not through it yet"
            );
            let asked = |name: &str| -> Option<u64> {
                let rest = r.url.split_once(&format!("{name}="))?.1;
                rest.split('&').next().unwrap().parse().ok()
            };
            let first = asked("offset").unwrap().max(1);
            let last = (first + asked("limit").unwrap_or(100)).min(before + 2);
            let found: Vec<String> = (first..last).map(of).collect();
            let whole = format!(r#"{{"ok":true,"result":[{}]}}"#, found.join(","));
            accepted(&whole[..whole.len().min(http::MAX_REPLY)])
        });
        keep::begin_pairing(&home.0, &"123456".into(), home.clock()).unwrap();
        let waited = AtomicU64::new(0);
        let exit = channels::pair(
            &home,
            &secrets,
            &service,
            &|| (NOW + waited.load(Ordering::Relaxed)) as f64,
            &|seconds| {
                waited.fetch_add(seconds as u64, Ordering::Relaxed);
            },
        );
        assert_eq!(exit.unwrap(), 0, "{units}");
        assert_eq!(chat(&secrets).as_deref(), Some("42"));
        assert!(waited.load(Ordering::Relaxed) <= 20, "{units}");
    }
}
