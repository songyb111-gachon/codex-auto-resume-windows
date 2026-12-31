//! `courier/http.py`: the courier's one way to an HTTPS service - [`request`], and [`post`] and [`get`]
//! on top of it.
//!
//! Every request is checked first (`address::checked_url`: https only, no user name or password, no IP literal and no
//! loopback name); a body is at most [`MAX_BODY`] bytes; a reply is read up to `most` bytes and no further. A request
//! that fails says how in one closed word - its status class ([`STATUS_CLASSES`]) - and never the address, the body or
//! what the service answered. No redirect is followed: a 3xx is a refusal.
//!
//! [`Opener`] is urllib's opener as the reference's seam has it (`opener.open(request, timeout=)`): it is handed the
//! request exactly as urllib's `Request` holds it before it is sent - the address, the method, the
//! headers capitalised as `Request.add_header` keeps them, the body and the timeout - and answers what the reply was
//! (its status and the bytes read, or how it failed, and whether the request's time in all ran out). The production
//! opener is WinHTTP's ([`SystemOpener`], car-platform `winhttp`: the system's TLS, the certificate store, TLS 1.2 or
//! later, no redirect, each read's timeout and the time in all, `WHOLE_MORE`); every test hands its own.
//!
//! Not ported: `stream`, whose one caller (`courier/pythonorg.py`) is retired with the Python picker.

use car_machine::lax::{FaultContext, FaultKind};

use crate::courier::address::{self, AddressRefused};

pub const TIMEOUT: i64 = 10;
/// Seconds a request may take in all beyond its timeout.
pub const WHOLE_MORE: i64 = 10;
pub const MAX_BODY: usize = 4096;
pub const MAX_REPLY: usize = 65536;
pub const STATUS_CLASSES: [&str; 5] = ["2xx", "4xx", "5xx", "timeout", "tls"];
pub const USER_AGENT: &str = "codex-auto-resume-advanced-courier";

/// One request as urllib's `Request` holds it when the opener is handed it.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// `full_url`: the address as given (urllib keeps its fragment there; the system's opener never sends one).
    pub url: String,
    pub method: String,
    /// `header_items()`: each name capitalised (`"Content-type"`), in the order they were first given.
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// Seconds, as the reference's `timeout=` takes them (an int or a float: a test's 0.6 reaches the opener whole).
    pub timeout: f64,
}

/// How an opener's call failed, as urllib raises it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// `HTTPError` (the reply's status, None where it is not a number): a 3xx, 4xx or 5xx.
    Status(Option<i64>),
    /// `ssl.SSLError` / `CertificateError`, or a `URLError` whose reason is one.
    Tls,
    /// `URLError` of any other reason, `socket.timeout`, `OSError`, `http.client.HTTPException`.
    Timeout,
    /// A stand-in's own failure, by its outside name: it goes on up. The system's opener has none.
    Raised(String),
}

/// What an opener answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// `reply.status`, None where it has none that is a number (a failed request).
    pub status: Option<i64>,
    /// `reply.read(most)`: the bytes, or how the read failed.
    pub body: Result<Vec<u8>, Fault>,
    /// The request's time in all ran out (`_stop(reply)`): what was read may be cut.
    pub expired: bool,
}

/// urllib's opener: `opener.open(request, timeout=)`, then `read(most)`.
pub trait Opener: Send + Sync {
    fn open(&self, request: &Request, most: usize) -> Result<Answer, Fault>;
}

/// What stopped a request, a push or a pairing beyond the service's own answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// Credential Manager did not answer.
    Secret,
    /// A value the mail session could not carry or read.
    Mail,
    /// A failure of the shared kinds, or a stand-in's own.
    Fault(FaultContext<'static>),
}

impl Cause {
    /// The name it has outside.
    pub fn class(&self) -> &str {
        match self {
            Self::Secret => "SecretError",
            Self::Mail => "Error",
            Self::Fault(fault) => fault.class(),
        }
    }

