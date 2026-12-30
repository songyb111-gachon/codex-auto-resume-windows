//! The check-up over cells nobody writes: every field of the result it says in words, of the heartbeat it reads and of
//! the rows it judges, and the check itself over damaged files. The answers were written down before the fields got
//! types (data/odd_checkup.txt).
use super::*;
use car_machine::json;
use car_watcher::checkup;

#[path = "../support/odd_cells.rs"]
mod cells;

fn compact(value: &Value) -> String {
    json::to_string(value, &json::Options::new().separators(",", ":")).unwrap()
}

const RESULT: &str = r#"{"summary":"watcher_stopped","watcher_running":false,
"conversations":[{"thread":"thread-1","home":null,"status":"failed","category":"usage_limit","completed_at":99000.0,"reason":null,"kind":null,"turns_under":"thread-9","brought":true,"remaining":["category_off"],"records":[]},
{"thread":"thread-2","home":2,"status":"failed","category":"unknown","completed_at":98000.0,"reason":"other_kind","kind":"exec","turns_under":null,"brought":false,"remaining":[],"records":["waiting_reset"]}],
"left_out":{"conversations":3,"unchecked":2},
"split":[{"thread":"thread-1","turns_under":"thread-9"}],
"homes":[{"home":null,"state_written":90000.0,"history_written":91000.0,"current":true,"readable":true,"cloud_tasks":2}],
"cloud_tasks":2,
"usage":{"read":true,"read_at":99900.0,"five_hour":12.5,"weekly":40,"reset_at":103600},
"notices":{"route":"card","do_not_disturb":false,"app_allowed":true},
"codex":{"version":"1.2.3","tier":"verified","engine_found":true},
"skips":["a line"]}"#;

/// The lines a cell changes, by their place.
fn changed(plain: &[String], given: &Value) -> String {
    let now = checkup::lines(given, 100_000.0, "en");
    if now.len() == plain.len() {
        let said: Vec<String> = now
            .iter()
            .zip(plain)
            .enumerate()
            .filter(|(_, (is, was))| is != was)
            .map(|(at, (is, _))| format!("{at}: {}", is.trim()))
            .collect();
        return said.join(" / ");
    }
    let said: Vec<&str> = now
        .iter()
        .filter(|line| !plain.contains(line))
        .map(|line| line.trim())
        .collect();
    format!("{} lines: {}", now.len(), said.join(" / "))
}

#[test]
fn every_odd_field_of_a_result_is_said_as_it_was() {
    let plain = checkup::lines(&cells::json(RESULT), 100_000.0, "en");
    let mut said = plain.clone();
    for path in [
        "summary",
        "watcher_running",
        "conversations",
        "conversations/0",
        "conversations/0/thread",
        "conversations/0/status",
        "conversations/0/category",
        "conversations/0/completed_at",
        "conversations/0/reason",
        "conversations/0/kind",
        "conversations/0/brought",
        "conversations/0/remaining",
        "conversations/0/records",
        "conversations/1/status",
        "conversations/1/reason",
        "conversations/1/kind",
        "conversations/1/brought",
        "left_out",
        "left_out/conversations",
        "left_out/unchecked",
        "split",
        "split/0",
        "split/0/thread",
        "split/0/turns_under",
        "homes",
        "homes/0",
        "homes/0/home",
        "homes/0/readable",
        "homes/0/state_written",
        "homes/0/history_written",
        "homes/0/current",
        "cloud_tasks",
        "usage",
        "usage/read",
        "usage/read_at",
        "usage/five_hour",
        "usage/weekly",
        "usage/reset_at",
        "notices",
        "notices/route",
        "notices/do_not_disturb",
        "notices/app_allowed",
        "codex",
        "codex/version",
        "codex/tier",
        "codex/engine_found",
        "skips",
    ] {
        said.extend(cells::each(RESULT, path, |given| changed(&plain, given)));
    }
    for other in ["null", "[]", "{}", "3"] {
        let lines = checkup::lines(&cells::json(other), 100_000.0, "en");
        said.push(format!("whole {other} => {}", lines.join(" / ")));
    }
    super::written::hold(
        "odd-checkup-lines",
        &said,
        include_str!("../data/odd_checkup_lines.txt"),
    );
}

