//! What the runtime makes of each odd question and each odd answer, point by point: a hook the code lacks, one that
//! raises or panics, a word of another point, a text that spells a word, a tuple beside a set, a record that is none.
//! `data/plug_answers.txt` holds it; `CAR_WRITE_PLUG_ANSWERS=1` writes it anew.

#[path = "../examples/advprobe/defs.rs"]
#[allow(dead_code)]
mod defs;
#[path = "fault_table/edges.rs"]
mod edges;
#[path = "../examples/advtrace/scripted.rs"]
mod scripted;
#[path = "../examples/advprobe/util.rs"]
#[allow(dead_code)]
mod util;

use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use car_adv::capabilities::Code;
use car_adv::capabilities::anycode::Loose;
use car_adv::runtime::{Options, Runtime, Shared};
use car_adv_machine::vocabulary::{Actor, ArmingState, AutoResult, Measurement, OptionKey};
use car_adv_policy::measured::Table;
use car_adv_policy::registry::Registry;
use car_adv_policy::seam::{Edges, StatePort, Unavailable};
use car_adv_policy::statement::Catalogs;
use car_machine::domain::record::Record;
use car_machine::json::{Map, Options as Written, Value, from_str, to_string};
use car_policy::plug::{Alternative, Errand, Point, Read, View};
use edges::NoEdges;
use scripted::{Asked, Scripted, said};

const NOW: f64 = 1_800_000_100.0;
const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";
const FIRST: &str = "test_first";
const SECOND: &str = "test_second";
const VIEW: &str = r#"{"status": "ok", "engine": {"found": true, "version": "0.155.0"}, "capabilities":
    {"not_loaded_recovery": {"state": "COMPATIBLE", "reason": "local_checks_passed"}}}"#;

fn json(text: &str) -> Value {
    from_str(text).unwrap_or_else(|_| panic!("{text}"))
}

fn written(value: &Value) -> String {
    to_string(value, &Written::new()).unwrap_or_else(|_| "half a text".to_owned())
}

struct Counter(Mutex<u64>);

impl car_adv_store::state::seam::Tokens for Counter {
    fn hex(&self, count: usize) -> String {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *held += 1;
        format!("{:0>width$x}", *held, width = count * 2)
    }
}

struct Sight;

impl View for Sight {
    fn now(&self) -> f64 {
        NOW
    }
    fn read_record(&self, _id: &str) -> Read<Option<Record>> {
        Ok(None)
    }
}

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Two capabilities at the points of a case, scripted: what the second is still asked shows what the first one's
/// answer was taken for.
struct World {
    shared: Arc<Shared>,
    asked: Asked,
    home: Home,
    /// How many of the hooks asked and of the journal's lines are told already.
    heard: usize,
    noted: usize,
}

fn folder() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "plug-answers-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&dir).unwrap();
    dir
}

