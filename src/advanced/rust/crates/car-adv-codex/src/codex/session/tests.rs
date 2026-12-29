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
        Arc::new(Mutex::new(None)),
        send,
        Arc::default(),
        Arc::default(),
    );
    assert!(matches!(
        answers.recv_timeout(Duration::from_secs(1)),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    ));
}