#[test]
fn every_odd_reading_and_row_is_judged_as_it_was() {
    let mut said = Vec::new();
    const STATUS: &str = r#"{"watcher":{"usage":{"read_at":5.0,"windows":[
        {"window_minutes":300,"used_percent":12.5,"reset_at":200.0},
        {"window_minutes":10080,"used_percent":40,"reset_at":150},
        {"window_minutes":300,"used_percent":99,"reset_at":50}]}}}"#;
    let usage = |given: &Value| compact(&checkup::usage(given, 100.0));
    said.push(format!("usage => {}", usage(&cells::json(STATUS))));
    for path in [
        "watcher",
        "watcher/usage",
        "watcher/usage/read_at",
        "watcher/usage/windows",
        "watcher/usage/windows/0",
        "watcher/usage/windows/0/window_minutes",
        "watcher/usage/windows/0/used_percent",
        "watcher/usage/windows/0/reset_at",
        "watcher/usage/windows/1/reset_at",
    ] {
        said.extend(cells::each(STATUS, path, usage));
    }
    for minutes in ["300.0", "10080.0", "\"300\"", "300.5"] {
        let status = STATUS.replacen(
            "\"window_minutes\":300",
            &format!("\"window_minutes\":{minutes}"),
            1,
        );
        said.push(format!(
            "minutes {minutes} => {}",
            usage(&cells::json(&status))
        ));
    }
    const ROWS: &str = r#"[{"status":"failed","records":["sent"],"reason":null,"brought":true,"remaining":[]},
        {"status":"failed","records":[],"reason":"newer_turn","brought":true,"remaining":["category_off","before_window"]},
        {"status":"completed","records":[1]}]"#;
    let judged = |given: &Value| {
        let Value::Array(rows) = given else {
            unreachable!()
        };
        format!(
            "{} {}",
            checkup::summary(rows, false, &Value::Null),
            checkup::summary(rows, true, &Value::Null)
        )
    };
    said.push(format!("summary => {}", judged(&cells::json(ROWS))));
    for path in [
        "1",
        "1/status",
        "1/records",
        "1/reason",
        "1/remaining",
        "1/brought",
        "2/status",
    ] {
        said.extend(cells::each(ROWS, path, judged));
    }
    const UNRANKED: &str =
        r#"[{"status":"failed","reason":null,"brought":true,"remaining":["zz","yy"]}]"#;
    for path in ["0/reason", "0/remaining", "0/brought"] {
        said.extend(cells::each(UNRANKED, path, judged));
    }
    for cell in cells::CELLS.iter().filter(|cell| **cell != "missing") {
        said.push(format!(
            "cloud {cell} => {}",
            checkup::summary(&[], true, &cells::json(cell))
        ));
    }
    let presence = |given: &Value| {
        let Value::Object(found) = given else {
            unreachable!()
        };
        compact(&checkup::presence(found))
    };
    const PROBES: &str = r#"{"notification_state":5,"notification_mode":0,"app_notifications":0,"screen_reader":false,"remote_session":false,"session_locked":false}"#;
    for path in [
        "notification_state",
        "notification_mode",
        "app_notifications",
        "screen_reader",
        "session_locked",
    ] {
        said.extend(cells::each(PROBES, path, presence));
    }
    for (at, cell) in [
        (None, "en"),
        (Some(f64::NAN), "en"),
        (Some(f64::INFINITY), "en"),
        (Some(-5.0), "en"),
        (Some(3599.9), "ko"),
        (Some(172_800.0), "en"),
    ] {
        said.push(format!(
            "ago {at:?} => {} / {}",
            checkup::ago(at, cell),
            checkup::within(at.unwrap_or(0.0), cell)
        ));
    }
    super::written::hold(
        "odd-checkup",
        &said,
        include_str!("../data/odd_checkup.txt"),
    );
}

