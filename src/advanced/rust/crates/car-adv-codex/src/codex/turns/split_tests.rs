//! A conversation Codex split: what each reader finds of the turns kept under a later part's id.

use super::*;
use car_codex::{chains::ChainMemory, rollout, system::PolicyOs};
use std::sync::Mutex;

const A: &str = "0a1b2c3d-0001-7000-8000-00000000000a";
const B: &str = "0a1b2c3d-0001-7000-8000-00000000000b";
const C: &str = "0a1b2c3d-0001-7000-8000-00000000000c";
const D: &str = "0a1b2c3d-0001-7000-8000-00000000000d";

/// A Codex home whose conversation A goes on in a part of its own, D.
struct Home(std::path::PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new(name: &str) -> Home {
        let folder = format!("car-split-{name}-{}", std::process::id());
        let home = Home(std::env::temp_dir().join(folder));
        std::fs::create_dir_all(home.0.join("sessions")).unwrap();
        let current = home.part(3, D);
        let state = Connection::open(home.0.join("state_5.sqlite")).unwrap();
        state.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,rollout_path TEXT,source TEXT,thread_source TEXT,archived INTEGER,history_mode TEXT);
                             CREATE TABLE thread_spawn_edges(parent_thread_id,child_thread_id,status)").unwrap();
        state
            .execute(
                "INSERT INTO threads VALUES(?,?,'vscode','user',0,'paginated')",
                [A, current.to_str().unwrap()],
            )
            .unwrap();
        let history = Connection::open(home.0.join("thread_history_1.sqlite")).unwrap();
        history.execute_batch("CREATE TABLE thread_turns(thread_id,turn_id,status,error_json,started_at,completed_at,rollout_ordinal,first_user_item_id,final_agent_item_id);
                               CREATE TABLE thread_items(thread_id,turn_id,item_id,item_type,item_json,rollout_ordinal);
                               CREATE TABLE thread_history_projection_state(thread_id TEXT PRIMARY KEY,next_rollout_byte_offset)").unwrap();
        home
    }

    fn part(&self, day: u32, id: &str) -> std::path::PathBuf {
        let path = self
            .0
            .join(format!("sessions/rollout-2026-12-{day:02}-{A}_{id}.jsonl"));
        std::fs::write(&path, format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{A}\",\"originator\":\"Codex Desktop\",\"source\":\"vscode\",\"thread_source\":\"user\"}}}}\n")).unwrap();
        rollout::forget();
        path
    }

    fn text(&self) -> &str {
        self.0.to_str().unwrap()
    }

    fn turns(&self) -> Turns {
        Turns::new(self.text(), Arc::new(PolicyOs))
    }

    fn state(&self, statement: &str, values: impl rusqlite::Params) {
        let state = Connection::open(self.0.join("state_5.sqlite")).unwrap();
        state.execute(statement, values).unwrap();
    }

    fn history(&self, statement: &str, values: impl rusqlite::Params) {
        let history = Connection::open(self.0.join("thread_history_1.sqlite")).unwrap();
        history.execute(statement, values).unwrap();
    }

    /// A turn of the part `id`: the turn is named as `turn`.
    fn turn(&self, id: &str, turn: &str, status: &str, error: Option<&str>, started: i64) {
        self.history(
            "INSERT INTO thread_turns VALUES(?,?,?,?,?,1788628000,5,NULL,NULL)",
            (id, turn, status, error, started),
        );
    }

    fn item(&self, id: &str, kind: &str, json: &str) {
        self.history(
            "INSERT INTO thread_items VALUES(?1,?1,?2,?2,?3,1)",
            [id, kind, json],
        );
    }
}

