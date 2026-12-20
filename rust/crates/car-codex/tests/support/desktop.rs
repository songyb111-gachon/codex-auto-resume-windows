//! A synthetic Windows process list, resource owners and scratch databases for desktop pairing tests.

use std::path::PathBuf;
use std::sync::Mutex;

use car_codex::errors::{Error, Result};
use car_codex::pairing;
use car_codex::system::{System, object};
use car_machine::domain::ids::codex_app_family;
use car_machine::json::Value;

const NATIVE: &str = "C:\\Program Files";

pub fn main_path(version: &str) -> String {
    format!("{NATIVE}\\WindowsApps\\OpenAI.Codex_{version}_x64__2p2nqsd0c76g0\\app\\ChatGPT.exe")
}

pub struct Stand {
    pub rows: Vec<Value>,
    pub holders: Mutex<Vec<i64>>,
    pub locks: Mutex<Vec<(i64, i64)>>,
    pub signed_engines: Vec<String>,
}

impl Stand {
    pub fn new(rows: Vec<Value>, holders: &[i64]) -> Stand {
        pairing::reset();
        Stand {
            rows,
            holders: Mutex::new(holders.to_vec()),
            locks: Mutex::default(),
            signed_engines: Vec::new(),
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
    fn resource_users(&self, paths: &[String]) -> Result<Vec<Value>> {
        if let [path] = paths
            && path.ends_with(".lock")
        {
            return Ok(self
                .locks
                .lock()
                .unwrap()
                .iter()
                .map(|&(pid, created)| {
                    object(vec![
                        ("pid", Value::from(pid)),
                        ("created", Value::from(created)),
                    ])
                })
                .collect());
        }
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
    fn signer(&self, path: &str) -> std::result::Result<String, Option<&'static str>> {
        if self.signed_engines.iter().any(|known| known == path) {
            return Ok(pairing::OPENAI_SIGNER.to_owned());
        }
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

pub fn row(pid: i64, parent: i64, path: &str, created: i64, family: bool) -> Value {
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
pub fn home() -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("car-desktop-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    for name in ["state_5.sqlite", "queue_1.sqlite", "state_4.sqlite"] {
        std::fs::write(root.join(name), b"").unwrap();
    }
    root
}
