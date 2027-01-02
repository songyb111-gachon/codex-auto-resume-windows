use super::*;

#[test]
fn recovery_refuses_host_and_workspace_profile_before_writing_a_request() {
    let home =
        std::env::temp_dir().join(format!("car-v0629-agentwin-guard-{}", std::process::id()));
    let id = "0a1b2c3d-0001-7000-8000-00000000000a";
    let sessions = home.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let path = sessions.join(format!("rollout-{id}.jsonl"));
    let db = rusqlite::Connection::open(home.join("state_5.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE threads (id TEXT, rollout_path TEXT, source TEXT, thread_source TEXT, archived INTEGER, history_mode TEXT)").unwrap();
    db.execute(
        "INSERT INTO threads VALUES (?,?,'vscode','user',0,'paginated')",
        [id, path.to_str().unwrap()],
    )
    .unwrap();
    drop(db);
    let backend = Backend::new(
        Arc::new(car_codex::system::Platform::new()),
        home.to_str().unwrap(),
        r"C:\no-such-folder\codex.exe",
        false,
        "0.6.29",
    );
    let mut session = Session::new(backend, None, Some("headless_run"), Vec::new())
        .unwrap()
        .for_recovery();
    // A picture's line, longer than any this product reads, keeps no conversation back.
    let picture = "A".repeat(car_codex::values::MAX_ITEM_BYTES + 9);
    for (origin, profile, refused) in [
        ("vscode_agent_host", ":workspace", true),
        ("Codex Desktop", "vscode-workspace-network", true),
        ("Codex Desktop", ":workspace", false),
        ("codex_vscode", ":workspace", false),
    ] {
        let raw = format!(
            r#"{{"type":"session_meta","payload":{{"originator":"{origin}","id":"{id}"}}}}
{{"type":"turn_context","payload":{{"active_permission_profile":{{"id":"{profile}"}}}}}}
{{"type":"response_item","payload":{{"image":"{picture}"}}}}
"#
        );
        std::fs::write(&path, raw).unwrap();
        let mut params = Map::new();
        params.insert("threadId".into(), Value::from(id));
        let result = session.submit("thread/resume", Some(Value::Object(params)));
        // A permitted request reaches the missing pipe. Neither case starts a process.
        assert_eq!(
            result,
            Err(if refused {
                SessionError::Refused
            } else {
                SessionError::Adapter("protocol_unavailable")
            })
        );
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(home.join("state_5.sqlite")).unwrap();
    std::fs::remove_dir(sessions).unwrap();
    std::fs::remove_dir(home).unwrap();
}

/// A pipe whose read panics, as a reader's own bug would.
struct Panicking;

impl std::io::Read for Panicking {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        panic!("a reader's bug")
    }
}

#[test]
fn a_reader_that_panics_ends_as_a_closed_stream() {
    let (send, answers) = sync_channel(RESPONSES);
    reading(
        Panicking,
        Arc::default(),
        send,
        Arc::default(),
        Arc::default(),
    );
    assert!(matches!(
        answers.recv_timeout(Duration::from_secs(1)),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    ));
}

/// A world where nothing may be asked but where a folder is: `gone` is nowhere.
struct Nowhere;

impl car_codex::system::System for Nowhere {
    fn env(&self, _: &str) -> Option<String> {
        None
    }
    fn processes_named(&self, _: &[&str], _: &[&str]) -> Result<Vec<Value>, Error> {
        unreachable!()
    }
    fn resource_users(&self, _: &[String]) -> Result<Vec<Value>, Error> {
        unreachable!()
    }
    fn process_identity(&self, _: &Value) -> Result<Value, Error> {
        unreachable!()
    }
    fn signer(&self, _: &str) -> Result<String, Option<&'static str>> {
        Err(None)
    }
    fn own_pid(&self) -> i64 {
        1
    }
    fn monotonic(&self) -> f64 {
        0.0
    }
    fn resolve(&self, text: &str) -> Option<String> {
        (text != "gone").then(|| text.to_owned())
    }
    fn restart_manager_available(&self) -> bool {
        unreachable!()
    }
    fn package_roots(&self, _: &str) -> Result<Vec<String>, Error> {
        unreachable!()
    }
}

fn backend() -> Backend {
    let exe = r"C:\no-such-folder\codex.exe";
    Backend::new(Arc::new(Nowhere), r"C:\home", exe, false, "0.6.31")
}

fn nowhere() -> Session {
    Session::new(backend(), Some(Measurement::M1), None, Vec::new()).unwrap()
}

fn answer(text: &str) -> Map {
    let Value::Object(found) = &car_machine::json::from_str(text).unwrap() else {
        unreachable!()
    };
    found.clone()
}

#[test]
fn a_failure_of_core_keeps_its_class_and_a_refusal_its_code() {
    for (error, class, text) in [
        (Error::Adapter("some_code"), "AdapterError", "some_code"),
        (Error::Os, "OSError", "OSError"),
        (
            Error::Python("OverflowError"),
            "OverflowError",
            "OverflowError",
        ),
        (Error::Sqlite, "Error", "Error"),
        (Error::unavailable(), "SourceError", "SourceError"),
        (Error::history_not_yet(), "HistoryNotYet", "HistoryNotYet"),
    ] {
        let failure = SessionError::from(error);
        assert_eq!((failure.class(), failure.text()), (class, text));
        assert_eq!(failure.method(), None);
    }
    for (failure, said) in [
        (FaultKind::Io.into(), "OSError"),
        (SessionError::Adapter("code"), "AdapterError: code"),
        (
            SessionError::Refused,
            "SessionRefused: method not permitted for this session",
        ),
        (
            SessionError::ByCodex {
                method: "planted".into(),
                code: Some(7),
            },
            "RefusedByCodex: protocol_request_failed",
        ),
    ] {
        assert_eq!(failure.to_string(), said);
    }
}

