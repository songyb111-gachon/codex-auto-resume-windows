//! The analytics card and its file count every conversation and project of the time asked for, and what is unread is said.

use super::*;
use car_adv::runtime::Runtime;
use car_adv_codex::codex::{inuse, tokens};
use car_adv_control::control::analytics::view;
use car_adv_policy::arming::ArmRequest;
use rusqlite::params;

const DAY: &str = "2026-09-04";

fn thread(number: usize) -> String {
    format!("0a1b2c3d-0001-7000-8000-{number:012}")
}

/// A scratch Codex home the watcher is told of, with usage_analytics on; `check` in its runtime.
fn scratch(name: &str, measured: Table, check: impl FnOnce(&Runtime, &Path)) {
    let base = home(name);
    let codex = base.join("codex");
    std::fs::create_dir_all(codex.join("sessions/2026/09/05")).unwrap();
    let paths = paths_of(&base);
    inuse::tell(
        &paths.home,
        &codex.join("codex.exe").to_string_lossy(),
        &codex.to_string_lossy(),
        &car_config::Os::here(false, Arc::new(NoLinks)),
    )
    .unwrap();
    runtime(&base, &world(Some(ENGINE), None), measured).enter(|runtime| {
        for capability in ["usage_meter", "usage_analytics"] {
            let definition = runtime.registry.get(capability).unwrap().clone();
            let warnings = runtime.arming().warnings(&definition, None);
            let warnings = warnings.iter().map(|word| Value::from(word.as_str()));
            let answer = runtime.arming().arm(&ArmRequest {
                capability: capability.into(),
                state: "armed".into(),
                revision: definition.revision.into(),
                generation: runtime.state.meta().unwrap()["generation"].clone(),
                acknowledged_version: ENGINE.into(),
                warnings: Value::Array(warnings.collect()),
                also: Value::Null,
                keep_on: Value::Bool(false),
                actor: "dashboard".into(),
            });
            let answer = answer.unwrap().unwrap();
            assert_eq!(get(&answer, "done"), Some(&Value::Bool(true)), "{answer:?}");
        }
        runtime.states(true, &[]).unwrap();
        check(runtime, &codex);
    });
    inuse::forget(&paths.home);
    std::fs::remove_dir_all(&base).unwrap();
}

fn database(codex: &Path, name: &str, tables: &str) -> rusqlite::Connection {
    let made = rusqlite::Connection::open(codex.join(name)).unwrap();
    made.execute_batch(tables).unwrap();
    made
}

fn threads(codex: &Path) -> rusqlite::Connection {
    database(
        codex,
        "state_5.sqlite",
        "CREATE TABLE threads(id TEXT PRIMARY KEY,rollout_path TEXT,source TEXT,thread_source TEXT,archived INTEGER,\
         history_mode TEXT,cwd TEXT,title TEXT,tokens_used INTEGER)",
    )
}

/// `count` conversations of 10 tokens each, every one with a turn that ended in the last week and an older one.
fn conversations(codex: &Path, count: usize) {
    let known = threads(codex);
    let history = database(
        codex,
        "thread_history_1.sqlite",
        "CREATE TABLE thread_turns(thread_id TEXT,turn_id TEXT,status TEXT,error_json TEXT,started_at INTEGER,\
         completed_at INTEGER,rollout_ordinal INTEGER,rollout_end_byte_offset INTEGER,first_user_item_id TEXT,\
         final_agent_item_id TEXT);
         CREATE TABLE thread_items(thread_id TEXT,turn_id TEXT,item_id TEXT,item_type TEXT,item_json TEXT,\
         rollout_ordinal INTEGER)",
    );
    for number in 1..=count {
        let id = thread(number);
        known
            .execute(
                "INSERT INTO threads VALUES (?1,'','vscode','user',0,'paginated','C:\\Work\\one','A task',10)",
                [&id],
            )
            .unwrap();
        for ordinal in 1..=2 {
            let ended = T0 as i64 - 60 * number as i64 - ordinal;
            history
                .execute(
                    "INSERT INTO thread_turns VALUES (?1,?2,'completed',NULL,?3,?3,?4,NULL,NULL,NULL)",
                    params![id, format!("{ordinal}-{id}"), ended, ordinal],
                )
                .unwrap();
        }
    }
}

fn number(found: &Value, path: &[&str]) -> Option<i64> {
    let mut found = found;
    for name in path {
        found = get(found, name)?;
    }
    match found {
        Value::Int(number) => number.as_i64(),
        _ => None,
    }
}

