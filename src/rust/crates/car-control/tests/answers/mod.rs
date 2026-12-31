//! Many requests to one scratch installation, each answer kept as the line a front end reads, held against a file of
//! answers recorded from an earlier build. What differs is left beside the test's temporary files to look at.

#![allow(dead_code)]

use car_control::Control;
use car_machine::json::{Map, Options, Str, Value, to_string};
use car_store::Store;
use car_store::records::Register;

use crate::twin_common::Made;

pub const NOW: f64 = 1_790_000_000.0;

pub fn key(n: usize) -> String {
    format!("{n:064x}")
}

pub fn thread(n: usize) -> String {
    format!("0a1b2c3d-0001-7000-8000-{n:012}")
}

pub struct Answers {
    text: String,
    folder: String,
}

impl Answers {
    pub fn new(made: &Made) -> Answers {
        Answers {
            text: String::new(),
            folder: made.folder.to_string_lossy().into_owned(),
        }
    }

    /// The scratch folder is another one in every run.
    fn unnamed(&self, line: &str) -> String {
        let escaped = self.folder.replace('\\', "\\\\");
        line.replace(&escaped, "<folder>")
            .replace(&self.folder, "<folder>")
    }

    pub fn say(&mut self, line: &str) {
        let line = self.unnamed(line);
        self.text.push_str(&line);
        self.text.push('\n');
    }

    /// The next installation's answers after this one's.
    pub fn append(&mut self, next: Answers) {
        self.text.push_str(&next.text);
    }

    pub fn head(&mut self, title: &str) {
        self.say(&format!("== {title}"));
    }

    /// One line through the window's own door, and what comes back.
    pub fn ask(&mut self, control: &Control, command: &str, argument: &str) {
        let shown: String = self.unnamed(argument).chars().take(160).collect();
        let input = format!("{{\"id\":0,\"command\":\"{command}\",\"argument\":{argument}}}\n");
        let mut out = Vec::new();
        car_control::bridge::serve(control, &mut input.as_bytes(), &mut out);
        let reply = String::from_utf8(out).unwrap();
        let reply = reply.trim_end();
        let reply = reply
            .strip_prefix("{\"id\": 0, \"reply\": ")
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or(reply);
        self.say(&format!("{command} {shown} => {reply}"));
    }

    pub fn value(&mut self, name: &str, value: &Value) {
        let shown = to_string(value, &Options::wire()).unwrap();
        self.say(&format!("{name} => {shown}"));
    }

    /// Every row a query reads, each cell with the kind it is stored as.
    pub fn table(&mut self, made: &Made, query: &str) {
        let database = open(made);
        let mut statement = database.prepare(query).unwrap();
        let count = statement.column_count();
        let mut rows = statement.query([]).unwrap();
        self.head(query);
        while let Some(row) = rows.next().unwrap() {
            let cells: Vec<String> = (0..count)
                .map(|at| format!("{:?}", row.get::<_, rusqlite::types::Value>(at).unwrap()))
                .collect();
            self.say(&cells.join(" "));
        }
    }

    /// The recorded file keeps a long line's beginning, its length and its digest. The whole lines are left in the
    /// temporary folder, to be compared with an earlier build's.
    pub fn held(self, name: &str, recorded: &str) {
        let folded: String = self.text.lines().map(folded).collect();
        if folded == recorded.replace("\r\n", "\n") {
            return;
        }
        let place = |kind: &str| {
            std::env::temp_dir().join(format!("{name}-{}{kind}.txt", std::process::id()))
        };
        std::fs::write(place(""), &folded).unwrap();
        std::fs::write(place("-whole"), &self.text).unwrap();
        let mut shown = String::new();
        for (at, (now, then)) in folded.lines().zip(recorded.lines()).enumerate() {
            if now != then {
                shown.push_str(&format!("{}:\n  now  {now}\n  then {then}\n", at + 1));
                if shown.len() > 6000 {
                    break;
                }
            }
        }
        panic!(
            "{} lines, {} recorded; all of them in {}\n{shown}",
            folded.lines().count(),
            recorded.lines().count(),
            place("-whole").display()
        );
    }
}

fn folded(line: &str) -> String {
    const WHOLE: usize = 420;
    let count = line.chars().count();
    if count <= WHOLE {
        return format!("{line}\n");
    }
    let digest = line.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |held, byte| {
        (held ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let start: String = line.chars().take(240).collect();
    format!("{start} ... {count} characters, {digest:016x}\n")
}

pub fn state_file(made: &Made) -> std::path::PathBuf {
    std::path::PathBuf::from(&made.control.paths.state_dir).join("state.sqlite")
}

pub fn open(made: &Made) -> rusqlite::Connection {
    rusqlite::Connection::open(state_file(made)).unwrap()
}

/// One record a failed turn left, the `n`th, and what a test sets of it after.
pub fn record(made: &Made, n: usize, changes: &[(&str, &str)]) {
    let at = NOW - 10_000.0 + 10.0 * n as f64;
    let detection: Map = [
        ("thread_id", Value::from(thread(n))),
        (
            "turn_id",
            Value::from(format!("0a1b2c3d-0002-7000-8000-{n:012}")),
        ),
        ("completed_at", Value::Float(at - 5.0)),
        ("started_at", Value::Float(at - 9.5)),
        ("ordinal", Value::from(2)),
        ("interruption_id", Value::from(key(n))),
        ("reset_at", Value::Float(NOW + 5000.0)),
        ("limit_type", Value::from("codex.primary")),
        ("uncertain", Value::Bool(false)),
        ("category", Value::from("usage_limit")),
    ]
    .into_iter()
    .map(|(name, value)| (Str::from(name), value))
    .collect();
    let folder = std::path::PathBuf::from(&made.control.paths.state_dir);
    let store = Store::open(&folder, made.control.host.links()).unwrap();
    store
        .register(&detection, at, &Register::default())
        .unwrap();
    drop(store);
    let database = open(made);
    for (column, value) in changes {
        database
            .execute(
                &format!("UPDATE interruptions SET {column} = {value} WHERE interruption_id = ?1"),
                [key(n)],
            )
            .unwrap();
    }
}
