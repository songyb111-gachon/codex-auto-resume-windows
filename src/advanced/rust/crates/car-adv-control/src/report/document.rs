//! The compatibility report as a file (`report/document.py`): `records.py`'s body, in the envelope codex-compat-reporter
//! writes around it, held to the project's rules before anyone reads it - and, beside it, the part of core's
//! `ownreport/document.py` the advanced report imports (the body's self-check `check_parts`, the bytes a report is,
//! the closed refusals, the shapes of a time, a version and a Windows build).
//!
//! The format is the maintainer's own (`codex-auto-resume-compat-evidence/1`), and the keys come in the order the
//! reporter writes them (its `build`), so the two programs write the same file of the same records but for who wrote
//! it: `recorded_by` and `reporter` name this product, its version as the tool's. `check` is the self-check every
//! document passes before it is shown, saved or sent: exactly the format's keys at every level, every string a time,
//! a version, one of the product's closed words or one of the envelope's own fixed values, at most 500 records and at
//! most 1 MB as written. What a person can change - the login, or a report too big to send - is a refusal with a
//! closed code; anything else would be a fault of this code, and is an error.
//!
//! SEAT S7.3c. The core half is car-control's `ownreport::document`, imported (Integration 8 folded the two copies):
//! `check_parts`, the shapes, `encode`, `Fault`; what only the Dashboard's own report uses (`assemble` of every
//! version, `written`) stays there, and what only the advanced one uses (the envelope) is here. The product's
//! version and the Windows build this process runs on are the [`Facts`] seam (`config.version()`,
//! `sys.getwindowsversion()`).

use car_machine::json::{Map, Str, Value};
use car_machine::pyval;

use super::evidence;
pub use car_control::ownreport::document::{Checked, Fault, encode};
use car_control::ownreport::document::{
    VERDICTS, at, check_parts, error, keys, moment, product_version, windows_shape,
};

pub const FORMAT: &str = "codex-auto-resume-compat-evidence/1";
pub const TOOL: &str = "codex-auto-resume";
pub const EDITION: &str = "advanced";
/// The repository a report is sent to.
pub const REPOSITORY: &str = "songyb111-gachon/codex-auto-resume-windows";
pub const RECORDED_BY: &str =
    "Codex Auto Resume %s (advanced edition), on a contributor's Windows machine";
pub const NOTE: &str = "Content-free: counts, states and times from this machine's own records, with no conversation text, identifiers or paths, counted only towards the Reported grade beside the version and never towards a version's tier.";
/// The reporter's own sentence (`ownreport.document.RULE`), word for word.
pub const RULE: &str = "a record counts for this version only when the product's engine reports before and after it - or the version installed now - name this version and no other";
/// The receiving side's limit (`scripts/build/community_report.py`).
pub const MAX_BYTES: usize = 1_000_000;
pub const TOO_MANY_RECORDS: &str = "too_many_records";
pub const TOO_LARGE: &str = "too_large";
pub const LOGIN_INVALID: &str = "login_invalid";
pub const LOGIN_RESERVED: &str = "login_reserved";
pub const LOGIN_OWNER: &str = "login_owner";

const TOP_KEYS: &[&str] = &[
    "format",
    "codex_version",
    "verdict",
    "recorded_at",
    "recorded_by",
    "reporter",
    "attribution",
    "local_checks",
    "records",
    "capabilities",
    "note",
];
const REPORTER_KEYS: &[&str] = &[
    "github_login",
    "tool",
    "tool_version",
    "product_version",
    "windows",
];
const ATTRIBUTION_KEYS: &[&str] = &["rule", "window", "basis"];

/// What the report asks of the process it runs in: the product's version (`config.version()`) and the Windows build
/// (`document.windows_version()`: `sys.getwindowsversion()`, never `platform`).
pub trait Facts {
    fn product_version(&self) -> String;
    fn windows_version(&self) -> Option<String>;
}

/// `RESERVED`: the names Windows keeps for devices, which no folder can have.
fn reserved(name: &str) -> bool {
    matches!(name, "con" | "prn" | "aux" | "nul")
        || (name.len() == 4
            && (name.starts_with("com") || name.starts_with("lpt"))
            && name.as_bytes()[3].is_ascii_digit())
}

