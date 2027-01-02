//! A diagnostics bundle a person can read before deciding whether to share it - built here, written
//! to a file the person picks, sent nowhere, and redacted before it is written: ids become aliases valid only inside
//! the one bundle (the key is random and discarded with it), and paths, the Windows user name and e-mail addresses
//! are replaced.

use std::io::Write;
use std::path::{Path, PathBuf};

use car_machine::domain::record::{Field, Record};
use car_machine::json::{Map, Options, Str, Value, to_string};
use car_machine::lax::FaultKind;
use car_machine::pyval;
use car_machine::scalar::scalar_text;
use car_policy::classify::projects;
use car_policy::plug::{Answer, EXTRA, Surface, SurfaceFacts};
use car_policy::settings::{homefind, homes, is_custom_text};

use crate::error::{ControlError, Failure, Res, refuse};
use crate::layer::Control;

mod escapes;
mod literals;
mod mail;
mod parts;
mod paths;
mod redact;
pub use redact::Redactor;

/// The tail of each log the bundle carries.
pub const LOG_LINES: i64 = 300;
pub const FORMAT: &str = "codex-auto-resume-diagnostics/1";
pub const NOTE: &str = "Redacted: ids are aliases valid only inside this file; paths, the Windows user name and e-mail addresses are removed. The logs never held prompts or replies. errors.log holds exception messages that are not filtered - read it before sharing this file.";
const LOGS: &[&str] = &[
    "auto-resume.log",
    "errors.log",
    "launcher.log",
    "codex-start.log",
];

fn put(map: &mut Map, name: &str, value: Value) {
    map.insert(Str::from(name), value);
}

fn class_of(failure: &Failure) -> &str {
    match failure {
        Failure::Control(_) => FaultKind::Control.class(),
        Failure::Other(class) => class,
    }
}

impl Control {
    /// One record with aliases for its ids, and nothing else that could name a conversation.
    fn bundle_record(&self, record: &Record, redact: &Redactor) -> Res<Value> {
        let held = |name: &str| record.field(name).clone();
        let mut gates = Map::new();
        if matches!(record.as_ref().gate_eval(), Field::Present(text) if !text.is_empty()) {
            let decoded = car_policy::classify::gates::decode_gates(record.field("gate_eval"));
            for (name, (result, reason)) in decoded.0 {
                put(
                    &mut gates,
                    &name,
                    Value::Array(vec![Value::from(result), Value::from(reason)]),
                );
            }
        }
        let code = car_machine::domain::public::public_code(record.as_value())?;
        let reason = car_machine::domain::public::public_reason(record.as_value())?;
        let alias = |name: &str, kind: &str| Value::from(redact.alias(record.field(name), kind));
        let mut out = Map::new();
        put(&mut out, "record", alias("interruption_id", "record"));
        put(&mut out, "thread", alias("thread_id", "thread"));
        put(&mut out, "chain", alias("chain_origin_id", "record"));
        put(&mut out, "state", held("state"));
        put(&mut out, "code", Value::from(code));
        put(&mut out, "reason", reason);
        for name in [
            "category",
            "detected_at",
            "next_retry_at",
            "reset_at",
            "submitted_at",
            "first_queued_at",
            "turn_started_at",
            "outcome_at",
            "recovery_turn_status",
        ] {
            put(&mut out, name, held(name));
        }
        put(&mut out, "attempts", held("attempt_count"));
        for name in [
            "recovery_attempts",
            "no_progress_count",
            "chain_continuations",
            "budget_resets",
        ] {
            put(&mut out, name, held(name));
        }
        let read = record.as_ref();
        for (name, flag) in [
            ("cancel_requested", read.cancel_requested()),
            ("user_joined", read.user_joined()),
            ("after_user_work", read.after_user_work()),
            ("legacy", read.legacy()),
        ] {
            put(&mut out, name, Value::Bool(flag.coerced()));
        }
        put(
            &mut out,
            "hidden",
            Value::Bool(*record.field("history_hidden_at") != Value::Null),
        );
        put(
            &mut out,
            "gates",
            if gates.is_empty() {
                Value::Null
            } else {
                Value::Object(gates)
            },
        );
        Ok(Value::Object(out))
    }

    /// Whether the pieces outside the state file are where they should be.
    fn installation(&self) -> Value {
        let mut found = Map::new();
        let language = match self.get_settings() {
            Ok(values) => {
                let host = &*self.host;
                let environ = |name: &str| host.environ(name);
                let windows = || host.windows_languages();
                let chosen = values
                    .get("interface_language")
                    .cloned()
                    .unwrap_or(Value::Null);
                match &chosen {
                    Value::Null => {
                        Value::from(car_words::interface::resolve(None, &environ, &windows))
                    }
                    Value::Str(text) => match text.as_str() {
                        Some(word) => Value::from(car_words::interface::resolve(
                            Some(word),
                            &environ,
                            &windows,
                        )),
                        None => Value::Null,
                    },
                    _ => Value::from(car_words::interface::resolve(Some(""), &environ, &windows)),
                }
            }
            Err(_) => Value::Null,
        };
        put(&mut found, "language", language);
        let home = self.paths.home.clone();
        for (name, read) in [
            ("startup_entry", self.host.startup_read()),
            ("protocol_handler", self.host.protocol_value()),
        ] {
            let word = match read {
                Err(_) => "unreadable",
                Ok(None) => "absent",
                Ok(Some(value)) if value.is_empty() => "absent",
                Ok(Some(value)) => {
                    if car_platform::startup::belongs_to(&value, &home) {
                        "ours"
                    } else {
                        "another"
                    }
                }
            };
            put(&mut found, name, Value::from(word));
        }
        let identity = match self.host.notification_identity_owner(&home) {
            Ok(Some(true)) => "ours",
            Ok(Some(false)) => "another",
            Ok(None) => "absent",
            Err(_) => "unreadable",
        };
        put(&mut found, "notification_identity", Value::from(identity));
        let root = PathBuf::from(&home);
        for (name, relative) in [
            ("owner_marker", car_config::paths::OWNER_MARKER),
            ("runtime_record", "runtime.json"),
            ("mcp_manifest", "app/.mcp.json"),
            ("mcp_launcher", "app/mcp/codex-auto-resume-mcp.exe"),
            ("settings_window", "CodexAutoResumeSettings.exe"),
            ("bundled_runtime", "runtime/python.exe"),
            ("windowless_runtime", "runtime/pythonw.exe"),
        ] {
            put(&mut found, name, Value::Bool(root.join(relative).exists()));
        }
        Value::Object(found)
    }

