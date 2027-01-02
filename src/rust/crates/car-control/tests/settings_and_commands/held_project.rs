use super::*;
use crate::answers::{key, record, thread};
use rusqlite::types::Value as Cell;

/// A Codex home whose state database names the project of each conversation.
fn codex_state(folder: &std::path::Path, threads: &[(usize, &str)]) {
    std::fs::create_dir_all(folder).unwrap();
    let database = rusqlite::Connection::open(folder.join("state_5.sqlite")).unwrap();
    database
        .execute_batch(
            "CREATE TABLE threads (id TEXT PRIMARY KEY, rollout_path TEXT, source TEXT, thread_source TEXT, \
             archived INTEGER, history_mode TEXT, name TEXT, cwd TEXT, project_id TEXT)",
        )
        .unwrap();
    for (n, project) in threads {
        database
            .execute(
                "INSERT INTO threads VALUES (?1, '', 'vscode', '', 0, '', '', 'C:\\work', ?2)",
                (thread(*n), project),
            )
            .unwrap();
    }
}

#[test]
fn one_whose_project_cannot_be_read_is_held_with_the_project() {
    let made = twin_common::made("project-unread");
    codex_state(
        &made.folder.join("codex"),
        &[(1, "shop"), (2, "shop"), (3, "other")],
    );
    // A second home whose database is there and cannot be read just now.
    let work = made.folder.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("state_5.sqlite"), "not a database".repeat(400)).unwrap();
    let path = Value::from(work.to_str().unwrap());
    let mut home = Map::new();
    home.insert("path".into(), path);
    home.insert("alias".into(), Value::from("work"));
    let mut changes = Map::new();
    changes.insert(
        "codex_homes".into(),
        Value::Array(vec![Value::Object(home)]),
    );
    made.control
        .update_settings(&Value::Object(changes))
        .unwrap();
    let os = made.control.host.os();
    let home_key = car_policy::settings::homes::key(
        &*os,
        &car_machine::json::Str::from(work.to_str().unwrap()),
    )
    .unwrap();
    for n in 1..=4 {
        record(&made, n, &[]);
    }
    record(&made, 5, &[("home_key", &format!("'{home_key}'"))]);

    let mut asked = row(1).into_bytes();
    asked.pop();
    let asked = format!("{},\"always\":false}}", String::from_utf8(asked).unwrap());
    let answer = done(&made, "project-rule", &asked);

    let held = |n| cell(&made, n, "hold") != Cell::Null;
    assert!(held(1) && held(2), "the project's own");
    assert!(!held(3), "another project's");
    assert!(!held(4), "it was read, and belongs to none");
    assert!(
        held(5),
        "whose it is cannot be told: it waits for the person"
    );
    assert_eq!(answer.get("held"), Some(&Value::from(3)));

    // The one the person named cannot be guessed at.
    let asked = format!(
        "{{\"interruption_id\":\"{}\",\"thread_id\":\"{}\",\"always\":false}}",
        key(5),
        thread(5)
    );
    assert_eq!(refused(&made, "project-rule", &asked), "project_unreadable");
}
