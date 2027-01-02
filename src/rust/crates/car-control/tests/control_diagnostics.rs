//! The diagnostics report as a person gets it - the file the Dashboard writes - over logs, records and settings that
//! hold private text in every shape, and over parts that cannot be read. Recorded before the parts had types of their
//! own (tests/data/control_diagnostics*.txt).

mod answers;
mod twin_common;

use answers::{Answers, key, open, record, state_file, thread};
use car_control::host::Raised;
use car_machine::json::{Map, Str, Value};
use car_policy::plug::{Answer, Guarded, Hook, Plug, Surface, SurfaceFacts, SurfaceFields};

/// Text no report may hold, whatever wrote it.
const PRIVATE: &[&str] = &[
    "Acme",
    "ExampleUser",
    "exampleuser",
    "secret",
    "example.org",
    "Neil",
    "sharename",
];

/// Lines as programs write them. `|` is a line's end here.
const LINES: &[&str] = &[
    r"open C:\Users\ExampleUser\Acme\plan.txt failed",
    r#"cannot open "D:\Acme Files\secret notes.txt": denied"#,
    r"'D:\Team's Files\O'Neil\Acme.txt' failed",
    r"\\server\sharename\Acme\x",
    r"\\?\UNC\server\sharename\Acme: failed",
    r"\Device\HarddiskVolume3\Acme\x.txt",
    "/home/exampleuser/Acme/x",
    "/mnt/c/Acme/secret.txt: no such file",
    r"%USERPROFILE%\Acme\x $env:APPDATA\Acme\y ${HOME}/Acme $(pwd)/Acme",
    r"..\..\Acme\secret ~/Acme/x ~exampleuser/x",
    r"file:///C:/Acme/secret.txt?x=C%3A%5CAcme%5Csecret",
    "%2Fhome%2Fexampleuser%2FAcme next",
    r"Clients\Acme\plan Clients/Acme/plan 3/5 thread/queue/add thread/Acme/add",
    r"open Clients/Acme files/secret plan.txt failed",
    r"HKCU\Software\Example\Key failed\nretry",
    "https://exampleuser:secret@host.test/a?b=1 https://host.test/ok",
    r#"{"a":"C:\\Users\\ExampleUser\\Acme","b":"\u0041cme@example.org","c":"{\"d\":\"C:\\\\Acme\"}"}"#,
    r#"{"\u0061@example.org":"x","to":"@example"}"#,
    "mail=first.last+tag@mail.example.org, \"quoted name\"@example.org",
    "a%40example.org \u{ac1c}\u{c778}@example.org x@[ipv6:fe80::1] x@y",
    "a@xn--example.org plain@host a@b.c",
    "account=EXAMPLEUSER ExampleUserPC",
    "0a1b2c3d-0001-7000-8000-000000000001 0A1B2C3D-0001-7000-8000-000000000001",
    "0000000000000000000000000000000000000000000000000000000000000001 abcdef012345",
    "\u{0}\u{1f}\t control characters stay where they are",
    "ends in a path C:",
    r"C:\",
    "",
];

/// The whole file, line by line, and none of the private text in it.
fn report(answers: &mut Answers, made: &twin_common::Made, name: &str) {
    let target = made.folder.join(format!("{name}.json"));
    let argument = car_machine::json::to_string(
        &Value::Object(Map::from([(
            Str::from("path"),
            Value::from(target.to_string_lossy().into_owned()),
        )])),
        &car_machine::json::Options::wire(),
    )
    .unwrap();
    answers.head(name);
    answers.ask(&made.control, "diagnostics", &argument);
    // The same name again is refused.
    answers.ask(&made.control, "diagnostics", &argument);
    match std::fs::read(&target) {
        Ok(bytes) => {
            let text = String::from_utf8(bytes).unwrap();
            assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
            for private in PRIVATE {
                assert!(!text.contains(private), "{name} holds {private}");
            }
            answers.say(&text.replace("\r\n", "\n"));
        }
        Err(error) => answers.say(&format!("no file: {:?}", error.kind())),
    }
}

