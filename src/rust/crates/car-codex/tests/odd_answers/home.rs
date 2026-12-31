//! A home whose databases hold one odd cell at a time, and every question the engine and the watcher ask of it.
use super::*;
use car_codex::errors::Error;
use car_policy::settings::os::Os;

/// Paths answered by the standard library alone.
struct StdOs;

impl Os for StdOs {
    fn is_symlink(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|found| found.file_type().is_symlink())
    }
    fn is_junction(&self, _path: &Path) -> bool {
        false
    }
    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        String::from_utf16_lossy(text)
            .to_lowercase()
            .encode_utf16()
            .collect()
    }
    fn abspath(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn resolve(&self, text: &[u16]) -> Result<Vec<u16>, &'static str> {
        let plain = String::from_utf16_lossy(text);
        let found = std::fs::canonicalize(&plain).map_or(plain, |each| {
            let shown = each.to_string_lossy().into_owned();
            shown
                .strip_prefix("\\\\?\\")
                .map_or(shown.clone(), str::to_owned)
        });
        Ok(found.encode_utf16().collect())
    }
}

struct Home {
    folder: PathBuf,
    source: LocalSource,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const FIRST: i64 = 1_790_000_000;

impl Home {
    fn new(name: &str) -> Home {
        let folder =
            std::env::temp_dir().join(format!("car-odd-answers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("sessions")).expect("a scratch home");
        let source = LocalSource::new(
            Arc::new(StdOs),
            &folder.to_string_lossy(),
            Some(Arc::new(Mutex::new(ChainMemory::new(None, true)))),
        )
        .expect("a reader");
        let home = Home { folder, source };
        let file = home.rollout();
        std::fs::write(&file, format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{A}\",\"originator\":\"Codex Desktop\",\"source\":\"vscode\",\"thread_source\":\"user\"}}}}\n\
             {{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"rate_limits\":{{\"limit_id\":\"codex\",\"primary\":{{\"used_percent\":100,\"resets_at\":1790003600}}}}}}}}\n\
             {{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_complete\",\"turn_id\":\"{T}\",\"error\":{{\"codex_error_info\":\"usage_limit_exceeded\"}}}}}}\n"
        )).expect("a rollout");
        let size = std::fs::metadata(&file).expect("its size").len();
        let path = file.to_string_lossy().replace('\'', "''");
        // No column declares a type, so every kind of cell stays what it is.
        home.run("state_5.sqlite", &format!(
            "CREATE TABLE threads(id,rollout_path,source,thread_source,archived,history_mode,name,cwd,project_id,model,approval_mode,tokens_used INT);
             CREATE TABLE projects(id,name);
             INSERT INTO projects VALUES('p1','A project');
             INSERT INTO threads VALUES('{A}','{path}','vscode','user',0,'paginated','A plan','C:\\work\\plan','p1','gpt','never',12);"
        ));
        home.run("thread_history_1.sqlite", &format!(
            "CREATE TABLE thread_turns(thread_id,turn_id,status,error_json,started_at,completed_at,rollout_ordinal,rollout_end_byte_offset,first_user_item_id,final_agent_item_id);
             CREATE TABLE thread_items(thread_id,turn_id,item_id,item_type,item_json,rollout_ordinal,created_at_ms);
             CREATE TABLE thread_history_projection_state(thread_id,next_rollout_byte_offset);
             INSERT INTO thread_history_projection_state VALUES('{A}',{size});
             INSERT INTO thread_turns VALUES('{A}','{T}','failed','{{\"codexErrorInfo\":\"usageLimitExceeded\"}}',{FIRST},{FIRST}+100,5,{size},'i1',NULL);
             INSERT INTO thread_items VALUES('{A}','{T}','i1','userMessage','{{\"type\":\"userMessage\",\"content\":[{{\"type\":\"text\",\"text\":\"hello\"}}]}}',1,{FIRST}000);
             INSERT INTO thread_items VALUES('{A}','{T}','i2','agentMessage','{{\"type\":\"agentMessage\"}}',2,{FIRST}500);"
        ));
        home.run("queue_1.sqlite", &format!(
            "CREATE TABLE queued_items(id,thread_id,payload_json,created_at_ms);
             INSERT INTO queued_items VALUES('{Q}','{A}','{{\"UserInput\":{{\"content\":[{{\"type\":\"text\",\"text\":\"go on {MARKER}\"}}],\"client_id\":\"{CLIENT}\"}}}}',{FIRST}000);"
        ));
        home
    }

    fn rollout(&self) -> PathBuf {
        self.folder
            .join("sessions")
            .join(format!("rollout-{A}.jsonl"))
    }

    fn run(&self, name: &str, statements: &str) {
        rusqlite::Connection::open(self.folder.join(name))
            .and_then(|db| {
                // Scratch rows need no waiting for the disk.
                db.execute_batch(&format!(
                    "PRAGMA synchronous=OFF; BEGIN; {statements} COMMIT;"
                ))
            })
            .expect(statements);
    }

    /// The turn our own message started, after the failed one.
    fn resumed(&self) {
        self.run("thread_history_1.sqlite", &format!(
            "INSERT INTO thread_turns VALUES('{A}','{U}','completed',NULL,{FIRST}+200,{FIRST}+300,6,NULL,'i3','i4');
             INSERT INTO thread_items VALUES('{A}','{U}','i3','userMessage','{{\"type\":\"userMessage\",\"clientId\":\"{CLIENT}\",\"content\":[{{\"type\":\"text\",\"text\":\"go on {MARKER}\"}}]}}',3,{FIRST}000);
             INSERT INTO thread_items VALUES('{A}','{U}','i4','agentMessage','{{\"type\":\"agentMessage\"}}',4,{FIRST}000);"
        ));
    }
}

/// SQL texts of the kinds of cell a column can hold.
const CELLS: [&str; 13] = [
    "NULL",
    "0",
    "-1",
    "7",
    "1790000050",
    "1790000050.5",
    "9223372036854775807",
    "''",
    "'failed'",
    "'inProgress'",
    "'[1]'",
    "'0a1b2c3d-0001-7000-8000-0000000000c9'",
    "x'6661696c6564'",
];

/// The kinds alone, for a column that few questions read.
const FEW: [&str; 5] = ["NULL", "7", "''", "'failed'", "x'6661696c6564'"];

fn list(found: car_codex::Result<Vec<Map>>) -> String {
    match found {
        Ok(rows) => show(&Value::Array(rows.into_iter().map(Value::Object).collect())),
        Err(error) => refusal(&error),
    }
}

fn one(found: car_codex::Result<Map>) -> String {
    match found {
        Ok(map) => show(&Value::Object(map)),
        Err(error) => refusal(&error),
    }
}

fn refusal(error: &Error) -> String {
    format!("!{} {}", error.class(), error.message())
}

fn questions(source: &LocalSource, name: &str, lines: &mut Vec<String>) {
    let since = Value::from(FIRST - 1000);
    let now = Value::from(FIRST + 5000);
    let mut say = |word: &str, found: String| lines.push(format!("{name} {word} {found}"));
    say(
        "failures",
        list(source.latest_failures(&since, &set(&["auth", "usage_limit"]), true, true)),
    );
    say(
        "passed",
        one(source.passed_over(&since, &since, false, &set(&[]), None, None)),
    );
    say(
        "every",
        one(source.passed_over(&since, &since, true, &set(&[]), Some(1), None)),
    );
    say("skips", one(source.watch_skips(&since, &since, &set(&[]))));
    say(
        "latest",
        match source.latest(A) {
            Ok(found) => maybe(Ok(found)),
            Err(error) => refusal(&error),
        },
    );
    say("progress", one(source.progress(A, &Value::from(5))));
    say("hint", one(source.reset_hint(A, T)));
    say("snapshot", one(source.failure_snapshot(A, T)));
    say(
        "stalled",
        list(source.stalled_turns(&since, &Value::from(60), &now)),
    );
    say("observed", one(source.turn_observation(A, T, MARKER)));
    say(
        "counts",
        match source.turn_item_counts(A, T) {
            Ok(found) => maybe(Ok(found)),
            Err(error) => refusal(&error),
        },
    );
    say(
        "produced",
        format!(
            "{:?}",
            source.turn_progress(A, T).map_err(|error| refusal(&error))
        ),
    );
    say("presence", one(source.marker_presence(A, MARKER)));
    say(
        "markers",
        format!(
            "{:?}",
            source
                .turn_markers(A, U, &[MARKER.to_owned(), CLIENT.to_owned()])
                .map_err(|error| refusal(&error))
        ),
    );
    say("rows", list(source.marker_rows(A, MARKER)));
    say("client rows", list(source.marker_rows(A, CLIENT)));
    say(
        "later",
        list(source.later_turns(A, &Value::from(5), MARKER)),
    );
    say("projection", one(source.projection(A)));
    let threads = [A.to_owned()];
    for found in source.projections(&threads) {
        say("projections", one(found));
    }
    say(
        "activity",
        one(source.activity(&threads, &now, &Value::from(60), &Value::from(FIRST + 10))),
    );
    say("queued", list(source.queued_rows(A, MARKER)));
    say("fingerprints", list(source.queued_fingerprints(A, MARKER)));
    say("watched", list(source.watched_queue(A, CLIENT)));
    say("row", one(source.queue_row(A, Q, MARKER)));
    say(
        "foreign",
        format!(
            "{:?}",
            source
                .foreign_queued(A, MARKER)
                .map_err(|error| refusal(&error))
        ),
    );
    say("identity", one(source.identity(A)));
    say(
        "identities",
        format!(
            "{:?}",
            source
                .identities([A])
                .get(A)
                .map(|found| show(&Value::Object(found.clone())))
        ),
    );
    say("facts", one(source.task_facts(A, true, true)));
    say(
        "project",
        format!(
            "{:?}",
            source.project_key(A).map_err(|error| refusal(&error))
        ),
    );
}

/// What each odd cell moved, against the answers of the home as it stands.
struct Compared {
    home: Home,
    name: &'static str,
    before: Vec<String>,
    lines: Vec<String>,
}

impl Compared {
    fn new(name: &'static str, resumed: bool) -> Compared {
        let home = Home::new(name);
        if resumed {
            home.resumed();
        }
        let mut before = Vec::new();
        questions(&home.source, "whole", &mut before);
        Compared {
            home,
            name,
            lines: before.clone(),
            before,
        }
    }

