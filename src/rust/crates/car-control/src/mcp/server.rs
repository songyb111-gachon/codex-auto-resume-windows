//! `mcp/server.py`: an MCP server so the product can be managed from inside Codex - the JSON-RPC loop and every
//! tool's body.
//!
//! A typed front end: every tool calls the same validated control layer the command line, the skill and the
//! settings window call. Not a second recovery engine, scheduler or database: no tool detects, schedules, reserves
//! or sends, and nothing here writes SQL. It starts nothing but what `start_watcher` asks for (the control layer's
//! own start), and the start with Codex is the entry point's (car-bin), beside the handshake.
//!
//! Transport is newline-delimited JSON-RPC on stdin/stdout, read as the reference reads its stdin on Windows:
//! UTF-8, strict, in chunks of 8192 bytes, universal newlines (`\r\n` and a lone `\r` end a line as `\n` does).
//! Nothing but protocol messages reaches the output.

use std::io::{Read, Write};

use car_machine::chars;
use car_machine::compat::{LoadsError, loads};
use car_machine::json::{Map, Str, Value};
use car_machine::scalar;
use car_policy::plug::{Answer, Surface, SurfaceFacts};
use car_policy::settings::DASHBOARD_ONLY;

use crate::bridge::{GENERIC_ERROR, encode, statistics_days};
use crate::error::{ControlError, FALLBACK_CODE, Failure};
use crate::layer::Control;

use super::tools::{
    PANEL_DISPLAY_MODES, PANEL_PREFERRED_MODE, SETTINGS_UI, object, plugged_tools, text as string,
    yes,
};

pub mod method;
use method::{Request, RpcError};
mod answer;
mod call;
use call::Call;
mod snapshot;
mod tool;

/// `PROTOCOL_VERSION`.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// `SUPPORTED_PROTOCOLS`.
pub const SUPPORTED_PROTOCOLS: &[&str] = &[PROTOCOL_VERSION, "2025-03-26", "2024-11-05"];
/// `SERVER_NAME`.
pub const SERVER_NAME: &str = "codex-auto-resume";
/// `STARTER_GRACE_SECONDS`: how long a finished server waits for its start-with-Codex launch, and never more.
pub const STARTER_GRACE_SECONDS: f64 = 3.0;

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;

/// `PATH_SETTINGS`: settings that hold a path a person chose, said only as whether one is set.
pub const PATH_SETTINGS: &[&str] = &["codex_exe"];

/// The deepest batch the reference's `_dispatch` takes before Python's RecursionError ends the loop (measured on the
/// v0.6.26 final's Python as `codex-auto-resume.exe mcp` runs it: `tests/rustdiff/diffs_mcp.py` `EdgesDiff`).
pub const BATCH_DEPTH_LIMIT: usize = 995;

/// What `serve` ended with: 0 when the input closed; 1 where the reference's loop dies with a traceback.
pub const SERVED: i32 = 0;
pub const CRASHED: i32 = 1;

const INSTRUCTIONS: &str = "Manage Codex Auto Resume, which recovers the exact Codex task an interruption stopped. Use open_settings when the user wants to see or change how it behaves. Identify a pending recovery only by the exact interruption id from list_pending; never by title, project or recency. There is no way to retry an unclassified failure or to force a send, and asking for one is not an oversight to work around.";

/// `START_WORDING`.
fn start_wording(state: Option<&str>) -> &'static str {
    match state {
        Some("running") => "The watcher is running.",
        Some("already-running") => "It was already running; nothing to do.",
        Some("exited") => {
            "The watcher was started but stopped again straight away. The logs directory in the installation says why; nothing is watching right now."
        }
        _ => {
            "Watcher launch requested, but its running state could not be confirmed. Ask for the status again in a moment."
        }
    }
}

