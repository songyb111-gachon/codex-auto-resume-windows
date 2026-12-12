//! Decision 15 item 1 (seat dec15): "why a second Codex server starts", re-checked on the Rust port.
//!
//! The cause, measured on 2026-10-04 (Codex app 26.930): the app runs a second process of the same engine file beside
//! its `app-server`, an `exec-server --remote ...` for cloud environments, and from 26.1117 (#67) the app-server itself
//! runs under one of the app's own helpers, a grandchild of the main. The exec-server holds none of Codex's databases.
//! v0.6.12 paired with the one Restart Manager names as the holder of the home's newest state/queue database, and failed
//! closed (`desktop_server_missing_or_ambiguous`, waited as `app_server_unmatched`) where none can be told apart.
//!
//! The same layouts on car-codex's `desktop_pair`, with a stand-in process list, holders and identities and a scratch
//! Codex home: never this PC's processes. One test, its cases in turn: the pairing's module state is one per process.

use std::path::PathBuf;
use std::sync::Mutex;

use car_codex::errors::{Error, Result};
use car_codex::pairing;
use car_codex::system::{System, object};
use car_machine::domain::ids::codex_app_family;
use car_machine::json::{Map, Value};

const NATIVE: &str = "C:\\Program Files";
const ENGINE: &str =
    "C:\\Users\\ExampleUser\\AppData\\Local\\OpenAI\\Codex\\bin\\0a1b2c\\codex.exe";

fn main_path(version: &str) -> String {
    format!("{NATIVE}\\WindowsApps\\OpenAI.Codex_{version}_x64__2p2nqsd0c76g0\\app\\ChatGPT.exe")
}

struct Stand {
    rows: Vec<Value>,
    holders: Mutex<Vec<i64>>,
}

impl Stand {
    fn new(rows: Vec<Value>, holders: &[i64]) -> Stand {
        pairing::reset();
        Stand {
            rows,
            holders: Mutex::new(holders.to_vec()),
        }
    }

    fn created(&self, pid: i64) -> Option<(String, i64)> {
        self.rows.iter().find_map(|row| match row {
            Value::Object(map) if map.get("pid") == Some(&Value::from(pid)) => {
                let path = match map.get("path") {
                    Some(Value::Str(text)) => text.as_str()?.to_owned(),
                    _ => return None,
                };
                let created = match map.get("created") {
                    Some(Value::Int(at)) => at.as_i64()?,
                    _ => return None,
                };
                Some((path, created))
            }
            _ => None,
        })
    }
}

impl System for Stand {
    fn env(&self, name: &str) -> Option<String> {
        name.eq_ignore_ascii_case("ProgramW6432")
            .then(|| NATIVE.to_owned())
    }
    fn processes_named(&self, _names: &[&str], _families: &[&str]) -> Result<Vec<Value>> {
        Ok(self.rows.clone())
    }
    fn resource_users(&self, _paths: &[String]) -> Result<Vec<Value>> {
        Ok(self
            .holders
            .lock()
            .unwrap()
            .iter()
            .filter_map(|pid| self.created(*pid).map(|(_, created)| (*pid, created)))
            .map(|(pid, created)| {
                object(vec![
                    ("pid", Value::from(pid)),
                    ("created", Value::from(created)),
                ])
            })
            .collect())
    }
    fn process_identity(&self, pid: &Value) -> Result<Value> {
        let Value::Int(pid) = pid else {
            return Err(Error::Os);
        };
        let pid = pid.as_i64().ok_or(Error::Os)?;
        let (path, created) = self.created(pid).ok_or(Error::Os)?;
        Ok(object(vec![
            ("pid", Value::from(pid)),
            ("path", Value::from(path.to_lowercase().as_str())),
            ("created", Value::from(created)),
        ]))
    }
    fn signer(&self, _path: &str) -> std::result::Result<String, Option<&'static str>> {
        Err(None)
    }
    fn own_pid(&self) -> i64 {
        4242
    }
    fn monotonic(&self) -> f64 {
        1000.0
    }
    fn resolve(&self, text: &str) -> Option<String> {
        Some(text.to_owned())
    }
    fn restart_manager_available(&self) -> bool {
        true
    }
    fn package_roots(&self, _family: &str) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
}