fn copied(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            std::fs::create_dir(&to).unwrap();
            copied(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// Homes where the first capability stands on, and where it stands watched: every world begins as a copy of one.
struct Homes(Vec<(ArmingState, Home)>);

impl Homes {
    fn new() -> Homes {
        Homes(
            [ArmingState::Armed, ArmingState::Shadow]
                .map(|state| (state, begun(state)))
                .into(),
        )
    }

    fn world(&self, points: &[&str], script: &str, state: ArmingState) -> World {
        let home = Home(folder());
        let (_, from) = self.0.iter().find(|(each, _)| *each == state).unwrap();
        copied(&from.0, &home.0);
        world(home, points, script)
    }
}

fn begun(state: ArmingState) -> Home {
    let World { shared, home, .. } = world(Home(folder()), &["records"], &script("", ""));
    let held = shared.enter(|runtime| runtime.state.clone());
    for (id, state) in [(FIRST, state), (SECOND, ArmingState::Armed)] {
        StatePort::move_to(
            &*held,
            id,
            state,
            Actor::Dashboard,
            None,
            Some(&1_i64.into()),
            Some("0.155.0"),
            None,
            None,
            NOW - 100.0,
        )
        .unwrap();
    }
    home
}

fn world(home: Home, points: &[&str], script: &str) -> World {
    let definition = |id: &str, prefix: &str| {
        let points = points
            .iter()
            .map(|point| format!("{point:?}"))
            .collect::<Vec<_>>()
            .join(",");
        defs::from_json(&json(&format!(
            r#"{{"id": "{id}", "kind": "route", "points": [{points}], "revision": 1, "departs_from": ["A11", "A20"],
                "compat": "not_loaded_recovery", "ceilings": [3, 2], "journal_prefix": "{prefix}", "codes": ["woke"],
                "measurements": [], "options": [], "rules_editor": false, "samples": true, "resends": false,
                "requires": [], "wordings": [], "narrowed_by": [], "sends": null}}"#
        )))
        .unwrap()
    };
    let registry = Registry::new(vec![definition(FIRST, "tf"), definition(SECOND, "ts")]).unwrap();
    let text = home.0.to_string_lossy();
    let os = car_config::Os::here(false, Arc::new(car_control::host::Probe));
    let paths = car_config::Paths::new(Some(&text), &text, &|_| None, os).unwrap();
    let asked: Asked = Arc::new(Mutex::new(Vec::new()));
    let (script, hears) = (json(script), asked.clone());
    let shared = Shared::new(
        paths,
        Options {
            registry: Arc::new(registry),
            clock: Arc::new(|| NOW),
            policy: Arc::new(|| Ok(car_adv_policy::policy::none())),
            view: Some(Arc::new(|| Ok(json(VIEW)))),
            measured: Some(Arc::new(|| Ok(Table::new()))),
            live: None,
            catalogs: Catalogs::new(String::new(), Box::new(|| "en".to_owned())),
            edges: Box::new(NoEdges),
            maker: Arc::new(move |definition, _| {
                let script = match &script {
                    Value::Object(map) => map.get(definition.id.as_str()).cloned(),
                    _ => None,
                };
                let script = script.unwrap_or(Value::Null);
                let code = Scripted::new(&definition.id, script, hears.clone());
                Some(Box::new(Loose(code)) as Box<dyn Code>)
            }),
            tokens: Arc::new(Counter(Mutex::new(0))),
            log: None,
            auto_check: None,
        },
    );
    World {
        shared,
        asked,
        home,
        heard: 0,
        noted: 0,
    }
}

type Step<'a> = (&'a str, &'a str);

/// One step: a point's name asked with a list of arguments, or one of the runtime's own ways in.
fn step(runtime: &Runtime, op: &str, args: &Value) -> Value {
    let none = Vec::new();
    let args = match args {
        Value::Array(args) => args,
        _ => &none,
    };
    let first = args.first().unwrap_or(&car_machine::json::NULL);
    let words = |found: Option<Vec<String>>| match found {
        None => "DEFER".into(),
        Some(words) => Value::Array(words.iter().map(|word| word.as_str().into()).collect()),
    };
    let failed = |class: &str| Value::Str(format!("raises {class}").as_str().into());
    let joined = |errands: Option<car_adv::runtime::tick::Errands>| match errands {
        None => "DEFER".into(),
        Some(errands) => {
            let mut guards = |body: &mut dyn FnMut(bool) -> Value| Ok(body(true));
            match errands.run(&Sight, &mut guards) {
                Ok(found) => Value::Array(vec!["errands".into(), found]),
                Err(_) => "errands failed".into(),
            }
        }
    };
    match op {
        "tick" => runtime
            .tick(&Sight)
            .map_or_else(|raised| failed(raised.class()), joined),
        "resident" => runtime
            .resident(&Sight)
            .map_or_else(|raised| failed(raised.class()), joined),
        "records" => runtime
            .records(&Sight)
            .map_or_else(|raised| failed(raised.class()), Value::Array),
        "concurrency" => runtime.partition(first).map_or_else(
            |raised| failed(raised.class()),
            |found| found.unwrap_or("DEFER".into()),
        ),
        "sessions" => runtime
            .sessions()
            .map_or_else(|raised| failed(raised.class()), words),
        "eligibility" => runtime
            .eligibility()
            .map_or_else(|raised| failed(raised.class()), words),
        "start_route" => runtime.start_route(first).map_or_else(
            |raised| failed(raised.class()),
            |found| Value::Array(vec![said(&found), runtime.start_held()]),
        ),
        "supervision" => runtime.supervise(first).map_or_else(
            |raised| failed(raised.class()),
            |found| Value::Array(vec![said(&found), runtime.supervise_held()]),
        ),
        "admitted" => match runtime.state.admission(first) {
            Ok(Some(row)) => Value::Array(
                ["capability", "answer", "rule_id", "sampled", "code"]
                    .iter()
                    .map(|name| row.get(*name).cloned().unwrap_or("no column".into()))
                    .collect(),
            ),
            Ok(None) => Value::Null,
            Err(_) => "refused".into(),
        },
        point => {
            let point = Point::parse(point).unwrap_or_else(|| panic!("{point}"));
            let args: Vec<&Value> = args.iter().collect();
            runtime
                .ask(point, &args)
                .map_or_else(|raised| failed(raised.class()), |found| said(&found))
        }
    }
}