/// A Codex home with one paginated conversation a row: its id, the turn's state, the error as Codex stored it and when
/// it completed.
pub fn codex(folder: &Path, turns: &[(&str, &str, Option<&str>, Option<i64>)]) {
    let connect = car_store::session::connect;
    let sessions = folder.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let state = connect(&folder.join("state_5.sqlite")).unwrap();
    let history = connect(&folder.join("thread_history_1.sqlite")).unwrap();
    state.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,rollout_path TEXT,source TEXT,thread_source TEXT,archived INTEGER,history_mode TEXT)").unwrap();
    history.execute_batch("CREATE TABLE thread_turns(thread_id TEXT,turn_id TEXT,status TEXT,error_json TEXT,started_at INTEGER,completed_at INTEGER,rollout_ordinal INTEGER,first_user_item_id TEXT);
        CREATE TABLE thread_items(thread_id,turn_id,item_id,item_type,item_json);
        CREATE TABLE thread_history_projection_state(thread_id TEXT PRIMARY KEY,next_rollout_byte_offset)").unwrap();
    for (at, (id, turn, error, completed)) in turns.iter().enumerate() {
        let file = sessions.join(format!("rollout-{id}.jsonl"));
        let line = format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"originator\":\"Codex Desktop\",\"source\":\"vscode\",\"thread_source\":\"user\"}}}}\n"
        );
        std::fs::write(&file, &line).unwrap();
        state
            .execute(
                "INSERT INTO threads VALUES(?,?,'vscode','user',0,'paginated')",
                (id, file.to_str().unwrap()),
            )
            .unwrap();
        history
            .execute(
                "INSERT INTO thread_history_projection_state VALUES(?,?)",
                (id, line.len() as i64),
            )
            .unwrap();
        history
            .execute(
                "INSERT INTO thread_turns VALUES(?,?,?,?,?,?,1,NULL)",
                (
                    id,
                    format!("0a1b2c3d-0002-7000-8000-{at:012x}"),
                    turn,
                    error,
                    completed.map(|at| at - 5),
                    completed,
                ),
            )
            .unwrap();
    }
}

const LIMIT: &str = r#"{"message":"limit","codexErrorInfo":"usageLimitExceeded"}"#;
const NOW: i64 = 1_790_000_000;
const TURNS: &[(&str, &str, Option<&str>, Option<i64>)] = &[
    (
        "0a1b2c3d-0001-7000-8000-000000000001",
        "failed",
        Some(LIMIT),
        Some(NOW - 60),
    ),
    (
        "0a1b2c3d-0001-7000-8000-000000000002",
        "failed",
        Some("damaged {"),
        Some(NOW - 120),
    ),
    (
        "0a1b2c3d-0001-7000-8000-000000000003",
        "completed",
        None,
        Some(NOW - 180),
    ),
    ("0a1b2c3d-0001-7000-8000-000000000004", "failed", None, None),
];

type Presence = fn() -> Result<Value, car_control::host::Raised>;