/// `LOGIN`: `\A[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}\Z` - a GitHub login, by GitHub's own rule.
pub fn login_shape(text: &str) -> bool {
    let bytes = text.as_bytes();
    if !text.is_ascii() || bytes.is_empty() || bytes.len() > 39 {
        return false;
    }
    let alnum = |byte: u8| byte.is_ascii_alphanumeric();
    if !alnum(bytes[0]) {
        return false;
    }
    bytes.iter().enumerate().skip(1).all(|(at, byte)| {
        alnum(*byte) || (*byte == b'-' && bytes.get(at + 1).is_some_and(|next| alnum(*next)))
    })
}

/// `check_login(login)`: `login` as a report may be filed under, or the refusal's code.
pub fn check_login(login: &Value) -> Result<String, Fault> {
    login_text(login).map(str::to_owned)
}

fn login_text(login: &Value) -> Checked<&str> {
    let Some(text) = pyval::text(login).filter(|text| login_shape(text)) else {
        return Err(Fault::Refused(LOGIN_INVALID));
    };
    // `login.casefold()`: ASCII letters, digits and hyphens only here.
    let folded = text.to_ascii_lowercase();
    if reserved(&folded) {
        return Err(Fault::Refused(LOGIN_RESERVED));
    }
    if folded
        == REPOSITORY
            .split('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    {
        return Err(Fault::Refused(LOGIN_OWNER));
    }
    Ok(text)
}

/// `RECORDED_BY % version`.
pub fn recorded_by(version: &str) -> String {
    RECORDED_BY.replace("%s", version)
}

fn put(map: &mut Map, name: &str, value: Value) {
    map.insert(Str::from(name), value);
}

/// `assemble(body, login, product_version=..., windows=..., now=...)`: the whole report for `body` (`records.read`'s),
/// filed under `login`, checked (`check`). `product_version` and `windows` are `None` for "ask the process" (`facts`),
/// as the tag's `None` is.
pub fn assemble(
    body: &Value,
    login: &Value,
    product_version: Option<&str>,
    windows: Option<&str>,
    now: f64,
    facts: &dyn Facts,
) -> Checked<Value> {
    assemble_within(body, login, product_version, windows, now, facts, MAX_BYTES)
}

/// `assemble` with the size limit handed in. TEST SEAM (seat proxy5e): the product uses [`MAX_BYTES`]; the advanced
/// proxy hands the value a test has patched on the reference's `document.MAX_BYTES` (read there at each check).
pub fn assemble_within(
    body: &Value,
    login: &Value,
    product_version: Option<&str>,
    windows: Option<&str>,
    now: f64,
    facts: &dyn Facts,
    max_bytes: usize,
) -> Checked<Value> {
    prepare(
        || {
            [
                at(body, "codex_version").clone(),
                at(body, "verdict").clone(),
                at(body, "local_checks").clone(),
                at(body, "records").clone(),
                at(body, "capabilities").clone(),
            ]
        },
        login,
        product_version,
        windows,
        now,
        facts,
        max_bytes,
    )
    .map(|made| made.document)
}

pub(super) struct Prepared {
    pub(super) document: Value,
    pub(super) raw: String,
}

pub(super) fn prepare_report(
    found: &super::records::VersionEvidence,
    login: &Value,
    product_version: Option<&str>,
    windows: Option<&str>,
    now: f64,
    facts: &dyn Facts,
) -> Checked<Prepared> {
    prepare(
        || {
            let [checks, records, capabilities] = found.report.sections();
            [
                found.version.as_str().into(),
                found.report.verdict().into(),
                checks,
                records,
                capabilities,
            ]
        },
        login,
        product_version,
        windows,
        now,
        facts,
        MAX_BYTES,
    )
}

