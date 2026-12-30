//! The app's layout: one look's counts, the line the log says of it, and the file kept between two runs.
use super::*;
use car_codex::layout::{Watch, read, snapshot};

#[path = "../support/desktop.rs"]
mod desktop;
use desktop::{Stand, main_path, row};

const ENGINE: &str =
    "C:\\Users\\ExampleUser\\AppData\\Local\\OpenAI\\Codex\\bin\\0a1b2c\\codex.exe";

fn layouts() -> Vec<(&'static str, Vec<Value>)> {
    let app = main_path("26.1218.6710.0");
    let main = row(10, 1, &app, 100, true);
    let helper = row(11, 10, &app, 105, true);
    let beside = |more: &[Value]| {
        let mut rows = vec![main.clone()];
        rows.extend_from_slice(more);
        rows
    };
    vec![
        ("closed", vec![]),
        ("starting", beside(&[])),
        ("single", beside(&[row(20, 10, ENGINE, 200, false)])),
        (
            "two",
            beside(&[
                row(20, 10, ENGINE, 200, false),
                row(21, 10, ENGINE, 210, false),
            ]),
        ),
        (
            "helper",
            beside(&[helper.clone(), row(20, 11, ENGINE, 200, false)]),
        ),
        (
            "elsewhere",
            beside(&[
                row(20, 10, ENGINE, 200, false),
                row(30, 1, ENGINE, 300, false),
            ]),
        ),
        ("alone", vec![row(30, 1, ENGINE, 300, false)]),
        ("mains", vec![main.clone(), row(12, 1, &app, 101, true)]),
        (
            "renamed",
            vec![row(
                10,
                1,
                &main_path("26..").replace("ChatGPT", "Codex"),
                100,
                true,
            )],
        ),
    ]
}

fn seen(text: &str) -> Option<Map> {
    (text != "none").then(|| object(text))
}