    /// The registry's view as a reader checks it, content-free.
    pub fn bundle_compatibility(&self) -> Value {
        match self.get_settings() {
            Ok(values) => {
                let mut explicit = Map::new();
                put(
                    &mut explicit,
                    "codex_exe",
                    values.get("codex_exe").cloned().unwrap_or(Value::Null),
                );
                self.with_local(self.host.compat_view(&self.state_dir(), &explicit))
            }
            Err(failure) => {
                let mut out = Map::new();
                put(&mut out, "status", Value::from("invalid"));
                put(&mut out, "error", Value::from(class_of(&failure)));
                Value::Object(out)
            }
        }
    }

    /// The whole bundle, redacted.
    pub fn collect_bundle(&self, redact: &Redactor) -> Res<Value> {
        let mut bundle = self.bundle_header();
        put(&mut bundle, "settings", self.bundle_settings()?);
        put(&mut bundle, "status", self.bundle_status(redact));
        put(&mut bundle, "once_words", self.bundle_words());
        bundle.extend(self.bundle_state(redact));
        put(&mut bundle, "installation", self.installation());
        put(&mut bundle, "compatibility", self.bundle_compatibility());
        put(&mut bundle, "detection_check", self.bundle_check(redact));
        put(&mut bundle, "compatibility_report", self.bundle_report());
        if let Some(added) = self.bundle_extra(redact) {
            put(&mut bundle, EXTRA, added);
        }
        put(&mut bundle, "logs", self.bundle_logs(redact));
        Ok(Value::Object(bundle))
    }

    /// The bundle as one JSON file, never over another.
    pub fn write_bundle(&self, target: &Path) -> Res<PathBuf> {
        let exists = || {
            Failure::Control(ControlError::new(
                "that file already exists; choose a new name",
                "file_exists",
            ))
        };
        if target.exists() {
            return Err(exists());
        }
        let redact = Redactor::new(self);
        let bundle = self.collect_bundle(&redact)?;
        let text = to_string(&bundle, &Options::new().indent(1).ensure_ascii(false))
            .map_err(|_| Failure::of(FaultKind::InvalidValue))?;
        if let Some(parent) = target.parent()
            && !parent.as_os_str().is_empty()
        {
            // A file where a folder has to be is a name taken.
            match std::fs::create_dir_all(parent) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    return Err(exists());
                }
                Err(_) => return Err(Failure::of(FaultKind::Io)),
            }
        }
        let mut file = match self.host.create_file(target) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Err(exists()),
            Err(_) => return Err(Failure::of(FaultKind::Io)),
        };
        // A text-mode file on Windows writes each "\n" as "\r\n".
        write_crlf(&mut file, &text).map_err(|_| Failure::of(FaultKind::Io))?;
        Ok(target.to_path_buf())
    }

    /// The bridge's `diagnostics`: a `.json` name, and the bundle written there.
    pub fn diagnostics(&self, path: &Value) -> Res<Value> {
        let target = match path {
            Value::Str(text) => match text.as_str() {
                Some(plain) if plain.to_lowercase().ends_with(".json") => plain.to_owned(),
                _ => return refuse("choose a .json file to write", crate::error::FALLBACK_CODE),
            },
            _ => return refuse("choose a .json file to write", crate::error::FALLBACK_CODE),
        };
        let shown = car_platform::paths::pathlib_text(&target);
        let written = self.write_bundle(Path::new(&shown))?;
        let mut out = Map::new();
        put(
            &mut out,
            "path",
            Value::from(written.to_string_lossy().into_owned()),
        );
        Ok(Value::Object(out))
    }
}

fn write_crlf(file: &mut impl Write, text: &str) -> std::io::Result<()> {
    let mut output = std::io::BufWriter::with_capacity(8192, file);
    let mut lines = text.split('\n');
    let result = (|| {
        if let Some(first) = lines.next() {
            output.write_all(first.as_bytes())?;
        }
        for line in lines {
            output.write_all(b"\r\n")?;
            output.write_all(line.as_bytes())?;
        }
        output.flush()
    })();
    // A failed write must not be retried by BufWriter's destructor.
    let _ = output.into_parts();
    result
}

#[cfg(test)]
mod costs;
#[cfg(test)]
mod relative_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;