#[test]
fn a_returning_part_changes_neither_the_latest_slot_nor_the_order_between_turns() {
    let (a, b, c, d) = (A, B, C, D);
    let made = Home::new("order");
    let (root, home) = (&made.0, made.text());
    let split = |day, id| made.part(day, id);
    for id in [b, c, d] {
        made.turn(id, id, "failed", None, 1_788_627_900);
    }
    let memory = ChainMemory::new(Some(&root.join("split-chains.json")), true);
    let core =
        LocalSource::new(Arc::new(PolicyOs), home, Some(Arc::new(Mutex::new(memory)))).unwrap();
    let original = core.latest(a).unwrap().unwrap()["ordinal"].clone();
    let thread = Value::from(a);
    let turns = Turns::new(home, Arc::new(PolicyOs));
    let span = SPAN as i64;
    assert_eq!(original, Value::from(span + 5));
    // Only core saw D alone. The advanced reader first sees B and D together.
    split(1, b);
    assert_eq!(turns.latest(&thread).unwrap().unwrap().ordinal, SPAN + 5);
    assert_eq!(core.latest(a).unwrap().unwrap()["ordinal"], original);
    split(2, c);
    assert_eq!(turns.latest(&thread).unwrap().unwrap().ordinal, SPAN + 5);
    let at_b = Value::from(2 * span + 5);
    let at_c = Value::from(3 * span + 5);
    assert_eq!(turns.between(&thread, &at_b, &original), Ok(1));
    assert_eq!(turns.between(&thread, &at_c, &original), Ok(0));
    assert_eq!(turns.between(&thread, &Value::from(0), &original), Ok(2));
    assert!(turns.between(&thread, &original, &at_b).is_err());
}

/// A conversation begun under its own id and gone on under a part's: a message in each, and a turn Codex had no room for.
fn gone_on(name: &str) -> Home {
    let home = Home::new(name);
    home.turn(A, A, "completed", None, 1_788_620_000);
    home.item(
        A,
        "userMessage",
        r#"{"content":[{"type":"text","text":"first"}]}"#,
    );
    let error = r#"{"message":"m","codexErrorInfo":"serverOverloaded"}"#;
    home.turn(D, D, "failed", Some(error), 1_788_627_900);
    home.item(
        D,
        "userMessage",
        r#"{"content":[{"type":"text","text":"second"}]}"#,
    );
    home.item(D, "agentMessage", r#"{"text":"a reply"}"#);
    home.item(D, "commandExecution", "{}");
    home
}

#[test]
fn the_chat_page_shows_the_messages_of_every_part() {
    let home = gone_on("chat");
    let reader = crate::codex::conversation::Conversation {
        home: home.text().to_owned(),
        os: Arc::new(PolicyOs),
    };
    let shown = reader.view(&Value::from(A)).unwrap();
    let said = |turn: &Value| car_machine::json::to_string(turn, &Default::default()).unwrap();
    let shown: Vec<String> = shown.iter().map(said).collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown[0].contains("first"), "{shown:?}");
    for part in ["second", "a reply", "\"commands\": 1", D] {
        assert!(shown[1].contains(part), "{part}: {shown:?}");
    }
}

#[test]
fn the_code_of_a_failure_is_found_in_the_part_it_is_in() {
    let home = gone_on("code");
    let code = |turn: &str| home.turns().turn_code(&Value::from(A), &Value::from(turn));
    assert_eq!(code(D), Ok(Value::from("serverOverloaded")));
    assert_eq!(code(A), Ok(Value::Null));
    assert_eq!(code(B), Ok(Value::Null));
}

fn numbered(number: usize) -> String {
    format!("0a1b2c3d-0002-7000-8000-{number:012x}")
}

#[test]
fn every_running_conversation_is_named_however_many_began_later() {
    let home = Home::new("running");
    for number in 0..60 {
        let id = numbered(number);
        let started = 1_788_627_900 - number as i64;
        home.turn(&id, &id, "inProgress", None, started);
    }
    let found = home.turns().running(&Value::Null).unwrap();
    assert_eq!(found.len(), 60);
    assert_eq!(found[59], numbered(59));
}

#[test]
fn a_subagent_past_the_twentieth_is_read() {
    let home = Home::new("children");
    let edge = "INSERT INTO thread_spawn_edges VALUES(?,?,'open')";
    for number in 0..30 {
        let id = numbered(number);
        home.state(edge, [A, &id]);
        let status = if number == 29 { "failed" } else { "completed" };
        home.turn(&id, &id, status, None, 1_788_627_900);
    }
    let lineage = crate::codex::lineage::Lineage {
        home: home.text().to_owned(),
        os: Arc::new(PolicyOs),
    };
    let children = lineage.children(&Value::from(A)).unwrap();
    assert_eq!(children.len(), 30);
    assert_eq!(children[29].status, Value::from("failed"));
}
