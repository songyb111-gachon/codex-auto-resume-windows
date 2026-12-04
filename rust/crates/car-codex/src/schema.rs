//! NU11 (NU11-13-DESIGN 1.2): the engine's own generated protocol schema - what Codex says it offers - judged, and asked.
//!
//! The pure judging moved here from the advanced edition's automatic check (`autocheck.rs`, seat S7.2c) unchanged,
//! byte for byte, so core's second send route and the advanced edition's automatic check read a schema with one code
//! (`diffs_advcodex_autocheck.py` holds that check's answers equal to the tag's). What is new is [`queue_add_verdict`] (the
//! `protocol_queue_add_method` check: `thread/queue/add` with threadId and input, and `thread/queue/delete`) and
//! [`ask_schema`]: `codex app-server generate-json-schema --experimental --out <dir>` (once more without
//! `--experimental` where that form is refused) on an EMPTY scratch Codex home made under the temporary folder - never the
//! person's home - removed after, console-less through car-platform's starter, with the C10 environment and options
//! (`Backend::argv`, `Backend::environment`), 60 s, the file read up to 16 MiB.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use car_machine::compat::{LoadsError, loads};
use car_machine::json::{Map, Str, Value};
use car_machine::pytext::is_space;
use car_machine::pyval::{self, Py};
use car_platform::spawn::{Spawn, Stream, SystemStarter};

use crate::transport::{Backend, FAIL, PASS, UNAVAILABLE};

/// The file `generate-json-schema` writes into its `--out` folder.
pub const SCHEMA_FILE: &str = "codex_app_server_protocol.schemas.json";
/// The schema's command, its folder appended.
pub const SCHEMA_ARGUMENTS: [&str; 4] = [
    "app-server",
    "generate-json-schema",
    "--experimental",
    "--out",
];
/// The largest schema file read.
pub const SCHEMA_BYTES: u64 = 16 * 1024 * 1024;
/// How long one schema request is given, both of its forms together (seconds).
pub const CHILD_SECONDS: f64 = 60.0;
/// A document is Codex's whole schema only where its ClientRequest names these and at least this many methods.
pub const SANE_METHODS: [&str; 3] = ["initialize", "thread/resume", "turn/start"];
pub const SANE_COUNT: usize = 50;
/// What the second route needs of the schema: the add, with these params, and the delete A7 rests on.
pub const QUEUE_ADD: &str = "thread/queue/add";
pub const QUEUE_DELETE: &str = "thread/queue/delete";
pub const QUEUE_ADD_PARAMS: [&str; 2] = ["threadId", "input"];

// ------------------------------------------------------------------------------------------- judging a schema (pure)

/// `for item in value or ()`: the items Python iterates - a list's items, a str's characters, a dict's keys - or the
/// TypeError a truthy number raises.
fn items(value: Option<&Value>) -> Py<Vec<Value>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if !pyval::truthy(value) {
        return Ok(Vec::new());
    }
    match value {
        Value::Array(items) => Ok(items.clone()),
        Value::Str(text) => Ok(text
            .code_points()
            .map(|point| Value::Str(Str::from_code_points([point]).unwrap_or_default()))
            .collect()),
        Value::Object(map) => Ok(map.keys().map(|key| Value::Str(key.clone())).collect()),
        _ => Err("TypeError"),
    }
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map.get(key),
        _ => None,
    }
}

fn is_dict(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Object(_)))
}

/// `_definition(document, name)`.
pub fn definition<'a>(document: &'a Value, name: &[u8]) -> Option<&'a Value> {
    let table = get(document, "definitions")?;
    let Value::Object(map) = table else {
        return None;
    };
    let lookup = |map: &'a Map| {
        map.iter()
            .find(|(key, _)| key.as_bytes() == name)
            .map(|(_, value)| value)
    };
    let mut found = lookup(map);
    if !is_dict(found) {
        found = match map.get("v2") {
            Some(Value::Object(nested)) => lookup(nested),
            _ => None,
        };
    }
    found.filter(|value| matches!(value, Value::Object(_)))
}

/// `_reference(document, schema)`: `schema` followed through a `$ref` to what it names.
pub fn reference<'a>(document: &'a Value, schema: Option<&'a Value>) -> Option<&'a Value> {
    let target = schema.and_then(|schema| get(schema, "$ref"));
    match target {
        Some(Value::Str(target)) => {
            let bytes = target.as_bytes();
            let tail = match bytes.iter().rposition(|b| *b == b'/') {
                Some(at) => &bytes[at + 1..],
                None => bytes,
            };
            definition(document, tail)
        }
        _ => schema.filter(|schema| matches!(schema, Value::Object(_))),
    }
}