fn prepare(
    sections: impl FnOnce() -> [Value; 5],
    login: &Value,
    product: Option<&str>,
    windows: Option<&str>,
    now: f64,
    facts: &dyn Facts,
    max_bytes: usize,
) -> Checked<Prepared> {
    let login = login_text(login)?;
    let version;
    let product = match product {
        Some(product) => product,
        None => {
            version = facts.product_version();
            &version
        }
    };
    let build;
    let windows = match windows {
        Some(windows) => Some(windows),
        None => {
            build = facts.windows_version();
            build.as_deref()
        }
    };
    let recorded = evidence::iso(now).map_err(Fault::Error)?;
    let mut reporter = Map::new();
    put(&mut reporter, "github_login", login.into());
    put(&mut reporter, "tool", TOOL.into());
    put(&mut reporter, "tool_version", product.into());
    put(&mut reporter, "product_version", product.into());
    put(
        &mut reporter,
        "windows",
        windows.map_or(Value::Null, Into::into),
    );
    let mut attribution = Map::new();
    put(&mut attribution, "rule", RULE.into());
    put(&mut attribution, "window", Value::Null);
    put(&mut attribution, "basis", Value::Null);
    let [version, verdict, checks, records, capabilities] = sections();
    let mut document = Map::new();
    put(&mut document, "format", FORMAT.into());
    put(&mut document, "codex_version", version);
    put(&mut document, "verdict", verdict);
    put(&mut document, "recorded_at", recorded.into());
    put(&mut document, "recorded_by", recorded_by(product).into());
    put(&mut document, "reporter", Value::Object(reporter));
    put(&mut document, "attribution", Value::Object(attribution));
    put(&mut document, "local_checks", checks);
    put(&mut document, "records", records);
    put(&mut document, "capabilities", capabilities);
    put(&mut document, "note", NOTE.into());
    let document = Value::Object(document);
    let raw = check_within(&document, max_bytes)?;
    Ok(Prepared { document, raw })
}

/// `check(document)`: the document's bytes (ASCII text), once it is the format exactly and nothing in it can be
/// anything but a time, a version, a count or a closed word; the refusal when it is more than the project takes, the
/// error when it is anything else.
pub fn check(document: &Value) -> Checked<String> {
    check_within(document, MAX_BYTES)
}

/// `check` with the size limit handed in (test seam, as [`assemble_within`]).
pub fn check_within(document: &Value, max_bytes: usize) -> Checked<String> {
    keys(document, TOP_KEYS)?;
    if !pyval::is(at(document, "format"), FORMAT)
        || !pyval::text(at(document, "verdict")).is_some_and(|verdict| VERDICTS.contains(&verdict))
    {
        return error();
    }
    // `evidence.canonical_version(x) != x`: None for anything but a version, so a null passes it (the reference's own
    // answer, kept).
    let version = at(document, "codex_version");
    let same = match evidence::canonical_version(version) {
        Some(text) => pyval::is(version, &text),
        None => matches!(version, Value::Null),
    };
    if !same {
        return error();
    }
    moment(at(document, "recorded_at"), true)?;
    let reporter = at(document, "reporter");
    keys(reporter, REPORTER_KEYS)?;
    login_text(at(reporter, "github_login"))?;
    let product = at(reporter, "product_version");
    match pyval::text(product).filter(|text| product_version(text)) {
        Some(text)
            if pyval::is(at(reporter, "tool"), TOOL)
                && pyval::is(at(reporter, "tool_version"), text)
                && pyval::is(at(document, "recorded_by"), &recorded_by(text)) => {}
        _ => return error(),
    }
    if !pyval::text(at(reporter, "windows")).is_some_and(windows_shape) {
        return error();
    }
    let attribution = at(document, "attribution");
    keys(attribution, ATTRIBUTION_KEYS)?;
    if !pyval::is(at(attribution, "rule"), RULE)
        || !matches!(at(attribution, "window"), Value::Null)
        || !matches!(at(attribution, "basis"), Value::Null)
        || !pyval::is(at(document, "note"), NOTE)
    {
        return error();
    }
    check_parts(document)?;
    let raw = encode(document)?;
    if raw.len() > max_bytes {
        return Err(Fault::Refused(TOO_LARGE));
    }
    Ok(raw)
}