/// `ENDS_WITH_CODEX[ends]`, for True and None.
fn ends_with_codex(ends: Option<bool>) -> &'static str {
    if ends == Some(true) {
        "It was started from inside Codex, which ends what its plugins start, so it stops when Codex closes, if not sooner. Once Codex has closed, open Codex Auto Resume from the Start menu and start it there, or turn on Run at Windows sign-in in the Dashboard so it starts with Windows."
    } else {
        "It was started from inside Codex, and Windows would not say whether Codex ends what its plugins start, so it may stop when Codex closes. If it does, open Codex Auto Resume from the Start menu and start it there, or turn on Run at Windows sign-in in the Dashboard so it starts with Windows."
    }
}

/// Tool refusals stay in the result. Protocol failures use the error envelope.
enum CallError {
    /// `ControlError`: a refused call, a tool-level failure.
    Control(ControlError),
    /// `UnknownName`: a tool or resource this server does not have.
    UnknownName(&'static str),
    /// Any other exception: an internal error whose text never goes out.
    Other,
}

impl From<Failure> for CallError {
    fn from(failure: Failure) -> CallError {
        match failure {
            Failure::Control(error) => CallError::Control(error),
            Failure::Other(_) => CallError::Other,
        }
    }
}

impl From<ControlError> for CallError {
    fn from(error: ControlError) -> CallError {
        CallError::Control(error)
    }
}

type Out<T> = Result<T, CallError>;

fn refuse<T>(message: impl Into<Str>) -> Out<T> {
    Err(CallError::Control(ControlError::new(
        message,
        FALLBACK_CODE,
    )))
}

/// Keep the fallback id alongside the encoded object, including an invalid
/// request whose id has already been replaced with null.
struct Response {
    id: Value,
    message: Value,
}

impl Response {
    fn error(id: Value, error: RpcError) -> Self {
        Self {
            message: error.into_value(id.clone()),
            id,
        }
    }

    fn answer(id: Value, answer: Out<Value>) -> Self {
        let result = match answer {
            Ok(value) => value,
            Err(CallError::Control(error)) => failure(error.message, &error.code),
            Err(CallError::UnknownName(what)) => {
                return Self::error(id, RpcError::InvalidParams(what.into()));
            }
            Err(CallError::Other) => return Self::error(id, RpcError::Internal),
        };
        let message = object([
            ("jsonrpc", string("2.0")),
            ("id", id.clone()),
            ("result", result),
        ]);
        Self { id, message }
    }
}

/// `_failure(message, code)`: a refused call - the sentence a reader gets, and the same refusal as a value.
fn failure(message: Str, code: &str) -> Value {
    object([
        ("isError", yes(true)),
        ("content", content(message)),
        ("structuredContent", object([("error_code", string(code))])),
    ])
}

/// `_no_homes(value)`: the Codex homes taken out of every settings mapping in it, and a path setting said as `<set>`.
pub fn no_homes(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, item) in map {
                let name = key.as_str();
                if name.is_some_and(|each| DASHBOARD_ONLY.contains(&each)) {
                    continue;
                }
                let kept = if name.is_some_and(|each| PATH_SETTINGS.contains(&each)) {
                    if car_machine::pyval::truthy(item) {
                        string("<set>")
                    } else {
                        Value::Null
                    }
                } else {
                    no_homes(item)
                };
                out.insert(key.clone(), kept);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(no_homes).collect()),
        other => other.clone(),
    }
}

fn content(message: Str) -> Value {
    Value::Array(vec![object([
        ("type", string("text")),
        ("text", Value::Str(message)),
    ])])
}

fn reply(summary: impl Into<Str>, data: &Value, meta: Option<Value>) -> Value {
    let mut map = Map::new();
    map.insert("content".into(), content(summary.into()));
    map.insert(Str::from("structuredContent"), no_homes(data));
    if let Some(meta) = meta {
        map.insert(Str::from("_meta"), meta);
    }
    Value::Object(map)
}

fn field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map.get(name),
        _ => None,
    }
}