/// `_properties(document, schema, depth)`: the field names `schema` has, through `$ref` and its alternatives; none where
/// it describes no object at all.
pub fn properties(
    document: &Value,
    schema: Option<&Value>,
    depth: usize,
) -> Py<Option<Vec<Vec<u8>>>> {
    let Some(schema) = reference(document, schema) else {
        return Ok(None);
    };
    if depth > 6 {
        return Ok(None);
    }
    let mut found: Option<Vec<Vec<u8>>> = match get(schema, "properties") {
        Some(Value::Object(map)) => Some(map.keys().map(|key| key.as_bytes().to_vec()).collect()),
        _ => None,
    };
    for keyword in ["anyOf", "oneOf", "allOf"] {
        for item in items(get(schema, keyword))? {
            if let Some(inner) = properties(document, Some(&item), depth + 1)? {
                let held = found.get_or_insert_with(Vec::new);
                for name in inner {
                    if !held.contains(&name) {
                        held.push(name);
                    }
                }
            }
        }
    }
    Ok(found)
}

/// `_variants(schema, depth)`: the words `schema`'s value may be.
pub fn variants(schema: Option<&Value>, depth: usize, words: &mut Vec<Vec<u8>>) -> Py<()> {
    let Some(schema @ Value::Object(_)) = schema else {
        return Ok(());
    };
    if depth > 6 {
        return Ok(());
    }
    let add = |word: &Value, words: &mut Vec<Vec<u8>>| {
        if let Value::Str(word) = word
            && !words.iter().any(|seen| seen == word.as_bytes())
        {
            words.push(word.as_bytes().to_vec());
        }
    };
    for word in items(get(schema, "enum"))? {
        add(&word, words);
    }
    if let Some(constant @ Value::Str(_)) = get(schema, "const") {
        add(constant, words);
    }
    for keyword in ["oneOf", "anyOf"] {
        for item in items(get(schema, keyword))? {
            variants(Some(&item), depth + 1, words)?;
            if let Some(properties @ Value::Object(_)) = get(&item, "properties") {
                variants(get(properties, "type"), depth + 1, words)?;
                if let Some(Value::Array(required)) = get(&item, "required")
                    && let [one @ Value::Str(_)] = required.as_slice()
                {
                    add(one, words);
                }
            }
        }
    }
    Ok(())
}

/// `_offered(document, name)`: `{method: its params' schema, or None}` of the union `name`, in the order first named.
pub fn offered(document: &Value, name: &str) -> Py<Vec<(Vec<u8>, Value)>> {
    let union = definition(document, name.as_bytes());
    let mut found: Vec<(Vec<u8>, Value)> = Vec::new();
    for item in items(union.and_then(|union| get(union, "oneOf")))? {
        let Some(properties @ Value::Object(_)) = get(&item, "properties") else {
            continue;
        };
        let Some(Value::Object(method)) = get(properties, "method") else {
            continue;
        };
        if let Some(Value::Array(words)) = method.get("enum") {
            for word in words {
                if let Value::Str(word) = word {
                    let params = get(properties, "params").cloned().unwrap_or(Value::Null);
                    match found.iter_mut().find(|(seen, _)| seen == word.as_bytes()) {
                        Some(slot) => slot.1 = params,
                        None => found.push((word.as_bytes().to_vec(), params)),
                    }
                }
            }
        }
    }
    Ok(found)
}

/// `str.splitlines()`: Python's line boundaries.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let boundary = matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if boundary {
            lines.push(&text[start..at]);
            let mut end = at + c.len_utf8();
            if c == '\r'
                && let Some((_, '\n')) = chars.peek()
            {
                chars.next();
                end += 1;
            }
            start = end;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// `feature_words(text, name)`: the words after `name` on the line of `codex features list` that begins with it, or none.
pub fn feature_words(text: &str, name: &str) -> Option<Vec<String>> {
    for line in split_lines(text) {
        let replaced = line.replace('|', " ");
        let words: Vec<&str> = replaced
            .split(is_space)
            .filter(|word| !word.is_empty())
            .collect();
        if words.first() == Some(&name) {
            return Some(words[1..].iter().map(|word| (*word).to_owned()).collect());
        }
    }
    None
}

