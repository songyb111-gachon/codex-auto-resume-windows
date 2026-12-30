use super::*;
use car_codex::system::PolicyOs;
use car_store::session::connect;
use std::{fs, path::PathBuf};

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn absent_tables_keep_unknown_readings_and_invalid_time_keeps_its_diagnostic() {
    let path = std::env::temp_dir().join(format!("car-source-check-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let home = Home(path);
    let source =
        CodexSource(LocalSource::new(Arc::new(PolicyOs), home.0.to_str().unwrap(), None).unwrap());
    let id = "0a1b2c3d-0001-7000-8000-000000000001";
    let expected = source.projection(id).unwrap();
    assert_eq!(source.try_projection(id).unwrap().into_row(), expected);
    assert_eq!(
        source
            .try_projections(&[id.into()])
            .map(|r| r.unwrap().into_row())
            .collect::<Vec<_>>(),
        vec![expected]
    );
    let error = source
        .0
        .latest_failures(&Value::Float(1.), &BTreeSet::new(), false, false)
        .unwrap_err();
    assert_eq!(
        source.latest_failures(1., &[], false, false),
        Err(error.class())
    );
    assert_eq!(
        source.try_latest_failures(1., &[], false, false),
        Err(car_machine::lax::Fault::of(error.class(), error.message()))
    );
}

#[test]
fn ordered_readings_match_individual_checks_across_chunks() {
    let path =
        std::env::temp_dir().join(format!("car-v0629-r6-projections-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let home = Home(path);
    let sessions = home.0.join("sessions");
    fs::create_dir(&sessions).unwrap();
    let state = connect(&home.0.join("state_5.sqlite")).unwrap();
    let history = connect(&home.0.join("thread_history_1.sqlite")).unwrap();
    state.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,rollout_path TEXT,source TEXT,thread_source TEXT,archived INTEGER,history_mode TEXT); BEGIN").unwrap();
    history.execute_batch("CREATE TABLE thread_turns(thread_id TEXT,turn_id TEXT,status TEXT,error_json TEXT,started_at INTEGER,completed_at INTEGER,rollout_ordinal INTEGER,first_user_item_id TEXT);
        CREATE TABLE thread_items(thread_id,turn_id,item_id,item_type,item_json);
        CREATE TABLE thread_history_projection_state(thread_id TEXT PRIMARY KEY,next_rollout_byte_offset); BEGIN").unwrap();
    let mut ids = Vec::new();
    for i in 1..=130 {
        let id = format!("0a1b2c3d-0001-7000-8000-{i:012x}");
        let file = sessions.join(format!("rollout-{id}.jsonl"));
        let line = format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"originator\":\"Codex Desktop\",\"source\":\"vscode\",\"thread_source\":\"user\"}}}}\n"
        );
        fs::write(&file, &line).unwrap();
        state
            .execute(
                "INSERT INTO threads VALUES(?,?,'vscode','user',?,'paginated')",
                (&id, file.to_str().unwrap(), i % 13 == 0),
            )
            .unwrap();
        let offset = if i % 7 == 0 { 0 } else { line.len() as i64 };
        history
            .execute(
                "INSERT INTO thread_history_projection_state VALUES(?,?)",
                (&id, offset),
            )
            .unwrap();
        ids.push(id);
    }
    state.execute_batch("COMMIT").unwrap();
    history.execute_batch("COMMIT").unwrap();
    let reader =
        CodexSource(LocalSource::new(Arc::new(PolicyOs), home.0.to_str().unwrap(), None).unwrap());
    ids[62] = "invalid".into();
    ids[64] = ids[0].clone();
    for n in [0, 1, 2, 65, 130] {
        let scalar: Vec<_> = ids[..n].iter().map(|id| reader.projection(id)).collect();
        assert_eq!(reader.projections(&ids[..n]).collect::<Vec<_>>(), scalar);
        let typed = reader
            .try_projections(&ids[..n])
            .map(|r| r.map(|p| p.into_row()).map_err(|e| e.class()))
            .collect::<Vec<_>>();
        assert_eq!(typed, scalar);
    }
    assert_eq!(
        reader.projection(&ids[0]).unwrap().get("fresh"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        reader.projection(&ids[6]).unwrap().get("fresh"),
        Some(&Value::Bool(false))
    );

    // A change after taking the first answer must be visible in the next.
    let mut batch = reader.projections(&ids[..2]);
    assert_eq!(batch.next(), Some(reader.projection(&ids[0])));
    let file = sessions.join(format!("rollout-{}.jsonl", ids[1]));
    fs::write(file, "x".repeat(1024)).unwrap();
    let changed = reader.projection(&ids[1]).unwrap();
    assert_eq!(changed.get("fresh"), Some(&Value::Bool(false)));
    assert_eq!(batch.next(), Some(Ok(changed)));
}