    /// Whether the value was at fault. What cannot be encoded, decoded or parsed is a bad value too.
    fn is_value(&self) -> bool {
        use FaultKind::{Decoding, Encoding, InvalidJson, InvalidValue};
        matches!(
            self,
            Self::Fault(fault)
                if matches!(fault.kind(), Some(InvalidValue | Encoding | Decoding | InvalidJson))
        )
    }
}

/// The comparison adapters read a cause as its outside name.
impl std::ops::Deref for Cause {
    type Target = str;

    fn deref(&self) -> &str {
        self.class()
    }
}

/// Why a request, a push or a pairing did not answer well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// `http.Failed(word, status)`.
    Failed {
        word: &'static str,
        status: Option<i64>,
    },
    /// `keep.NotSaved`.
    NotSaved,
    /// `address.AddressRefused(word)` - a ValueError.
    Refused(&'static str),
    /// Anything else, by its cause.
    Raised { class: Cause },
}

impl From<Cause> for Failure {
    fn from(class: Cause) -> Self {
        Self::Raised { class }
    }
}

impl From<FaultKind> for Failure {
    fn from(kind: FaultKind) -> Self {
        Cause::Fault(FaultContext::new(kind, "")).into()
    }
}

/// The class and the closed word alone: never an address, a secret or what a service said.
impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.class())?;
        match self.word() {
            Some(word) => write!(formatter, ": {word}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Failure {}

impl Failure {
    pub fn failed(word: &'static str, status: Option<i64>) -> Failure {
        Failure::Failed { word, status }
    }

    /// A failure named from outside: by a stand-in or by the C runtime's clock.
    pub fn raised(class: &str) -> Failure {
        [Cause::Secret, Cause::Mail]
            .into_iter()
            .find(|cause| cause.class() == class)
            .unwrap_or_else(|| Cause::Fault(FaultContext::from_external(class.to_owned(), "")))
            .into()
    }

    /// `isinstance(exc, ValueError)`.
    pub fn is_value_error(&self) -> bool {
        match self {
            Failure::Refused(_) => true,
            Failure::Raised { class } => class.is_value(),
            Failure::Failed { .. } | Failure::NotSaved => false,
        }
    }

    /// The exception's class name.
    pub fn class(&self) -> String {
        match self {
            Failure::Failed { .. } => "Failed".to_owned(),
            Failure::NotSaved => "NotSaved".to_owned(),
            Failure::Refused(_) => "AddressRefused".to_owned(),
            Failure::Raised { class } => class.class().to_owned(),
        }
    }

    /// The word a `Failed` or an `AddressRefused` carries.
    pub fn word(&self) -> Option<&'static str> {
        match self {
            Failure::Failed { word, .. } | Failure::Refused(word) => Some(word),
            _ => None,
        }
    }
}

impl From<AddressRefused> for Failure {
    fn from(refused: AddressRefused) -> Failure {
        Failure::Refused(refused.word)
    }
}

/// `_class(status)`.
pub fn class_of(status: i64) -> &'static str {
    if (200..300).contains(&status) {
        "2xx"
    } else if status >= 500 {
        "5xx"
    } else {
        "4xx"
    }
}

/// `str.capitalize()` of an ASCII header name.
fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect(),
        None => String::new(),
    }
}

/// `urllib.request.Request(url, data=body, method=method, headers=dict(headers, **{"User-Agent": ...}))` as the
/// opener is handed it.
pub fn made(
    url: &str,
    body: Option<&[u8]>,
    headers: &[(&str, &str)],
    method: &str,
    timeout: f64,
) -> Request {
    let mut given: Vec<(String, String)> = Vec::new();
    let mut put = |name: &str, value: &str| {
        // dict(headers, **{"User-Agent": ...}): a later equal key keeps the first one's place.
        if let Some(found) = given.iter_mut().find(|(each, _)| each == name) {
            found.1 = value.to_owned();
        } else {
            given.push((name.to_owned(), value.to_owned()));
        }
    };
    for (name, value) in headers {
        put(name, value);
    }
    put("User-Agent", USER_AGENT);
    let mut capital: Vec<(String, String)> = Vec::new();
    for (name, value) in given {
        let name = capitalized(&name);
        if let Some(found) = capital.iter_mut().find(|(each, _)| *each == name) {
            found.1 = value;
        } else {
            capital.push((name, value));
        }
    }
    Request {
        url: url.to_owned(),
        method: method.to_owned(),
        headers: capital,
        body: body.map(<[u8]>::to_vec),
        timeout,
    }
}