    fn ask(&mut self, name: &str) {
        let mut now = Vec::new();
        questions(&self.home.source, name, &mut now);
        for (was, is) in self.before.iter().zip(now) {
            // Only what the odd cell moved.
            if was.strip_prefix("whole") != is.strip_prefix(name) {
                self.lines.push(is);
            }
        }
    }

    /// Each cell put in place of `table`'s own in the row `key` is `id` of, one at a time.
    fn cells(
        &mut self,
        (file, table): (&str, &str),
        (key, id): (&str, &str),
        column: &str,
        cells: &[&str],
    ) {
        for cell in cells {
            self.home.run(
                file,
                &format!(
                "DROP TABLE IF EXISTS kept_rows; CREATE TABLE kept_rows AS SELECT * FROM {table};
                UPDATE {table} SET {column}={cell} WHERE {key}='{id}';"
            ),
            );
            self.ask(&format!("{table}.{column}={cell}"));
            self.home.run(file, &format!(
                "DELETE FROM {table}; INSERT INTO {table} SELECT * FROM kept_rows; DROP TABLE kept_rows;"
            ));
        }
    }

    fn held(self) {
        let folder = self.home.folder.to_string_lossy().into_owned();
        assert!(
            self.lines.iter().all(|line| !line.contains(&folder)),
            "no path leaves the reader"
        );
        held(self.name, &self.lines);
    }
}

const TURNS: (&str, &str) = ("thread_history_1.sqlite", "thread_turns");
const ITEMS: (&str, &str) = ("thread_history_1.sqlite", "thread_items");
const OFFSETS: (&str, &str) = ("thread_history_1.sqlite", "thread_history_projection_state");
const QUEUE: (&str, &str) = ("queue_1.sqlite", "queued_items");
const THREADS: (&str, &str) = ("state_5.sqlite", "threads");

#[test]
fn a_failed_turns_cells_are_answered_as_they_were() {
    let mut asked = Compared::new("home_failed", false);
    for column in [
        "turn_id",
        "status",
        "error_json",
        "started_at",
        "completed_at",
        "rollout_ordinal",
        "rollout_end_byte_offset",
        "first_user_item_id",
    ] {
        asked.cells(TURNS, ("turn_id", T), column, &CELLS);
    }
    asked.held();
}

#[test]
fn a_later_turns_cells_are_answered_as_they_were() {
    let mut asked = Compared::new("home_later", true);
    for column in [
        "turn_id",
        "status",
        "completed_at",
        "rollout_ordinal",
        "first_user_item_id",
        "final_agent_item_id",
    ] {
        asked.cells(TURNS, ("turn_id", U), column, &CELLS);
    }
    asked.held();
}

#[test]
fn an_items_and_a_queued_messages_cells_are_answered_as_they_were() {
    let mut asked = Compared::new("home_items", true);
    for column in [
        "turn_id",
        "item_type",
        "item_json",
        "rollout_ordinal",
        "created_at_ms",
    ] {
        asked.cells(ITEMS, ("item_id", "i3"), column, &FEW);
    }
    for column in ["id", "payload_json", "created_at_ms"] {
        asked.cells(QUEUE, ("id", Q), column, &FEW);
    }
    asked.cells(
        OFFSETS,
        ("thread_id", A),
        "next_rollout_byte_offset",
        &CELLS,
    );
    asked.held();
}

#[test]
fn a_conversations_cells_and_a_missing_table_are_answered_as_they_were() {
    let mut asked = Compared::new("home_threads", true);
    for column in [
        "source",
        "thread_source",
        "archived",
        "history_mode",
        "name",
        "cwd",
        "project_id",
        "model",
        "approval_mode",
        "tokens_used",
    ] {
        asked.cells(THREADS, ("id", A), column, &FEW);
    }
    for (file, table) in [
        ITEMS,
        OFFSETS,
        QUEUE,
        ("state_5.sqlite", "projects"),
        THREADS,
    ] {
        asked
            .home
            .run(file, &format!("ALTER TABLE {table} RENAME TO away;"));
        asked.ask(&format!("without {table}"));
        asked
            .home
            .run(file, &format!("ALTER TABLE away RENAME TO {table};"));
    }
    // A name no conversation has, and texts no question takes.
    for (thread, proof) in [(B, MARKER), ("x", MARKER), (A, "x"), (A, A)] {
        let source = &asked.home.source;
        asked.lines.push(format!(
            "asked {thread} {proof} {} {} {} {}",
            one(source.turn_observation(thread, T, proof)),
            list(source.marker_rows(thread, proof)),
            list(source.queued_rows(thread, proof)),
            one(source.projection(thread))
        ));
    }
    asked.held();
}

#[test]
fn a_cell_is_the_kind_it_was_stored_as() {
    let db = rusqlite::Connection::open_in_memory().expect("a database");
    let mut lines = Vec::new();
    for cell in CELLS {
        let row = sql::first(&db, &format!("SELECT {cell} AS Held, 1 AS other"), &[])
            .expect(cell)
            .expect("a row");
        let held = row.get("held");
        lines.push(format!(
            "{cell} {} {} {:?} {} {} {}",
            show(&row.value("HELD")),
            held.truthy(),
            held.text(),
            held.kind(),
            row.has("away"),
            show(&Value::Object(row.dict()))
        ));
    }
    held("cells", &lines);
}
