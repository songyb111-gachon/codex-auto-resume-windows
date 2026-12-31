//! What a recovered turn made, counted in the part of a split conversation it is in.

use super::*;

const THREAD: &str = "0a1b2c3d-0001-7000-8000-00000000000a";
const PART: &str = "0a1b2c3d-0001-7000-8000-00000000000d";
const TURN: &str = "0a1b2c3d-0001-7000-8000-00000000000e";

#[test]
fn a_turn_of_a_later_part_is_counted() {
    let home = std::env::temp_dir().join(format!("car-report-split-{}", std::process::id()));
    std::fs::create_dir_all(home.join("sessions")).unwrap();
    let file = home.join(format!("sessions/rollout-2026-12-03-{THREAD}_{PART}.jsonl"));
    let meta = format!(
        r#"{{"type":"session_meta","payload":{{"id":"{THREAD}","originator":"Codex Desktop","source":"vscode","thread_source":"user"}}}}"#
    );
    std::fs::write(&file, meta + "\n").unwrap();
    let state = rusqlite::Connection::open(home.join("state_5.sqlite")).unwrap();
    state
        .execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,rollout_path TEXT,source TEXT,thread_source TEXT,archived INTEGER,history_mode TEXT)")
        .unwrap();
    state
        .execute(
            "INSERT INTO threads VALUES(?,?,'vscode','user',0,'paginated')",
            [THREAD, file.to_str().unwrap()],
        )
        .unwrap();
    let history = rusqlite::Connection::open(home.join("thread_history_1.sqlite")).unwrap();
    history
        .execute_batch("CREATE TABLE thread_turns(thread_id,turn_id,status,error_json,started_at,completed_at,rollout_ordinal,first_user_item_id,final_agent_item_id);
                        CREATE TABLE thread_items(thread_id,turn_id,item_id,item_type,item_json,rollout_ordinal);
                        CREATE TABLE thread_history_projection_state(thread_id TEXT PRIMARY KEY,next_rollout_byte_offset)")
        .unwrap();
    for number in ["1", "2"] {
        history
            .execute(
                "INSERT INTO thread_items VALUES(?,?,?,?,'{}',1)",
                [PART, TURN, number, evidence::PROGRESS[0]],
            )
            .unwrap();
    }
    drop((state, history));
    let mut row = Map::new();
    row.insert("thread_id".into(), THREAD.into());
    row.insert("recovery_turn_id".into(), TURN.into());
    let os: Arc<dyn Os + Send + Sync> = Arc::new(car_codex::system::PolicyOs);
    let (read, found) = progress_counts(&os, &home, &[row]);
    assert_eq!(read, HistoryRead::Read);
    let found: Vec<_> = found
        .into_iter()
        .map(|counts| counts.map(ProgressCounts::into_fields))
        .collect();
    assert_eq!(
        found,
        [Some(ProgressCounts::new([2, 0, 0, 0]).into_fields())]
    );
    std::fs::remove_dir_all(home).unwrap();
}

/// A copy of the log that another program holds may name another version around any of the records.
#[test]
fn a_report_is_not_written_from_part_of_the_log() {
    use std::os::windows::fs::OpenOptionsExt;
    let home = std::env::temp_dir().join(format!("car-report-log-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let name = home.to_str().unwrap();
    let os = car_config::Os::here(false, Arc::new(car_control::host::Probe));
    let paths = Paths::new(Some(name), name, &|_| None, os).unwrap();
    drop(
        car_store::Store::open(
            Path::new(&paths.state_dir),
            Arc::new(car_control::host::Probe),
        )
        .unwrap(),
    );
    std::fs::create_dir_all(&paths.logs_dir).unwrap();
    let older = format!("{}.1", paths.log_file);
    for log in [&older, &paths.log_file] {
        std::fs::write(log, "").unwrap();
    }
    let world = World {
        os: Arc::new(car_codex::system::PolicyOs),
        clock: &car_platform::localclock::Crt,
        watcher: &|| None,
    };
    let refused = || read(&paths, &world, &home, None, 0., None).err();
    // Read whole, it names no version yet.
    assert_eq!(refused(), Some(Refused::Code(NO_ENGINE_VERSION)));
    for log in [&older, &paths.log_file] {
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(log)
            .unwrap();
        assert_eq!(refused(), Some(Refused::Code(LOG_UNREADABLE)));
        drop(held);
    }
    assert_eq!(refused(), Some(Refused::Code(NO_ENGINE_VERSION)));
    std::fs::remove_dir_all(home).unwrap();
}