#[test]
fn a_look_at_the_app_is_counted_said_and_kept_as_it_was() {
    let mut lines = Vec::new();
    let layouts = layouts();
    let facts = [
        "none",
        "{}",
        r#"{"server_holds":true}"#,
        r#"{"server_holds":false,"database_holders":2}"#,
        r#"{"database_holders":0}"#,
    ];
    for (name, rows) in &layouts {
        let stand = Stand::new(rows.clone(), &[]);
        for fact in facts {
            let found = snapshot(&stand, Some(rows), Some(ENGINE), seen(fact).as_ref());
            lines.push(format!("{name} {fact} {}", show(&found)));
        }
    }
    let (_, single) = &layouts[2];
    let stand = Stand::new(single.clone(), &[]);
    lines.push(format!(
        "no rows {}",
        show(&snapshot(&stand, None, None, None))
    ));
    for (at, who) in [(0, "main"), (1, "engine")] {
        for key in ["pid", "parent", "path", "created", "family"] {
            for (name, value) in odd() {
                let mut rows = single.clone();
                let base = rows[at].clone().into_object().unwrap();
                rows[at] = Value::Object(with(&base, key, &value));
                lines.push(format!(
                    "{who} {key}={name} {}",
                    show(&snapshot(&stand, Some(&rows), Some(ENGINE), None))
                ));
            }
        }
    }

    // What a run kept is read back closed: only versions, counts and flags.
    let folder =
        std::env::temp_dir().join(format!("car-odd-answers-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let file = folder.join("config").join("codex-layout.json");
    let path = file.to_string_lossy().into_owned();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let good = object(
        r#"{"code_version":"0.6.29","engine_version":"codex-cli 0.171.0","app_version":"26.1","layout":{"mains":1,"helpers":0,"renamed_main":false,"app_version":"26.1","engines_under_main":1,"engines_under_helper":0,"engines_elsewhere":0,"engine_in_package":true,"paired":true,"shape":"single_child","database_holders":1}}"#,
    );
    let mut whole = object(
        r#"{"format":1,"catalogued":true,"updated_from":"0.6.28","unpaired_after_update":false}"#,
    );
    for (key, value) in &good {
        whole.insert(key.clone(), value.clone());
    }
    whole.insert("last_good".into(), Value::Object(good.clone()));
    let put = |value: &Value| std::fs::write(&file, show(value)).unwrap();
    let kept = || read(&path).map_or("none".to_owned(), |value| show(&value));
    put(&Value::Object(whole.clone()));
    lines.push(format!("kept {}", kept()));
    for key in whole.keys().filter_map(Str::as_str) {
        for (name, value) in odd() {
            put(&Value::Object(with(&whole, key, &value)));
            lines.push(format!("kept {key}={name} {}", kept()));
        }
    }
    let inner = good["layout"].clone().into_object().unwrap();
    for key in inner.keys().filter_map(Str::as_str) {
        for (name, value) in odd() {
            let mut row = whole.clone();
            row.insert("layout".into(), Value::Object(with(&inner, key, &value)));
            put(&Value::Object(row));
            let found = read(&path).unwrap().into_object().unwrap();
            lines.push(format!(
                "kept layout {key}={name} {}",
                show(&found["layout"])
            ));
        }
    }
    for bytes in [
        &b""[..],
        b"{",
        b"[]",
        b"\xff",
        b"\xef\xbb\xbf{\"format\":1}",
    ] {
        std::fs::write(&file, bytes).unwrap();
        lines.push(format!("kept {bytes:?} {}", kept()));
    }

    // The looks of three runs one after another, from a file kept and from none.
    for before in [None, Some(&whole)] {
        let _ = std::fs::remove_file(&file);
        if let Some(before) = before {
            put(&Value::Object(before.clone()));
        }
        for (run, version) in ["0.6.29", "0.6.30", "not a version"]
            .into_iter()
            .enumerate()
        {
            let said = Arc::new(Mutex::new(Vec::<String>::new()));
            let clock = Arc::new(Mutex::new(0.0));
            let (log, time) = (Arc::clone(&said), Arc::clone(&clock));
            let mut watch = Watch::new(
                &path,
                &Value::from(version),
                Box::new(move |line: &str| log.lock().unwrap().push(line.to_owned())),
                Box::new(move || *time.lock().unwrap()),
                7,
            );
            let mut held = None;
            for (step, (at, fact, wait)) in [
                (1, 0, 1.0),
                (1, 0, 650.0),
                (1, 0, 10.0),
                (2, 0, 5.0),
                (2, 2, 5.0),
                (2, 3, 5.0),
                (9, 0, 5.0),
                (7, 0, 5.0),
                (8, 1, 5.0),
                (5, 0, 5.0),
                (0, 0, 5.0),
                (4, 2, 5.0),
            ]
            .into_iter()
            .enumerate()
            {
                *clock.lock().unwrap() += wait;
                // A look that made nothing new is handed over again as it was.
                if let Some((_, rows)) = layouts.get(at) {
                    let stand = Stand::new(rows.clone(), &[]);
                    held = Some(Arc::new(snapshot(
                        &stand,
                        Some(rows),
                        Some(ENGINE),
                        seen(facts[fact]).as_ref(),
                    )));
                }
                let engine = if step % 2 == 0 {
                    Value::from("codex-cli 0.171.0")
                } else {
                    Value::Null
                };
                let stamp = Value::from(i64::try_from(step / 4).unwrap());
                let answered = watch
                    .look(held.as_ref(), &stamp, &engine)
                    .unwrap()
                    .is_some();
                let log = std::mem::take(&mut *said.lock().unwrap());
                lines.push(format!(
                    "run {run} look {step} {answered} {log:?} {}",
                    std::fs::read_to_string(&file).unwrap_or_default()
                ));
            }
            assert!(
                watch
                    .look(None, &Value::Null, &Value::Null)
                    .unwrap()
                    .is_none()
            );
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    held("layout", &lines);
}