/// What one row of asks found: every name there, some gone, or a shape that could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    Pass,
    Fail,
    Unknown,
}

/// What a row asks of a schema (the automatic check's `Row` without its reach).
#[derive(Clone, Copy, Debug, Default)]
pub struct Asks<'a> {
    /// Methods ClientRequest offers.
    pub methods: &'a [&'a str],
    /// (method, a field of that method's own params).
    pub params: &'a [(&'a str, &'a str)],
    /// Methods ServerRequest may ask of a client.
    pub requests: &'a [&'a str],
    /// (a named type, one of its fields).
    pub fields: &'a [(&'a str, &'a str)],
    /// (a named type, a word it may be).
    pub words: &'a [(&'a str, &'a str)],
    /// A name `features list` lists.
    pub feature: Option<&'a str>,
}

/// `judge_row(row, document, client, server, features)`: (the verdict, the names of this row that are gone).
pub fn judge_asks(
    row: &Asks<'_>,
    document: &Value,
    client: &[(Vec<u8>, Value)],
    server: &[(Vec<u8>, Value)],
    features: Option<&str>,
) -> Py<(Judged, Vec<String>)> {
    let lookup = |table: &'_ [(Vec<u8>, Value)], name: &str| {
        table
            .iter()
            .find(|(seen, _)| seen == name.as_bytes())
            .map(|(_, params)| params.clone())
    };
    let mut gone: Vec<String> = Vec::new();
    let mut unknown = false;
    gone.extend(
        row.methods
            .iter()
            .filter(|method| lookup(client, method).is_none())
            .map(|method| (*method).to_owned()),
    );
    for (method, field) in row.params {
        let Some(params) = lookup(client, method) else {
            continue;
        };
        match properties(document, Some(&params), 0)? {
            None => unknown = true,
            Some(fields) if !fields.iter().any(|name| name == field.as_bytes()) => {
                gone.push(format!("{method}.{field}"));
            }
            Some(_) => {}
        }
    }
    gone.extend(
        row.requests
            .iter()
            .filter(|method| lookup(server, method).is_none())
            .map(|method| (*method).to_owned()),
    );
    for (name, field) in row.fields {
        match properties(document, definition(document, name.as_bytes()), 0)? {
            None => unknown = true,
            Some(fields) if !fields.iter().any(|each| each == field.as_bytes()) => {
                gone.push(format!("{name}.{field}"));
            }
            Some(_) => {}
        }
    }
    for (name, word) in row.words {
        match definition(document, name.as_bytes()) {
            None => unknown = true,
            Some(schema) => {
                let mut words = Vec::new();
                variants(Some(schema), 0, &mut words)?;
                if !words.iter().any(|each| each == word.as_bytes()) {
                    gone.push(format!("{name}.{word}"));
                }
            }
        }
    }
    if let Some(feature) = row.feature {
        match features {
            None => unknown = true,
            Some(text) if feature_words(text, feature).is_none() => gone.push(feature.to_owned()),
            Some(_) => {}
        }
    }
    Ok(if !gone.is_empty() {
        (Judged::Fail, gone)
    } else if unknown {
        (Judged::Unknown, Vec::new())
    } else {
        (Judged::Pass, Vec::new())
    })
}

/// Whether ClientRequest's methods are Codex's whole list (`judge`'s sanity check).
pub fn whole(client: &[(Vec<u8>, Value)]) -> bool {
    let named = |method: &str| client.iter().any(|(seen, _)| seen == method.as_bytes());
    client.len() >= SANE_COUNT && SANE_METHODS.iter().all(|method| named(method))
}

/// `_schema_of(folder)`: the schema file the engine wrote, as a dict, or none. A nesting past the interpreter's reach
/// raises (RecursionError), as the reference's `json.loads` does.
pub fn schema_of(folder: &Path) -> Py<Option<Value>> {
    let path = folder.join(SCHEMA_FILE);
    let Ok(found) = std::fs::symlink_metadata(&path) else {
        return Ok(None);
    };
    if !found.file_type().is_file() || found.len() > SCHEMA_BYTES {
        return Ok(None);
    }
    let Ok(raw) = car_machine::pyfile::read(&path) else {
        return Ok(None);
    };
    let Ok(text) = std::str::from_utf8(&raw) else {
        return Ok(None);
    };
    match loads(text) {
        Ok(value @ Value::Object(_)) => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(LoadsError::Recursion) => Err("RecursionError"),
        Err(_) => Ok(None),
    }
}