impl World {
    fn stand(&self) -> String {
        self.shared.enter(|runtime| {
            let states = runtime.states(true, &[]).unwrap();
            let stand = |id| states.state_of(id).as_str();
            format!("{} {}", stand(FIRST), stand(SECOND))
        })
    }

    /// Whether the two still stand as they did when this world began.
    fn fresh(&self, first: ArmingState) -> bool {
        self.noted < 150 && self.stand() == format!("{} armed", first.as_str())
    }

    /// What `steps` come to: each answer, every hook asked, what the journal says of it and where the two stand
    /// afterwards.
    fn told(&mut self, steps: &[Step<'_>]) -> String {
        let mut line = String::new();
        for (op, args) in steps {
            let args = json(args);
            let found = catch_unwind(AssertUnwindSafe(|| {
                self.shared.enter(|runtime| step(runtime, op, &args))
            }));
            let found = found.map_or_else(|_| "panics".to_owned(), |found| written(&found));
            let _ = write!(line, "{found} ; ");
        }
        let short = |text: &str| text.replace("test_first", "1").replace("test_second", "2");
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let hooks: Vec<String> = asked[self.heard..]
            .iter()
            .map(|each| match each {
                Value::Array(each) => {
                    let each: Vec<String> = each.iter().map(written).collect();
                    short(&each.join(".").replace('"', ""))
                }
                other => written(other),
            })
            .collect();
        self.heard = asked.len();
        drop(asked);
        let _ = write!(line, "asked {} ; ", hooks.join(" "));
        let journal = self
            .shared
            .enter(|runtime| runtime.state.journal(&Value::Null, &200_i64.into()))
            .unwrap();
        let cell = |row: &Map, name: &str| match row.get(name) {
            Some(Value::Str(text)) => short(text.as_str().unwrap_or("half")),
            _ => "-".to_owned(),
        };
        let lines: Vec<String> = journal[self.noted..]
            .iter()
            .map(|row| {
                ["code", "capability", "reason", "point", "answer"]
                    .map(|name| cell(row, name))
                    .join(".")
            })
            .collect();
        self.noted = journal.len();
        let _ = write!(line, "journal {} ; ", lines.join(" "));
        let _ = write!(line, "stand {}", self.stand());
        line
    }
}

fn record(more: &str) -> String {
    format!(
        r#"{{"interruption_id": "{}", "thread_id": "{THREAD}", "state": "waiting", "category": "unknown"{more}}}"#,
        "a".repeat(64)
    )
}

/// Every answer a script can give: (its name, its spec).
fn answers() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = [
        ("raises", r#"{"raise": "ValueError"}"#),
        ("panics", r#"{"panic": true}"#),
        ("DEFER", r#""DEFER""#),
        ("BACKEND", r#""BACKEND""#),
        ("null", r#"{"value": null}"#),
        ("true", r#"{"value": true}"#),
        ("false", r#"{"value": false}"#),
        ("0", r#"{"value": 0}"#),
        ("1", r#"{"value": 1}"#),
        ("2", r#"{"value": 2}"#),
        ("2.0", r#"{"value": 2.0}"#),
        ("8", r#"{"value": 8}"#),
        ("9", r#"{"value": 9}"#),
        ("huge", r#"{"value": 99999999999999999999999}"#),
        ("empty text", r#"{"value": ""}"#),
        ("half a surrogate", r#"{"half": true}"#),
        ("words", r#"{"value": "Please go on."}"#),
        ("empty list", r#"{"value": []}"#),
        ("empty tuple", r#"{"tuple": []}"#),
        ("empty set", r#"{"set": []}"#),
        ("empty object", r#"{"value": {}}"#),
        ("object", r#"{"value": {"a": 1}}"#),
        ("tasks", r#"{"value": {"tasks": "running", "threads": []}}"#),
        (
            "odd tasks",
            r#"{"value": {"tasks": "other", "threads": []}}"#,
        ),
        ("channel", r#"{"channel": {}}"#),
        (
            "pooled channel",
            r#"{"channel": {"pools": {"value": true}}}"#,
        ),
        ("route", r#"{"route": {"words": true}}"#),
        ("errand", r#"{"errand": {"returns": {"ok": true}}}"#),
        ("raising errand", r#"{"errand": {"raise": "OSError"}}"#),
        ("start", r#"{"start": {}}"#),
    ]
    .map(|(name, spec)| (name.to_owned(), spec.to_owned()))
    .into();
    for (kind, items) in [
        ("cli and ide", r#"["cli", "ide"]"#),
        ("a desktop", r#"["every_desktop"]"#),
        ("one unknown", r#"["cli", "nonsense", "every_desktop", 3]"#),
        (
            "records",
            r#"[{"record_id": "r2", "thread_id": "t"}, {"record_id": "r1"}, {"record_id": null}, {"bad": 1}, 7]"#,
        ),
    ] {
        for (as_what, name) in [("value", "list"), ("tuple", "tuple"), ("set", "set")] {
            found.push((
                format!("{name}: {kind}"),
                format!(r#"{{"{as_what}": {items}}}"#),
            ));
        }
    }
    for word in Alternative::ALL.iter().chain(Alternative::BETA) {
        let word = word.as_str();
        found.push((word.to_owned(), format!(r#"{{"word": "{word}"}}"#)));
        found.push((format!("text {word}"), format!(r#"{{"value": "{word}"}}"#)));
    }
    found
}

/// The answers that differ where every one of them would only say the same again: one word of each kind.
fn few() -> impl Iterator<Item = (String, String)> {
    let left = [
        "1",
        "8",
        "9",
        "huge",
        "empty tuple",
        "empty set",
        "odd tasks",
    ];
    let words = ["hold", "admit", "verified_reset", "early", "capacity"];
    answers().into_iter().filter(move |(name, _)| {
        let word = name.strip_prefix("text ").unwrap_or(name);
        let is_word = Alternative::parse(word).is_some();
        let listed = name.contains(": ") && !name.starts_with("tuple: ");
        !left.contains(&name.as_str()) && !listed && (!is_word || words.contains(&word))
    })
}

/// Lines of one heading, answers that come to the same on one line, in the order they were first met.
fn grouped(out: &mut String, heading: &str, found: Vec<(String, String)>) {
    let _ = writeln!(out, "## {heading}");
    let mut lines: Vec<(String, Vec<String>)> = Vec::new();
    for (name, line) in found {
        match lines.iter_mut().find(|(each, _)| *each == line) {
            Some((_, names)) => names.push(name),
            None => lines.push((line, vec![name])),
        }
    }
    for (line, names) in lines {
        let _ = writeln!(out, "{}\n    {line}", names.join(" | "));
    }
}

const HOOKS: &[(&str, &str)] = &[
    ("gates", "gate"),
    ("outcome", "outcome"),
    ("schedule", "schedule"),
    ("text", "text"),
    ("sender", "sender"),
    ("delivery", "delivery"),
    ("unloaded", "unloaded"),
    ("admission", "admission"),
    ("start_route", "start_route"),
    ("supervision", "supervise"),
    ("notice", "notice"),
    ("power", "power"),
    ("records", "records"),
    ("tick", "tick"),
    ("resident", "resident"),
    ("concurrency", "partition"),
    ("sessions", "sessions"),
    ("eligibility", "eligibility"),
];

fn failure(takes: &str) -> String {
    let words: Vec<String> = Alternative::ALL
        .iter()
        .map(|word| format!("{:?}", word.as_str()))
        .collect();
    let takes = if takes.is_empty() {
        format!("[{}]", words.join(","))
    } else {
        takes.to_owned()
    };
    record(&format!(
        r#", "takes": {takes}, "completed_at": 1800000050.0, "code": "c", "status": 429, "form": "absent",
            "has_message": false"#
    ))
}

/// The questions of a point: (its name, its arguments), the ordinary one first.
fn questions(point: &str) -> Vec<(&'static str, String)> {
    let plain = record("");
    let mut found: Vec<(&'static str, String)> = match point {
        "gates" => vec![
            (
                "consent",
                format!(r#"["consent", {plain}, {{"consent": ["pass", "on"]}}]"#),
            ),
            (
                "no vector",
                format!(r#"["consent", {plain}, {{"name": "consent"}}]"#),
            ),
            ("a name that is no text", format!(r#"[7, {plain}, {{}}]"#)),
            ("record is null", r#"["consent", null, {}]"#.into()),
            ("record is a text", r#"["consent", "none", {}]"#.into()),
            ("record is empty", r#"["consent", {}, {}]"#.into()),
            (
                "known failure of a text",
                r#"["known_failure", "none", {}]"#.into(),
            ),
            (
                "known failure of none",
                r#"["known_failure", {"category": "unknown"}, {}]"#.into(),
            ),
        ],
        "outcome" => vec![
            ("failed", format!(r#"[{plain}, "failed"]"#)),
            ("an outcome that is no text", format!("[{plain}, 3]")),
        ],
        "schedule" => vec![
            ("due", format!("[{plain}, 1800000000.0]")),
            ("due is an object", format!("[{plain}, {{}}]")),
            ("due is null", format!("[{plain}, null]")),
        ],
        "text" => vec![
            ("words", format!(r#"[{plain}, "core's words"]"#)),
            ("words that are no text", format!("[{plain}, 3]")),
        ],
        "delivery" => vec![
            ("record", format!("[{plain}]")),
            ("of a route", format!("[{}]", record(r#", "route": true"#))),
            (
                "of a route said oddly",
                format!("[{}]", record(r#", "route": 1"#)),
            ),
        ],
        "admission" => vec![
            ("failure", format!("[{}]", failure(""))),
            ("takes nothing", format!("[{}]", failure("[]"))),
            ("takes is null", format!("[{}]", failure("null"))),
            ("takes numbers", format!("[{}]", failure("[1]"))),
            ("no takes", format!("[{plain}]")),
        ],
        "start_route" => vec![("request", r#"[{"argv": []}]"#.into())],
        "supervision" => vec![
            ("start", r#"[{"phase": "start"}]"#.into()),
            ("ended", r#"[{"phase": "ended"}]"#.into()),
            ("a phase that is no text", r#"[{"phase": 1}]"#.into()),
        ],
        "notice" => vec![("facts", r#"[{"kind": "near_limit"}]"#.into())],
        "power" => vec![("facts", r#"[{"tasks": []}]"#.into())],
        "concurrency" => vec![
            ("one record", format!("[[{plain}]]")),
            (
                "a list of oddities",
                format!(r#"[[null, 3, {{}}, {plain}]]"#),
            ),
            ("empty", "[[]]".into()),
        ],
        "records" | "tick" | "resident" | "sessions" | "eligibility" => {
            return vec![("asked", "[]".into())];
        }
        _ => vec![("record", format!("[{plain}]"))],
    };
    found.extend([
        ("nothing", "[]".to_owned()),
        ("null", "[null]".to_owned()),
        ("a number", "[5]".to_owned()),
        ("a text", r#"["no record"]"#.to_owned()),
        ("a list", "[[1]]".to_owned()),
        ("an empty object", "[{}]".to_owned()),
        (
            "an own record",
            format!(r#"[{{"record_id": "r1", "thread_id": "{THREAD}"}}]"#),
        ),
        (
            "ids of both kinds",
            format!("[{}]", record(r#", "record_id": "r1""#)),
        ),
        (
            "an id that is a number",
            r#"[{"interruption_id": 7}]"#.to_owned(),
        ),
    ]);
    found
}

fn script(first: &str, second: &str) -> String {
    format!(r#"{{"{FIRST}": {{{first}}}, "{SECOND}": {{{second}}}}}"#)
}

/// Every answer to each point's ordinary question, on and watched, and every odd question answered plainly.
///
/// The points share a home as long as both capabilities stand in it as they stood at first.
fn points(homes: &Homes, out: &mut String) {
    // A resident may answer at no other point but the tick.
    let shared = |point: &str| point != "resident";
    let all: Vec<&str> = HOOKS.iter().map(|(point, _)| *point).collect();
    let all: Vec<&str> = all.into_iter().filter(|point| shared(point)).collect();
    let everywhere = |spec: Option<&str>| {
        let hooks = |spec: &str| {
            let hooks: Vec<String> = HOOKS
                .iter()
                .map(|(_, hook)| format!("{hook:?}: {spec}"))
                .collect();
            hooks.join(", ")
        };
        script(&spec.map(hooks).unwrap_or_default(), &hooks(r#""DEFER""#))
    };
    for state in [ArmingState::Armed, ArmingState::Shadow] {
        let mut found: Vec<Vec<(String, String)>> = HOOKS.iter().map(|_| Vec::new()).collect();
        let none = [("no such hook".to_owned(), None)];
        let specs = answers().into_iter().map(|(name, spec)| (name, Some(spec)));
        for (name, spec) in none.into_iter().chain(specs) {
            let script = everywhere(spec.as_deref());
            let mut kept: Option<World> = None;
            for ((point, _), found) in HOOKS.iter().zip(&mut found) {
                let args = &questions(point)[0].1;
                let steps = [(*point, args.as_str()), (*point, args.as_str())];
                if !shared(point) {
                    let mut world = homes.world(&[point], &script, state);
                    found.push((name.clone(), world.told(&steps)));
                    continue;
                }
                let mut world = kept
                    .take()
                    .unwrap_or_else(|| homes.world(&all, &script, state));
                found.push((name.clone(), world.told(&steps)));
                kept = world.fresh(state).then_some(world);
            }
        }
        for ((point, _), found) in HOOKS.iter().zip(found) {
            let asked = questions(point)[0].0;
            grouped(out, &format!("{point} {}: {asked}", state.as_str()), found);
        }
    }
    for (point, _) in HOOKS {
        for (answer, spec) in [
            ("hold", r#"{"word": "hold"}"#),
            ("admit", r#"{"word": "admit"}"#),
            ("send_now", r#"{"word": "send_now"}"#),
            ("client_id", r#"{"word": "client_id"}"#),
            ("silent", r#"{"word": "silent"}"#),
            ("to_session", r#"{"word": "to_session"}"#),
            ("restart", r#"{"word": "restart"}"#),
            ("words", r#"{"value": "Please go on."}"#),
            ("channel", r#"{"channel": {}}"#),
            ("route", r#"{"route": {}}"#),
            ("start", r#"{"start": {}}"#),
            ("2", r#"{"value": 2}"#),
        ] {
            odd(homes, out, point, answer, &everywhere(Some(spec)));
        }
    }
}

/// The odd questions, where the plain one takes `answer`.
fn odd(homes: &Homes, out: &mut String, point: &str, answer: &str, script: &str) {
    let asked = questions(point);
    let mut kept: Option<World> = None;
    let mut ask = |args: &str| {
        let mut world = kept
            .take()
            .unwrap_or_else(|| homes.world(&[point], script, ArmingState::Armed));
        let line = world.told(&[(point, args)]);
        kept = world.fresh(ArmingState::Armed).then_some(world);
        line
    };
    let plain = ask(&asked[0].1);
    if asked.len() < 2 || !plain.contains("journal acted") {
        return;
    }
    let mut found = vec![(asked[0].0.to_owned(), plain)];
    found.extend(
        asked[1..]
            .iter()
            .map(|(name, args)| ((*name).to_owned(), ask(args))),
    );
    grouped(out, &format!("{point} answered {answer}"), found);
}

/// A failure taken up and then gone on with: what the rule, the shape and the sample are made of.
fn taken_up(homes: &Homes, out: &mut String) {
    let gate = format!(r#"["known_failure", {}, {{}}]"#, record(""));
    let (fails, id) = (
        format!("[{}]", failure("")),
        format!(r#"["{}"]"#, "a".repeat(64)),
    );
    let steps: &[Step<'_>] = &[
        ("admission", &fails),
        ("admitted", &id),
        ("gates", &gate),
        ("admitted", &id),
        ("gates", &gate),
    ];
    let run = |first: &str| {
        let second = r#""admission": "DEFER", "gate": "DEFER""#;
        let points = &["admission", "gates"];
        let mut world = homes.world(points, &script(first, second), ArmingState::Armed);
        world.told(steps)
    };
    let found = few()
        .map(|(name, spec)| {
            let line = run(&format!(r#""admission": {spec}, "gate": {spec}"#));
            (name, line)
        })
        .collect();
    grouped(out, "taken up and gone on with", found);
    let mixed = [
        (
            "a text, then the word",
            r#"{"value": "admit"}"#,
            r#"{"word": "admit"}"#,
        ),
        (
            "the word, then a text",
            r#"{"word": "admit"}"#,
            r#"{"value": "admit"}"#,
        ),
        (
            "another word",
            r#"{"word": "admit"}"#,
            r#"{"word": "capacity"}"#,
        ),
        ("held", r#"{"word": "admit"}"#, r#"{"word": "hold"}"#),
        (
            "a verified reset",
            r#"{"word": "admit"}"#,
            r#"{"word": "verified_reset"}"#,
        ),
    ]
    .map(|(name, up, gate)| {
        let line = run(&format!(r#""admission": {up}, "gate": {gate}"#));
        (name.to_owned(), line)
    });
    grouped(
        out,
        "taken up with one answer, gone on with another",
        mixed.into(),
    );
    for hook in ["rule_for", "taken"] {
        let found = few()
            .chain([
                ("a sample".into(), r#"{"value": {"code": "woke", "sample": "s"}}"#.into()),
                ("an odd sample".into(), r#"{"value": {"code": 3, "sample": [1]}}"#.into()),
                (
                    "told the point".into(),
                    r#"{"by": 0, "cases": {"gates": {"value": {"code": "g"}}}}"#.into(),
                ),
                (
                    "told the answer".into(),
                    r#"{"by": 1, "cases": {"admit": {"value": {"code": "a"}}}}"#.into(),
                ),
                (
                    "told the gate".into(),
                    r#"{"by": 2, "cases": {"known_failure": {"value": {"code": "k"}}}}"#.into(),
                ),
            ])
            .map(|(name, spec)| {
                let line = run(&format!(
                    r#""admission": {{"word": "admit"}}, "gate": {{"word": "admit"}}, "{hook}": {spec}"#
                ));
                (name, line)
            })
            .collect();
        grouped(out, &format!("{hook} answers"), found);
    }
}

/// A hook, the points it hangs on, what they answer, what they answer in vain, where the capability stands, and the
/// questions put.
type Optional<'a> = (
    &'a str,
    &'a [&'a str],
    &'a str,
    &'a str,
    ArmingState,
    &'a [Step<'a>],
);

/// The hooks a code may lack, each answering everything there is.
fn optional(homes: &Homes, out: &mut String) {
    let plain = format!("[{}]", record(""));
    let due = format!("[{}, 1.0]", record(""));
    let cases: &[Optional<'_>] = &[
        (
            "carries",
            &["unloaded", "sender"],
            r#""unloaded": {"word": "to_session"}, "sender": {"channel": {}}"#,
            r#""unloaded": "DEFER", "sender": "DEFER""#,
            ArmingState::Armed,
            &[("unloaded", &plain), ("sender", &plain)],
        ),
        (
            "not_taken",
            &["schedule"],
            r#""schedule": {"word": "early"}"#,
            r#""schedule": {"word": "send_now"}"#,
            ArmingState::Armed,
            &[("schedule", &due)],
        ),
        (
            "holds",
            &["records", "tick"],
            r#""records": {"value": [{"record_id": "r1"}]}"#,
            r#""records": "DEFER""#,
            ArmingState::Armed,
            &[("records", "[]")],
        ),
        (
            "watched_due",
            &["records", "tick"],
            r#""records": "DEFER""#,
            r#""records": "DEFER""#,
            ArmingState::Shadow,
            &[("records", "[]")],
        ),
        (
            "acted_when_told",
            &["start_route"],
            r#""start_route": {"start": {}}"#,
            r#""start_route": "DEFER""#,
            ArmingState::Armed,
            &[("start_route", r#"[{"argv": []}]"#)],
        ),
    ];
    for (hook, points, first, second, state, steps) in cases {
        let mut specs: Vec<_> = few().collect();
        specs.push(("told".into(), r#"{"call": true}"#.into()));
        for warning in ["split", "unmeasured"] {
            specs.push((
                format!("warning {warning}"),
                format!(r#"{{"value": "{warning}"}}"#),
            ));
        }
        let mut found = vec![(
            "no such hook".to_owned(),
            homes
                .world(points, &script(first, second), *state)
                .told(steps),
        )];
        found.extend(specs.into_iter().map(|(name, spec)| {
            let script = script(&format!(r#"{first}, "{hook}": {spec}"#), second);
            (name, homes.world(points, &script, *state).told(steps))
        }));
        grouped(out, &format!("{hook} answers"), found);
    }
}

/// A conversation that spent its day: only a reset vouched for by the word itself, never by a text, still goes on.
fn spent(homes: &Homes, out: &mut String) {
    let mut found = Vec::new();
    for (name, spec) in few() {
        let script = script(
            &format!(r#""gate": {spec}, "sender": {{"channel": {{}}}}"#),
            "",
        );
        let mut world = homes.world(&["gates", "sender"], &script, ArmingState::Armed);
        let database = world.home.0.join("config/advanced/advanced.sqlite");
        let database = rusqlite::Connection::open(database).unwrap();
        for _ in 0..2 {
            database
                .execute(
                    "INSERT INTO spend (at, capability, thread_id) VALUES (?, ?, ?)",
                    (NOW - 5000.0, FIRST, THREAD),
                )
                .unwrap();
        }
        drop(database);
        let gate = format!(r#"["consent", {}, {{}}]"#, record(""));
        let sender = format!("[{}]", record(""));
        found.push((name, world.told(&[("gates", &gate), ("sender", &sender)])));
    }
    grouped(out, "a conversation that spent its day", found);
}

#[test]
fn each_odd_question_and_answer_keeps_its_meaning() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |told| {
        if told.payload().downcast_ref::<&str>() != Some(&scripted::PANIC) {
            hook(told);
        }
    }));
    let homes = Homes::new();
    let mut out = String::new();
    points(&homes, &mut out);
    taken_up(&homes, &mut out);
    optional(&homes, &mut out);
    spent(&homes, &mut out);
    let kept = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/plug_answers.txt");
    if std::env::var_os("CAR_WRITE_PLUG_ANSWERS").is_some() {
        std::fs::write(&kept, &out).unwrap();
    }
    let kept = std::fs::read_to_string(&kept).unwrap().replace('\r', "");
    for (at, (kept, now)) in kept.lines().zip(out.lines()).enumerate() {
        assert_eq!(kept, now, "line {}", at + 1);
    }
    assert_eq!(kept.lines().count(), out.lines().count());
}