fn seeded(name: &str) -> twin_common::Made {
    let made = twin_common::made(name);
    *made.host.random.lock().unwrap() = Some(7);
    *made.host.environment.lock().unwrap() = vec![("USERNAME".into(), " ExampleUser ".into())];
    record(&made, 1, &[("queue_id", "NULL")]);
    record(
        &made,
        2,
        &[
            ("state", "'recovered'"),
            ("submitted_at", "1789999001.0"),
            ("recovery_turn_id", "'0a1b2c3d-0004-7000-8000-000000000002'"),
            ("outcome_at", "1789999003.0"),
            ("gate_eval", "'{\"consent\":[\"PASS\",\"\"]}'"),
            ("user_joined", "1"),
            ("history_hidden_at", "1789999004.0"),
        ],
    );
    record(
        &made,
        3,
        &[("gate_eval", "'{bad'"), ("cancel_requested", "1")],
    );
    record(
        &made,
        4,
        &[("gate_eval", "'{}'"), ("last_error", "'odd words'")],
    );
    record(&made, 5, &[("gate_eval", "'[]'"), ("legacy", "1")]);
    made
}

fn logs(made: &twin_common::Made, name: &str, text: &[u8]) {
    let folder = std::path::PathBuf::from(&made.control.paths.logs_dir);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(name), text).unwrap();
}

#[test]
fn private_text_in_a_log_stays_hidden_in_the_written_report() {
    let made = seeded("diagnostics-logs");
    let mut answers = Answers::new(&made);
    let all = LINES.join("\n");
    logs(&made, "errors.log", all.as_bytes());
    logs(
        &made,
        "auto-resume.log",
        all.replace('\n', "\r\n").as_bytes(),
    );
    logs(&made, "launcher.log", b"");
    let long: Vec<String> = (0..305).map(|n| format!("line {n}")).collect();
    logs(&made, "codex-start.log", long.join("\n").as_bytes());
    report(&mut answers, &made, "whole");
    logs(&made, "errors.log", b"\xff\xfe damaged C:\\Acme\\x\nsecond");
    report(&mut answers, &made, "damaged");
    // Without the name no log is in it.
    made.host.environment.lock().unwrap().clear();
    logs(&made, "auto-resume.log", b"nothing");
    report(&mut answers, &made, "nameless");
    answers.held(
        "control_diagnostics_logs",
        include_str!("data/control_diagnostics_logs.txt"),
    );
}

#[test]
fn settings_that_name_somebody_are_counted_or_marked() {
    let made = seeded("diagnostics-settings");
    let mut answers = Answers::new(&made);
    let project = "a".repeat(64);
    for (at, settings) in [
        "{}".to_owned(),
        "{".into(),
        "[]".into(),
        "{\"codex_exe\":\"C:\\\\Acme\\\\codex.exe\",\"custom_message\":\"for Acme\"}".into(),
        "{\"codex_exe\":\"\",\"custom_message\":\"\",\"custom_message_usage\":null}".into(),
        "{\"codex_exe\":5,\"custom_message\":[1]}".into(),
        format!("{{\"project_keys_always\":\"{project}\",\"project_keys_never\":\"\"}}"),
        "{\"project_keys_always\":\"Acme\",\"project_keys_never\":7}".into(),
        "{\"codex_homes\":[{\"path\":\"C:\\\\Acme\\\\home\",\"alias\":\"Acme\"}]}".into(),
        "{\"codex_homes\":{\"path\":\"C:\\\\Acme\"},\"home_suggestions_dismissed\":[\"C:\\\\Acme\"]}".into(),
        "{\"codex_homes\":null,\"interface_language\":\"ko\"}".into(),
        "{\"interface_language\":\"nobody\"}".into(),
        "{\"interface_language\":4}".into(),
        format!("{{\"custom_message_by_thread\":{{\"{}\":\"for Acme\"}}}}", thread(1)),
    ]
    .into_iter()
    .enumerate()
    {
        std::fs::write(made.control.settings_path(), &settings).unwrap();
        answers.say(&settings.replace("Acme", "...."));
        report(&mut answers, &made, &format!("settings-{at}"));
    }
    std::fs::remove_file(made.control.settings_path()).unwrap();
    std::fs::create_dir(made.control.settings_path()).unwrap();
    report(&mut answers, &made, "settings-folder");
    answers.held(
        "control_diagnostics_settings",
        include_str!("data/control_diagnostics_settings.txt"),
    );
}

struct Extra(Value);

impl Plug for Extra {
    fn surface_question(&self, q: SurfaceFacts<'_>) -> Hook<SurfaceFields> {
        Ok(match q.name {
            Surface::Diagnostics => {
                SurfaceFields::checked(&self.0).map_or(Answer::Defer, Answer::Is)
            }
            _ => Answer::Defer,
        })
    }
}