#[test]
fn lifetime_totals_count_every_conversation_and_say_how_many_are_not_shown() {
    let failed = table(&[(Measurement::Mtok, Verdict::Fail, ENGINE)]);
    scratch("whole-lifetime", failed, |runtime, codex| {
        conversations(codex, 63);
        let card = view(runtime, &7.into()).unwrap();
        assert_eq!(get(&card, "route"), Some(&"lifetime".into()), "{card:?}");
        assert_eq!(number(&card, &["total", "lifetime"]), Some(630));
        let Some(Value::Array(projects)) = get(&card, "projects") else {
            panic!("{card:?}")
        };
        let Some(Value::Array(shown)) = get(&projects[0], "conversations") else {
            panic!("{card:?}")
        };
        let more = number(&projects[0], &["more"]).unwrap();
        assert_eq!((projects.len(), shown.len() as i64 + more), (1, 63));
        assert!(more > 0);
    });
}

#[test]
fn the_file_names_every_project_of_its_rows() {
    let passed = table(&[(Measurement::Mtok, Verdict::Pass, ENGINE)]);
    scratch("whole-file", passed, |runtime, codex| {
        let known = threads(codex);
        for number in 1..=70 {
            let id = thread(number);
            known
                .execute(
                    "INSERT INTO threads VALUES (?1,'','vscode','user',0,'paginated',?2,'A task',10)",
                    params![id, format!("C:\\Work\\project-{number}")],
                )
                .unwrap();
            let day = Map::from_iter([(
                DAY.into(),
                Value::Array([number, 0, 1, 0, 1].map(|n| (n as i64).into()).to_vec()),
            )]);
            let (key, digest) = (format!("{number:016x}"), format!("{:016x}", number + 1000));
            let (file, id) = (Value::from(key.as_str()), Value::from(id.as_str()));
            runtime
                .state
                .ingest_file(
                    &file,
                    &id,
                    &1.into(),
                    &1.into(),
                    &1.into(),
                    &Value::Object(day),
                    &Value::from(digest.as_str()),
                    &Value::Null,
                )
                .unwrap();
        }
        let card = view(runtime, &7.into()).unwrap();
        let more = number(&card, &["more"]).unwrap();
        assert!(more > 0, "{card:?}");
        let path = codex.join("usage.csv");
        let argument = Map::from_iter([
            ("days".into(), 7.into()),
            ("path".into(), path.to_str().unwrap().into()),
        ]);
        let saved = car_adv_control::control::analytics::save_csv(runtime, &argument).unwrap();
        assert_eq!(number(&saved, &["rows"]), Some(70), "{saved:?}");
        let written = std::fs::read_to_string(&path).unwrap();
        for number in 1..=70 {
            let row = format!("{DAY},project-{number},{number},0,1,0,1,\r\n");
            assert!(written.contains(&row), "{row} in {written}");
        }
    });
}

#[test]
fn what_the_last_pass_left_unread_is_said_however_little_it_is() {
    let passed = table(&[(Measurement::Mtok, Verdict::Pass, ENGINE)]);
    scratch("whole-behind", passed, |runtime, codex| {
        let id = thread(1);
        let path = codex.join(format!(
            "sessions/2026/09/05/rollout-2026-09-05T00-00-00-{id}.jsonl"
        ));
        let meta = format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\"}}}}\n");
        let event = "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\"}}\n";
        let file = std::fs::File::create(&path).unwrap();
        let write = |text: &str, at: f64| {
            std::io::Write::write_all(&mut &file, text.as_bytes()).unwrap();
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64(at);
            file.set_modified(at).unwrap();
        };
        write(&(meta.clone() + event), T0 - 600.0);
        let behind = || get(&view(runtime, &7.into()).unwrap(), "behind").cloned();
        let passed = |offset: usize| {
            let homes = [codex.to_string_lossy().into_owned()];
            let found = tokens::rollouts(&car_codex::system::PolicyOs, &homes, T0, 31).unwrap();
            assert_eq!(found.len(), 1);
            let state = &runtime.state;
            state
                .ingest_file(
                    &found[0].key.as_str().into(),
                    &id.as_str().into(),
                    &found[0].size.into(),
                    &(offset as i64).into(),
                    &Value::Int((found[0].changed_ns as i64).into()),
                    &Value::Object(Map::new()),
                    &Value::Null,
                    &Value::Null,
                )
                .unwrap();
            let stamp = OptionKey::LastIngest.as_str().into();
            state
                .stamp(&"usage_analytics".into(), &stamp, &(T0 as i64 - 300).into())
                .unwrap();
        };
        // The pass came to its end inside the file.
        passed(meta.len());
        assert_eq!(behind(), Some(Value::Bool(true)));
        passed(meta.len() + event.len());
        assert_eq!(behind(), Some(Value::Bool(false)));
        // What Codex wrote since the pass is the next pass's, and no older conversation.
        write(event, T0 - 100.0);
        assert_eq!(behind(), Some(Value::Bool(false)));
    });
}