/// A test's replacement of the check `request` makes first (`patch.object(http, "checked_url", ...)`): None where it
/// has not replaced it (or nothing is installed), else what the replacement did - passed, or raised. A test seam: the
/// product installs none, and its every request is checked by `address::checked_url_text`.
pub type ReplacedCheck = Box<dyn Fn(&str) -> Option<Result<(), Failure>> + Send + Sync>;

static REPLACED_CHECK: std::sync::OnceLock<ReplacedCheck> = std::sync::OnceLock::new();

/// Install the test's replaced check (once; the product never calls this).
pub fn install_replaced_check(seam: ReplacedCheck) {
    let _ = REPLACED_CHECK.set(seam);
}

fn replaced_check(url: &str) -> Option<Result<(), Failure>> {
    REPLACED_CHECK.get().and_then(|seam| seam(url))
}

fn opened(
    url: &str,
    body: Option<&[u8]>,
    headers: &[(&str, &str)],
    method: &str,
    timeout: f64,
    opener: &dyn Opener,
    most: usize,
) -> Result<Answer, Failure> {
    match replaced_check(url) {
        Some(checked) => checked?,
        None => {
            address::checked_url_text(url)?;
        }
    }
    if body.is_some_and(|body| body.len() > MAX_BODY) {
        return Err(FaultKind::InvalidValue.into());
    }
    // The request and its reply waited for outside the runtime's Gil, as urllib's socket reads let the GIL go:
    // a capability's push never holds another capability's hook behind the network.
    let request = made(url, body, headers, method, timeout);
    match car_adv_machine::outside_the_gil(|| opener.open(&request, most)) {
        Ok(answer) => Ok(answer),
        Err(Fault::Status(code)) => {
            let status = code.unwrap_or(0);
            Err(Failure::failed(
                if status >= 500 { "5xx" } else { "4xx" },
                Some(status),
            ))
        }
        Err(Fault::Tls) => Err(Failure::failed("tls", None)),
        Err(Fault::Timeout) => Err(Failure::failed("timeout", None)),
        Err(Fault::Raised(class)) => Err(Failure::raised(&class)),
    }
}

/// The answer of a service that said 2xx, its body as far as it came; Failed for any other status, and AddressRefused
/// for an address no push may go to - before anything is sent.
fn accepted(
    url: &str,
    body: Option<&[u8]>,
    headers: &[(&str, &str)],
    method: &str,
    timeout: f64,
    opener: &dyn Opener,
    most: usize,
) -> Result<Answer, Failure> {
    let answer = opened(url, body, headers, method, timeout, opener, most)?;
    // A reply whose status is no number is no answer, never a 200 - the reference read it
    // as 200, so a broken reply counted as delivered and the row left the outbox. It fails as http.client's own
    // unreadable status line does (BadStatusLine, an HTTPException: "timeout"), so the row is kept and counted failed.
    let Some(status) = answer.status else {
        return Err(Failure::failed("timeout", None));
    };
    if class_of(status) != "2xx" {
        return Err(Failure::failed(class_of(status), Some(status)));
    }
    Ok(answer)
}