#[test]
fn a_session_of_both_kinds_or_none_and_a_closed_pipe_are_bad_values() {
    let bad = SessionError::Raised("ValueError");
    let both = (Some(Measurement::M1), Some("headless_run"));
    for (measurement, capability) in [both, (None, None)] {
        let made = Session::new(backend(), measurement, capability, Vec::new());
        assert_eq!(made.err(), Some(bad.clone()));
    }
    let closed = Input::default();
    assert_eq!(closed.write(&Value::Null, Duration::ZERO), Err(bad));
}

#[test]
fn an_engine_that_does_not_start_is_the_systems_failure() {
    let mut session = nowhere();
    assert_eq!(session.start(), Err(SessionError::Raised("OSError")));
    assert!(session.process.is_none());
}

const READER: &str = "CAR_TEST_GREETED";

/// The program that reads the requests, in its own process: its exit code says how many lines came.
#[test]
fn greeted_reader() {
    let Ok(role) = std::env::var(READER) else {
        return;
    };
    let wanted = if role == "leaves" { 1 } else { usize::MAX };
    let lines = std::io::stdin().lines().take(wanted);
    std::process::exit(20 + lines.map(Result::unwrap).count() as i32);
}

/// `initialize` answered with `reply` while its reader stays, or after it left: how it ended, and the lines read.
#[cfg(test)]
fn greeted(reply: &str, stays: bool) -> (Result<(), SessionError>, i32) {
    use car_platform::spawn::{Spawn, Stream, SystemStarter};
    let program = std::env::current_exe().unwrap();
    let mut env: Vec<_> = std::env::vars_os().collect();
    env.push((READER.into(), if stays { "stays" } else { "leaves" }.into()));
    let spawn = Spawn::new(vec![
        program.to_str().unwrap().to_owned(),
        "session::tests::greeted_reader".into(),
    ])
    .with_env(env)
    .with_streams(Stream::Piped, Stream::Null, Stream::Null);
    let mut child = SystemStarter.start_listed(&spawn).unwrap();
    let mut session = nowhere();
    session.input.open(child.stdin.take().unwrap()).unwrap();
    let (send, receive) = sync_channel(1);
    session.responses = Some(receive);
    let answer = answer(&format!(r#"{{"id":1,"result":{reply}}}"#));
    let served = std::thread::spawn(move || {
        let reply = || send.send(answer).unwrap();
        let left = |child: &mut car_platform::spawn::Child| child.wait().unwrap().code().unwrap();
        let code = if stays {
            reply();
            left(&mut child)
        } else {
            let code = left(&mut child);
            reply();
            code
        };
        code - 20
    });
    let done = session.hello();
    drop(session);
    (done, served.join().unwrap())
}

#[test]
fn a_greeting_that_fails_says_why() {
    let elsewhere = SessionError::Adapter("protocol_home_mismatch");
    let os = SessionError::Raised("OSError");
    for (reply, expected) in [
        ("7", elsewhere.clone()),
        (r#"{"codexHome":"C:\\other"}"#, elsewhere.clone()),
        ("{}", elsewhere),
        (r#"{"codexHome":7}"#, SessionError::Raised("TypeError")),
        (r#"{"codexHome":"gone"}"#, os.clone()),
    ] {
        assert_eq!(greeted(reply, true), (Err(expected), 1), "{reply}");
    }
    let home = r#"{"codexHome":"C:\\HOME"}"#;
    assert_eq!(greeted(home, true), (Ok(()), 2));
    // the pipe broke after the greeting was answered
    assert_eq!(greeted(home, false), (Err(os), 1));
}

#[test]
fn an_answer_that_does_not_come_keeps_its_word() {
    let gone = Err(SessionError::Adapter("protocol_unavailable"));
    let mut session = nowhere();
    assert_eq!(session.receive_within("m", 1, None, 0.05), gone);
    let (send, receive) = sync_channel(4);
    session.responses = Some(receive);
    assert_eq!(session.receive_within("m", 1, None, 0.05), gone);
    let late = Err(SessionError::Adapter("protocol_timeout"));
    assert_eq!(session.receive_within("m", 1, None, 0.0), late);
    send.send(answer(r#"{"id":1,"error":{"code":-32600}}"#))
        .unwrap();
    let by_codex = SessionError::ByCodex {
        method: "m".into(),
        code: Some(-32600),
    };
    assert_eq!(session.receive_within("m", 1, None, 5.0), Err(by_codex));
    drop(send);
    assert_eq!(session.receive_within("m", 1, None, 5.0), gone);
}

/// The end of a run comes after more than is kept: it is kept, and what it takes the place of is the oldest news.
#[test]
fn the_end_of_a_turn_is_kept_when_the_news_is_too_much() {
    let mut said = String::new();
    for number in 0..EVENTS + 5 {
        said += &format!("{{\"method\":\"item/delta\",\"params\":{number}}}\n");
    }
    said += "{\"method\":\"turn/completed\",\"params\":{}}\n";
    let (send, _answers) = sync_channel(RESPONSES);
    let events = Events::default();
    let counts = Arc::default();
    read(
        said.as_bytes(),
        Arc::default(),
        send,
        Arc::clone(&events),
        counts,
    );
    let kept = events.lock().unwrap();
    assert_eq!(kept.len(), EVENTS);
    assert_eq!(kept[0]["params"], Value::from(1));
    assert_eq!(kept[EVENTS - 1]["method"], Value::from("turn/completed"));
}