/// The `protocol_queue_add_method` check of a schema read whole (pure): PASS where ClientRequest offers
/// `thread/queue/add` with `threadId` and `input` (`clientUserMessageId` is sent and may be required; it is not asked)
/// and offers `thread/queue/delete`; FAIL where the document is Codex's whole schema and one is missing; UNAVAILABLE
/// where it is not Codex's whole schema or a shape could not be read.
pub fn queue_add_verdict(document: &Value) -> &'static str {
    let judged = (|| -> Py<&'static str> {
        let client = offered(document, "ClientRequest")?;
        if !whole(&client) {
            return Ok(UNAVAILABLE);
        }
        let params: Vec<(&str, &str)> = QUEUE_ADD_PARAMS
            .iter()
            .map(|field| (QUEUE_ADD, *field))
            .collect();
        let asks = Asks {
            methods: &[QUEUE_ADD, QUEUE_DELETE],
            params: &params,
            ..Asks::default()
        };
        Ok(match judge_asks(&asks, document, &client, &[], None)?.0 {
            Judged::Pass => PASS,
            Judged::Fail => FAIL,
            Judged::Unknown => UNAVAILABLE,
        })
    })();
    judged.unwrap_or(UNAVAILABLE)
}

/// `tempfile.mkdtemp(prefix=prefix)`: a new folder in the temporary folder Python's `gettempdir` names (TMPDIR, TEMP,
/// TMP, in that order).
pub fn mkdtemp(prefix: &str) -> std::io::Result<PathBuf> {
    let root = ["TMPDIR", "TEMP", "TMP"]
        .iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty() && Path::new(value).is_dir())
        .map_or_else(std::env::temp_dir, PathBuf::from);
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let name = format!("{prefix}{:x}{:x}{count:x}", std::process::id(), stamp);
        let path = root.join(name);
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

/// How one schema child ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ran {
    /// It ended with exit 0.
    Done,
    /// It ended on its own with another exit: that form is refused, and the other may be asked.
    Refused,
    /// It could not be started, could not be watched, or was ended when the request's time ran out.
    Lost,
}

/// One schema child, console-less, nothing read of its output, ended at `until` if it is still running then.
fn ran(
    argv: Vec<String>,
    cwd: &Path,
    env: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    until: Instant,
) -> Ran {
    let spawn = Spawn::new(argv).with_env(env).with_cwd(cwd).with_streams(
        Stream::Null,
        Stream::Null,
        Stream::Null,
    );
    let Ok(mut child) = SystemStarter.start_listed_guarded(&spawn, cfg!(test)) else {
        return Ran::Lost;
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.code() == Some(0) => return Ran::Done,
            Ok(Some(_)) => return Ran::Refused,
            Ok(None) => {}
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Ran::Lost;
            }
        }
        if Instant::now() >= until {
            let _ = child.kill(); // only our own schema child
            let _ = child.wait();
            return Ran::Lost;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The backend's environment (C10) with CODEX_HOME the scratch home.
fn scratch_environment(
    backend: &Backend,
    home: &Path,
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let mut env = backend.environment();
    let key = std::ffi::OsString::from("CODEX_HOME");
    for slot in &mut env {
        if slot.0 == key {
            slot.1 = home.as_os_str().to_owned();
        }
    }
    env
}

/// What [`ask_schema`] found, with how (for the tests and the measurement): the verdict, whether a form was taken, and
/// whether that was the `--experimental` one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub verdict: &'static str,
    pub answered: bool,
    pub experimental: bool,
}

/// `ask_schema(backend)`: the engine's schema asked on an empty scratch Codex home under the temporary folder (never
/// the backend's own home), the folder removed after; the `protocol_queue_add_method` verdict.
pub fn ask_schema(backend: &Backend) -> Asked {
    ask_schema_with(backend, |_| ()).0
}