fn as_text(value: &Value) -> Option<&str> {
    match value {
        Value::Str(s) => s.as_str(),
        _ => None,
    }
}

/// `"%d" % value`, as a reply's count says it.
fn count(value: Option<&Value>) -> Out<String> {
    match value {
        Some(Value::Int(int)) => Ok(int.to_string()),
        Some(Value::Bool(on)) => Ok(i64::from(*on).to_string()),
        Some(Value::Float(x)) if x.is_finite() => Ok(format!("{}", x.trunc() as i128)),
        _ => Err(CallError::Other),
    }
}

/// `str(value)` of a reply's text field.
fn text(value: Option<&Value>) -> Out<String> {
    match value {
        Some(Value::Str(text)) => Ok(text
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| String::from_utf8_lossy(text.as_bytes()).into_owned())),
        Some(_) | None => Err(CallError::Other),
    }
}

/// `s[:1].upper() + s[1:]`.
fn capitalised(sentence: &str) -> String {
    let mut characters = sentence.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// Older status values can use zero and one for the watcher flag.
fn running(value: Option<&Value>) -> Option<bool> {
    match value {
        Some(Value::Bool(on)) => Some(*on),
        Some(Value::Int(int)) => int.as_i64().filter(|n| matches!(n, 0 | 1)).map(|n| n == 1),
        Some(Value::Float(x)) if *x == 0. || *x == 1. => Some(*x == 1.),
        _ => None,
    }
}

/// One connection. Synchronous by design: the control layer is not concurrent.
pub struct Server<'a> {
    control: &'a Control,
    pub initialized: bool,
}