fn checked(
    name: &str,
    said: &mut Vec<String>,
    presence: Presence,
    make: impl FnOnce(&Path, &Control),
) {
    let folder = std::env::temp_dir().join(format!("car-odd-check-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("home").join("config")).unwrap();
    std::fs::create_dir_all(folder.join("codex")).unwrap();
    let control = control(&folder);
    // The state exists, as it does wherever a watcher ran once.
    drop(car_store::Store::open(&control.state_dir(), control.host.links()).unwrap());
    make(&folder, &control);
    let found = checkup::for_bundle(&control, b"a key of the table", NOW as f64, &presence);
    match found.map(Value::into_object) {
        Ok(Ok(mut found)) => {
            // Each file's own time is the clock's, not the table's.
            if let Some(Value::Array(homes)) = found.get_mut("homes") {
                for home in homes {
                    if let Value::Object(home) = home {
                        for at in ["state_written", "history_written"] {
                            if let Some(Value::Float(_)) = home.get(at) {
                                home.insert(at.into(), "a time".into());
                            }
                        }
                    }
                }
            }
            let words = found.shift_remove("lines").unwrap();
            let Value::Array(words) = &words else {
                unreachable!()
            };
            for (key, value) in &found {
                said.push(format!(
                    "{name} {} => {}",
                    key.as_str().unwrap(),
                    compact(value)
                ));
            }
            said.push(format!("{name} second line => {}", compact(&words[1])));
        }
        other => said.push(format!("{name} => {other:?}")),
    }
    let _ = std::fs::remove_dir_all(&folder);
}

fn toast() -> Result<Value, car_control::host::Raised> {
    Ok(cells::json(
        r#"{"route":"toast","do_not_disturb":false,"app_allowed":true}"#,
    ))
}

#[test]
fn the_check_over_damaged_files_says_what_it_said() {
    let mut said = Vec::new();
    checked("no-codex", &mut said, toast, |_, _| ());
    checked("four-turns", &mut said, toast, |folder, control| {
        codex(&folder.join("codex"), TURNS);
        let store = car_store::Store::open(&control.state_dir(), control.host.links()).unwrap();
        store.set_enabled(true, (NOW - 3600) as f64).unwrap();
    });
    checked("paused", &mut said, toast, |folder, _| {
        codex(&folder.join("codex"), &TURNS[..1]);
        std::fs::write(folder.join("codex").join("disabled"), b"").unwrap();
    });
    checked("damaged-history", &mut said, toast, |folder, _| {
        codex(&folder.join("codex"), &TURNS[..1]);
        std::fs::write(
            folder.join("codex").join("thread_history_1.sqlite"),
            b"no database",
        )
        .unwrap();
    });
    fn silent() -> Result<Value, car_control::host::Raised> {
        Err(car_control::host::Raised::new("OSError", "probe"))
    }
    checked("no-presence", &mut said, silent, |_, _| ());
    for (name, text) in [
        ("settings-empty", ""),
        ("settings-damaged", "{\"config_version\": 2,"),
        ("settings-list", "[]"),
        (
            "homes-null",
            r#"{"config_version":2,"codex_homes":null,"interface_language":7}"#,
        ),
        (
            "homes-odd",
            r#"{"config_version":2,"codex_homes":[null,3,{},{"path":null},{"path":7,"alias":"x"},{"path":""}]}"#,
        ),
    ] {
        checked(name, &mut said, toast, |folder, _| {
            let file = folder.join("home").join("config").join("settings.json");
            std::fs::write(file, text).unwrap();
        });
    }
    let folder = std::env::temp_dir().join(format!("car-odd-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("home").join("config")).unwrap();
    std::fs::create_dir_all(folder.join("codex")).unwrap();
    let control = control(&folder);
    drop(car_store::Store::open(&control.state_dir(), control.host.links()).unwrap());
    let view = |given: &Value| {
        std::fs::write(folder.join("codex").join("compat.json"), compact(given)).unwrap();
        let found = checkup::for_bundle(&control, b"k", NOW as f64, &toast).unwrap();
        let Value::Object(found) = &found else {
            unreachable!()
        };
        compact(found.get("codex").unwrap())
    };
    const VIEW: &str =
        r#"{"whole":{"overall":"verified","engine":{"found":true,"version":"1.2.3"}}}"#;
    for path in [
        "whole",
        "whole/overall",
        "whole/engine",
        "whole/engine/found",
        "whole/engine/version",
    ] {
        said.extend(cells::each(VIEW, path, |given| match given {
            Value::Object(map) => view(map.get("whole").unwrap_or(&Value::Null)),
            _ => unreachable!(),
        }));
    }
    let _ = std::fs::remove_dir_all(&folder);
    super::written::hold(
        "odd-check-run",
        &said,
        include_str!("../data/odd_check_run.txt"),
    );
}