/// [`ask_schema`], and what `read` makes of the document where one was read before the scratch folder is removed (the
/// MQR probe's finer look at the same document: which of the add's names are listed). `read` sees the document and
/// nothing else; the verdict is the same one `ask_schema` gives.
pub fn ask_schema_with<T>(backend: &Backend, read: impl FnOnce(&Value) -> T) -> (Asked, Option<T>) {
    let mut asked = Asked {
        verdict: UNAVAILABLE,
        answered: false,
        experimental: false,
    };
    let mut read = Some(read);
    let mut seen = None;
    let Ok(scratch) = mkdtemp("car-schema-") else {
        return (asked, None);
    };
    let home = scratch.join("codex-home");
    // Seat nufix2 (REVIEW-nu11 NU11R-3): one CHILD_SECONDS for the whole request (design 1.2, 1.11), both forms within
    // it; the plain form is asked only where the first ENDED refusing - one killed at the cap is UNAVAILABLE.
    let until = Instant::now() + Duration::from_secs_f64(CHILD_SECONDS);
    if std::fs::create_dir(&home).is_ok() {
        let env = scratch_environment(backend, &home);
        for (form, experimental) in [("schema", true), ("schema-again", false)] {
            let out = scratch.join(form);
            if std::fs::create_dir(&out).is_err() {
                break;
            }
            let mut argv = backend.argv();
            argv.extend(
                SCHEMA_ARGUMENTS
                    .iter()
                    .filter(|word| experimental || **word != "--experimental")
                    .map(|word| (*word).to_owned()),
            );
            argv.push(out.to_string_lossy().into_owned());
            match ran(argv, &scratch, env.clone(), until) {
                Ran::Done => {}
                Ran::Refused => continue,
                Ran::Lost => break,
            }
            asked.answered = true;
            asked.experimental = experimental;
            if let Ok(Some(document)) = schema_of(&out) {
                asked.verdict = queue_add_verdict(&document);
                if let Some(read) = read.take() {
                    seen = Some(read(&document));
                }
            }
            break;
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    (asked, seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn method(name: &str, params: Option<Value>) -> Value {
        let mut properties = Map::new();
        let mut word = Map::new();
        word.insert(Str::from("enum"), Value::Array(vec![Value::from(name)]));
        properties.insert(Str::from("method"), Value::Object(word));
        if let Some(params) = params {
            properties.insert(Str::from("params"), params);
        }
        let mut item = Map::new();
        item.insert(Str::from("properties"), Value::Object(properties));
        Value::Object(item)
    }

    fn fields(names: &[&str]) -> Value {
        let mut properties = Map::new();
        for name in names {
            properties.insert(Str::from(*name), Value::Object(Map::new()));
        }
        let mut schema = Map::new();
        schema.insert(Str::from("properties"), Value::Object(properties));
        Value::Object(schema)
    }

    fn document(add: Option<&[&str]>, delete: bool, filler: usize) -> Value {
        let mut items = vec![
            method("initialize", None),
            method("thread/resume", None),
            method("turn/start", None),
        ];
        if let Some(add) = add {
            items.push(method(QUEUE_ADD, Some(fields(add))));
        }
        if delete {
            items.push(method(QUEUE_DELETE, None));
        }
        for n in 0..filler {
            items.push(method(&format!("filler/{n}"), None));
        }
        let mut union = Map::new();
        union.insert(Str::from("oneOf"), Value::Array(items));
        let mut definitions = Map::new();
        definitions.insert(Str::from("ClientRequest"), Value::Object(union));
        let mut whole = Map::new();
        whole.insert(Str::from("definitions"), Value::Object(definitions));
        Value::Object(whole)
    }

    /// T1 (NU11-13-DESIGN 1.10): listed with its params -> PASS; the add, a param or the delete missing -> FAIL; a
    /// document that is not Codex's whole schema -> UNAVAILABLE.
    #[test]
    fn the_queue_add_check_judges_a_schema() {
        let all = ["threadId", "input", "clientUserMessageId"];
        assert_eq!(queue_add_verdict(&document(Some(&all), true, 60)), PASS);
        assert_eq!(
            queue_add_verdict(&document(Some(&["threadId", "input"]), true, 60)),
            PASS
        );
        assert_eq!(queue_add_verdict(&document(None, true, 60)), FAIL);
        assert_eq!(queue_add_verdict(&document(Some(&all), false, 60)), FAIL);
        assert_eq!(
            queue_add_verdict(&document(Some(&["threadId"]), true, 60)),
            FAIL
        );
        assert_eq!(
            queue_add_verdict(&document(Some(&all), true, 3)),
            UNAVAILABLE
        );
        assert_eq!(queue_add_verdict(&Value::Null), UNAVAILABLE);
    }
}