#[test]
fn a_part_that_fails_says_so_in_its_own_place() {
    let mut answers: Option<Answers> = None;
    for (name, damage) in [
        ("whole", ""),
        (
            "a reset as text",
            "UPDATE interruptions SET reset_at='C:\\Acme' WHERE rowid=2",
        ),
        (
            "a state nobody knows",
            "UPDATE interruptions SET state='odd' WHERE rowid=2",
        ),
        (
            "events with nobody",
            "UPDATE events SET interruption_id=NULL",
        ),
        (
            "events in numbers",
            "UPDATE events SET interruption_id=5, reason=6",
        ),
        ("no events", "DROP TABLE events"),
        ("no settings row", "DELETE FROM settings"),
        ("a newer state", "PRAGMA user_version=99"),
        ("not a database", "file"),
        (
            "an older watcher",
            "PRAGMA user_version=4; PRAGMA application_id=0",
        ),
    ] {
        let made = seeded(&format!("diagnostics-parts-{}", name.replace(' ', "-")));
        if damage == "file" {
            std::fs::write(
                state_file(&made),
                b"never a database, whatever its name says",
            )
            .unwrap();
        } else if !damage.is_empty() {
            open(&made).execute_batch(damage).unwrap();
        }
        if name == "an older watcher" {
            made.host.installing.lock().unwrap().extend([true; 40]);
        }
        *made.host.check.lock().unwrap() = match name {
            "whole" => Some(Ok(Value::from("checked"))),
            "no events" => Some(Err(Raised::new("OSError", r"C:\Acme"))),
            "no settings row" => Some(Err(Raised::new("SomethingElse", "secret"))),
            _ => None,
        };
        let mut found = Answers::new(&made);
        report(&mut found, &made, &name.replace(' ', "-"));
        match &mut answers {
            Some(all) => all.append(found),
            None => answers = Some(found),
        }
    }
    answers.unwrap().held(
        "control_diagnostics_parts",
        include_str!("data/control_diagnostics_parts.txt"),
    );
}

#[test]
fn an_editions_own_fields_and_an_odd_target_read_as_before() {
    let made = twin_common::made_with(
        "diagnostics-extra",
        Guarded::new(Box::new(Extra(
            car_machine::json::from_str(
                r#"{"C:\\Acme\\a":1,"C:\\Acme\\b":[true,null,1.5,"open C:\\Acme"],"open a/b":{"mail":"x@example.org"},"plain":"stays"}"#,
            )
            .unwrap(),
        ))),
    );
    *made.host.random.lock().unwrap() = Some(9);
    *made.host.environment.lock().unwrap() = vec![("USERNAME".into(), "Li".into())];
    record(&made, 1, &[]);
    *made.host.view.lock().unwrap() =
        car_machine::json::from_str(r#"{"status":"ok","engine":{"version":"codex-cli 0.153.4"}}"#)
            .unwrap();
    let mut answers = Answers::new(&made);
    for target in [
        "null",
        "5",
        "\"\"",
        "\"report.txt\"",
        "\"\\ud800.json\"",
        "[\"a.json\"]",
    ] {
        answers.ask(
            &made.control,
            "diagnostics",
            &format!("{{\"path\":{target}}}"),
        );
    }
    answers.ask(&made.control, "diagnostics", "{}");
    report(&mut answers, &made, "extra");
    let folder = made.folder.to_string_lossy().replace('\\', "\\\\");
    std::fs::write(made.folder.join("taken"), "a file").unwrap();
    std::fs::create_dir(made.folder.join("folder.json")).unwrap();
    for target in [
        "new\\\\deeper\\\\REPORT.JSON",
        "taken\\\\x.json",
        "folder.json",
        "b?d.json",
    ] {
        answers.ask(
            &made.control,
            "diagnostics",
            &format!("{{\"path\":\"{folder}\\\\{target}\"}}"),
        );
    }
    assert!(made.folder.join("new/deeper/REPORT.JSON").is_file());
    answers.ask(
        &made.control,
        "timeline",
        &format!("{{\"interruption_id\":\"{}\"}}", key(1)),
    );
    answers.held(
        "control_diagnostics_extra",
        include_str!("data/control_diagnostics_extra.txt"),
    );
}