fn row(pid: i64, parent: i64, path: &str, created: i64, family: bool) -> Value {
    object(vec![
        ("pid", Value::from(pid)),
        ("parent", Value::from(parent)),
        ("path", Value::from(path)),
        ("created", Value::from(created)),
        (
            "family",
            if family {
                Value::from(codex_app_family().as_str())
            } else {
                Value::Null
            },
        ),
    ])
}

/// A Codex home of its own, with the newest state and queue databases the holders are asked about.
fn home() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "car-v0627-dec15-second-server-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for name in ["state_5.sqlite", "queue_1.sqlite", "state_4.sqlite"] {
        std::fs::write(root.join(name), b"").unwrap();
    }
    root
}

fn pair(stand: &Stand, home: &str) -> std::result::Result<(i64, Map), String> {
    let mut seen = Map::new();
    match pairing::desktop_pair(
        stand,
        &stand.rows,
        ENGINE,
        Some(home),
        false,
        Some(&mut seen),
    ) {
        Ok(Value::Object(paired)) => match paired.get("server") {
            Some(Value::Object(server)) => match server.get("pid") {
                Some(Value::Int(pid)) => Ok((pid.as_i64().unwrap(), seen)),
                other => Err(format!("server pid {other:?}")),
            },
            other => Err(format!("server {other:?}")),
        },
        Ok(other) => Err(format!("not a pairing: {other:?}")),
        Err(Error::Adapter(code)) => Err(code.to_owned()),
        Err(other) => Err(format!("{other:?}")),
    }
}

#[test]
fn the_second_server_is_the_cloud_exec_server_and_the_pairing_takes_the_database_holder() {
    let scratch = home();
    let home = scratch.to_string_lossy().into_owned();
    let v930 = main_path("26.930.2377.0");
    let v1117 = main_path("26.1117.4957.0");

    // Codex 26.930: the main runs app-server (20) and exec-server (21), the same engine file; 20 holds the databases.
    let layout = vec![
        row(10, 1, &v930, 100, true),
        row(20, 10, ENGINE, 200, false),
        row(21, 10, ENGINE, 210, false),
    ];
    let stand = Stand::new(layout.clone(), &[20]);
    let (server, seen) = pair(&stand, &home).expect("paired with the holder");
    assert_eq!(server, 20, "the app-server, which holds Codex's databases");
    assert_eq!(seen.get("server_holds"), Some(&Value::Bool(true)));

    // The exec-server started first and the app-server second: still the holder, never the first one listed.
    let stand = Stand::new(
        vec![
            row(10, 1, &v930, 100, true),
            row(21, 10, ENGINE, 150, false),
            row(20, 10, ENGINE, 200, false),
        ],
        &[20],
    );
    assert_eq!(pair(&stand, &home).map(|(pid, _)| pid), Ok(20));

    // None of the two can be told apart - no holder, or both holding: fail closed, nothing paired.
    for holders in [&[][..], &[20, 21][..]] {
        let stand = Stand::new(layout.clone(), holders);
        assert_eq!(
            pair(&stand, &home).map(|(pid, _)| pid),
            Err("desktop_server_missing_or_ambiguous".to_owned()),
            "holders {holders:?}"
        );
    }

    // Codex 26.1117 (#67): the app-server runs under one of the app's helpers, the exec-server under the main.
    let stand = Stand::new(
        vec![
            row(10, 1, &v1117, 100, true),
            row(11, 10, &v1117, 110, true),
            row(20, 11, ENGINE, 200, false),
            row(21, 10, ENGINE, 210, false),
        ],
        &[20],
    );
    assert_eq!(
        pair(&stand, &home).map(|(pid, _)| pid),
        Ok(20),
        "the grandchild that holds the databases"
    );

    let _ = std::fs::remove_dir_all(&scratch);
}