impl<'a> Server<'a> {
    pub fn new(control: &'a Control) -> Server<'a> {
        Server {
            control,
            initialized: false,
        }
    }

    // ------------------------------------------------------------------ transport
    /// `serve()`: answer requests until the input closes. 0, or [`CRASHED`] where the reference's loop dies.
    pub fn serve(&mut self, input: &mut dyn Read, output: &mut dyn Write) -> i32 {
        const CHUNK: usize = 8192;
        let mut pending: Vec<u8> = Vec::new();
        let mut buffer = vec![0u8; CHUNK];
        let mut text = String::new();
        // The newline decoder's `pendingcr`: a `\r` at the end of what was decoded waits for the next character.
        let mut carriage = false;
        loop {
            let read = match input.read(&mut buffer) {
                Ok(read) => read,
                Err(_) => return CRASHED,
            };
            let end = read == 0;
            pending.extend_from_slice(&buffer[..read]);
            let valid = match std::str::from_utf8(&pending) {
                Ok(all) => all.len(),
                Err(error) => {
                    if error.error_len().is_some() || end {
                        return CRASHED;
                    }
                    error.valid_up_to()
                }
            };
            let decoded = std::str::from_utf8(&pending[..valid])
                .unwrap_or_default()
                .to_owned();
            pending.drain(..valid);
            let mut piece = String::with_capacity(decoded.len() + 1);
            if carriage {
                piece.push('\r');
                carriage = false;
            }
            piece.push_str(&decoded);
            if !end && piece.ends_with('\r') {
                piece.pop();
                carriage = true;
            }
            text.push_str(&piece.replace("\r\n", "\n").replace('\r', "\n"));
            while let Some(at) = text.find('\n') {
                let line: String = text.drain(..=at).collect();
                if !self.line_done(&line, output) {
                    return CRASHED;
                }
            }
            if end {
                if !text.is_empty() {
                    let line = std::mem::take(&mut text);
                    if !self.line_done(&line, output) {
                        return CRASHED;
                    }
                }
                return SERVED;
            }
        }
    }

    /// One line: parsed, dispatched, every response written. False where the reference's loop dies.
    fn line_done(&mut self, raw: &str, output: &mut dyn Write) -> bool {
        let line = chars::strip(raw.trim_start_matches('\u{feff}'));
        if line.is_empty() {
            return true;
        }
        let message = match loads(line) {
            Ok(message) => message,
            Err(LoadsError::Recursion) => return false,
            Err(_) => return write(Response::error(Value::Null, RpcError::Parse), output),
        };
        self.dispatch(&message, 0, output)
    }

    /// `_dispatch(message)`: a batch is a list, a message an object; a notification gets nothing. Each response is
    /// written as it is made, as the reference's generator hands them out.
    fn dispatch(&mut self, message: &Value, depth: usize, output: &mut dyn Write) -> bool {
        if depth >= BATCH_DEPTH_LIMIT {
            return false;
        }
        match message {
            Value::Array(items) => {
                for item in items {
                    if !self.dispatch(item, depth + 1, output) {
                        return false;
                    }
                }
                true
            }
            Value::Object(map) => {
                let response =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.respond(map)))
                        .unwrap_or_else(|_| {
                            let id = method::request_id(map).cloned().unwrap_or(Value::Null);
                            Some(Response::error(id, RpcError::Internal))
                        });
                match response {
                    Some(response) => write(response, output),
                    None => true,
                }
            }
            _ => write(Response::error(Value::Null, RpcError::NotObject), output),
        }
    }

    // ------------------------------------------------------------------- protocol
    /// `handle(message)`: one request's response, or None for a notification.
    pub fn handle(&mut self, message: &Map) -> Option<Value> {
        self.respond(message).map(|response| response.message)
    }

    fn respond(&mut self, message: &Map) -> Option<Response> {
        let empty = object([]);
        match Request::read(message, &empty) {
            Request::Notification => None,
            Request::Invalid(id, error) => Some(Response::error(id.clone(), error)),
            Request::Ready { id, method, params } => Some(Response::answer(
                id.clone(),
                self.invoke(method, params, &empty),
            )),
        }
    }

    fn initialize(&mut self, version: &str) -> Value {
        self.initialized = true;
        object([
            ("protocolVersion", string(version)),
            (
                "capabilities",
                object([
                    ("tools", object([("listChanged", yes(false))])),
                    (
                        "resources",
                        object([("subscribe", yes(false)), ("listChanged", yes(false))]),
                    ),
                ]),
            ),
            (
                "serverInfo",
                object([
                    ("name", string(SERVER_NAME)),
                    ("version", Value::from(self.version())),
                ]),
            ),
            ("instructions", string(INSTRUCTIONS)),
        ])
    }

    /// `_version()`: `str(get_status().get("version") or "unknown")`, "unknown" for anything raised.
    fn version(&self) -> String {
        match self.control.get_status() {
            Ok(status) => match field(&status, "version") {
                Some(value) if car_machine::pyval::truthy(value) => scalar::scalar_text(value),
                _ => "unknown".to_owned(),
            },
            Err(_) => "unknown".to_owned(),
        }
    }

    fn set_language(&self, settings: &Map) {
        let host = std::sync::Arc::clone(&self.control.host);
        let environ = |name: &str| host.environ(name);
        let windows = || host.windows_languages();
        let chosen = match car_policy::settings::keys::interface_language().lookup(settings) {
            Some(Value::Str(text)) => text.as_str(),
            _ => None,
        };
        car_words::l10n::set_preference(chosen, &environ, &windows);
    }

    fn read_resource(&self) -> Out<Value> {
        let settings = self.control.get_settings()?;
        self.set_language(&settings);
        let host = std::sync::Arc::clone(&self.control.host);
        let day = super::panel::day_look_at(&*host, host.now());
        let page = super::panel::settings_page(
            &*host,
            &super::panel::Page {
                day,
                ..Default::default()
            },
        )
        .map_err(|_| CallError::Other)?;
        Ok(object([(
            "contents",
            Value::Array(vec![object([
                ("uri", string(SETTINGS_UI)),
                ("mimeType", string("text/html+skybridge")),
                ("text", Value::from(page)),
                (
                    "_meta",
                    object([(
                        "openai/ui",
                        object([
                            (
                                "availableDisplayModes",
                                super::tools::texts(PANEL_DISPLAY_MODES),
                            ),
                            ("preferredDisplayMode", string(PANEL_PREFERRED_MODE)),
                        ]),
                    )]),
                ),
            ])]),
        )]))
    }

    // ---------------------------------------------------------------------- tools
    /// `_plugged_tools()`: the edition's plug's tools after core's; none in the standard edition.
    fn plugged(&self) -> Out<Vec<Value>> {
        let plug = self.control.plug();
        if plug.is_null() {
            return Ok(Vec::new());
        }
        let facts = object([("request", string("tools"))]);
        Ok(
            match plug.surface_question(SurfaceFacts::new(Surface::Mcp, &facts)) {
                Answer::Is(added) => plugged_tools(added.into_map().get("tools")),
                _ => plugged_tools(None),
            },
        )
    }

    /// `_plugged_call(name, arguments)`: a call to one of the plug's own tools, answered by the plug alone.
    fn plugged_call(&self, name: &str, arguments: &Value) -> Out<Value> {
        let facts = object([
            ("request", string("call")),
            ("tool", string(name)),
            ("arguments", arguments.clone()),
        ]);
        let asked = SurfaceFacts::new(Surface::Mcp, &facts);
        if let Answer::Is(answer) = self.control.plug().surface_question(asked) {
            let answer = Value::from(answer);
            let refused = field(&answer, "refused");
            if let Some(Value::Str(refused)) = refused
                && !chars::strip(&String::from_utf8_lossy(refused.as_bytes())).is_empty()
            {
                let points = refused.code_points().take(300);
                return refuse(Str::from_code_points(points).unwrap_or_default());
            }
            if let (Some(Value::Str(summary)), Some(data @ Value::Object(_))) =
                (field(&answer, "summary"), field(&answer, "data"))
            {
                let points = summary.code_points().take(500);
                return Ok(reply(
                    Str::from_code_points(points).unwrap_or_default(),
                    data,
                    None,
                ));
            }
        }
        refuse(GENERIC_ERROR)
    }

    /// `_status()`: the shared status, with the Compatibility Registry's summary under `watcher`.
    fn status(&self) -> Out<Value> {
        self.status_from(self.control.observe()?)
    }

    fn status_from(&self, facts: crate::status::Observed) -> Out<Value> {
        let mut status = self.control.render_status(facts)?;
        let empty = Map::new();
        let settings = match field(&status, "settings") {
            Some(Value::Object(map)) => map,
            _ => &empty,
        };
        let host = std::sync::Arc::clone(&self.control.host);
        let view = host.compat_view(&self.control.state_dir(), settings);
        let mut summary = super::seam::mcp_view(&view).ok();
        // The summary says what this computer's own recoveries on this exact Codex came to, beside the registry's.
        if let Some(Value::Object(map)) = summary.as_mut() {
            map.insert(
                Str::from("local"),
                self.control.worked_here(&view).to_value(),
            );
        }
        if let Value::Object(fields) = &mut status
            && let (Some(Value::Object(watcher)), Some(summary)) =
                (fields.get_mut("watcher"), summary)
        {
            watcher.insert(Str::from("compatibility"), summary);
        }
        Ok(status)
    }
}

/// `_write(payload)`: one response as one line - the response, else the internal error for its id, else that error
/// with a null id. False where nothing could be written (the reference's loop dies).
fn write(response: Response, output: &mut dyn Write) -> bool {
    let Response {
        id,
        message: payload,
    } = response;
    let failed = RpcError::Internal.into_value(id);
    let line = match encode(&[payload, failed, RpcError::Internal.into_value(Value::Null)]) {
        Ok(line) => line,
        Err(_) => return false,
    };
    output
        .write_all(format!("{line}\n").as_bytes())
        .and_then(|_| output.flush())
        .is_ok()
}