/// `request(url, body, headers, method=, timeout=, opener=, most=)`: what the service answered, at most `most` bytes,
/// for a 2xx whose body came whole; Failed otherwise.
pub fn request(
    url: &str,
    body: Option<&[u8]>,
    headers: &[(&str, &str)],
    method: &str,
    timeout: f64,
    opener: &dyn Opener,
    most: usize,
) -> Result<Vec<u8>, Failure> {
    let answer = accepted(url, body, headers, method, timeout, opener, most)?;
    match answer.body {
        Ok(read) => {
            if answer.expired {
                return Err(Failure::failed("timeout", None));
            }
            Ok(read)
        }
        Err(Fault::Raised(class)) => Err(Failure::raised(&class)),
        // A read that failed (a timeout, a reset, a cut reply) is "timeout", whatever urllib called it.
        Err(_) => Err(Failure::failed("timeout", None)),
    }
}

/// `post(url, body, headers, timeout=, opener=)`: "2xx", or Failed. A service that said 2xx has taken the message,
/// whatever becomes of the rest of its answer: that is read, dropped and never a reason to send again.
pub fn post(
    url: &str,
    body: &[u8],
    headers: &[(&str, &str)],
    timeout: f64,
    opener: &dyn Opener,
) -> Result<&'static str, Failure> {
    posted(url, body, headers, timeout, opener).map(|_| "2xx")
}

/// [`post`], and what the service answered: nothing where that did not come whole.
pub fn posted(
    url: &str,
    body: &[u8],
    headers: &[(&str, &str)],
    timeout: f64,
    opener: &dyn Opener,
) -> Result<Vec<u8>, Failure> {
    let answer = accepted(url, Some(body), headers, "POST", timeout, opener, MAX_REPLY)?;
    let whole = answer.body.ok().filter(|_| !answer.expired);
    Ok(whole.unwrap_or_default())
}

/// `get(url, timeout=, opener=, headers=, most=)`: what it answered, at most `most` bytes; Failed otherwise.
pub fn get(url: &str, timeout: f64, opener: &dyn Opener, most: usize) -> Result<Vec<u8>, Failure> {
    request(url, None, &[], "GET", timeout, opener, most)
}

// ------------------------------------------------------------------------------------------ the system's opener
/// The production opener: WinHTTP (car-platform `winhttp`), HTTPS alone, verification on, no redirect, each read's
/// timeout and the time in all (`timeout + WHOLE_MORE`). Made only by the courier's entry point; no test reaches it
/// but over a loopback server of its own (`plain` set, which an https address never asks for).
pub struct SystemOpener {
    /// Plain HTTP (a loopback test's server): never set by the courier, whose addresses are https alone.
    pub plain: bool,
}

impl Opener for SystemOpener {
    fn open(&self, request: &Request, most: usize) -> Result<Answer, Fault> {
        use car_platform::winhttp;
        let headers: Vec<(&str, &str)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        // `Request.selector` and the host: the fragment, after the last `#`, is never sent.
        let url = request
            .url
            .rsplit_once('#')
            .map_or(request.url.as_str(), |(before, _)| before);
        let asked = winhttp::Asked {
            url,
            method: &request.method,
            headers: &headers,
            body: request.body.as_deref(),
            timeout_ms: (request.timeout.max(0.0) * 1000.0) as u32,
            whole_ms: ((request.timeout + WHOLE_MORE as f64).max(0.0) * 1000.0) as u32,
            most,
            secure: !self.plain,
        };
        match winhttp::send(&asked) {
            Ok(reply) => {
                if !(200..300).contains(&reply.status) {
                    // urllib's HTTPErrorProcessor: anything but a 2xx is an HTTPError (no redirect is followed).
                    return Err(Fault::Status(Some(i64::from(reply.status))));
                }
                Ok(Answer {
                    status: Some(i64::from(reply.status)),
                    body: match reply.body {
                        Ok(body) => Ok(body),
                        Err(_) => Err(Fault::Timeout),
                    },
                    expired: reply.expired,
                })
            }
            Err(winhttp::Error::Tls) => Err(Fault::Tls),
            Err(_) => Err(Fault::Timeout),
        }
    }
}
