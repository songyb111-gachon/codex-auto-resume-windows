//! advserve's calls of seat proxy4b4: the courier's address checks and its one way to a service, car-adv's
//! (`courier::address`, `courier::http`), forwarded by advproxy `proxy4b4_courier.py`. Call `p4b4` with `method`:
//!
//! * `address.url` / `address.smtp` / `address.token` / `address.mailbox` / `address.host` -
//!   `{"ok": value}` or `{"refused": word}` (the reference's AddressRefused, raised on the test's side);
//! * `http.request` / `http.post` / `http.get` - car-adv's over an **asked opener**: the test's own opener (`opener.open
//!   (request, timeout=)`, its fakes or a loopback server of its own) is called on its side with the urllib `Request`
//!   car-adv made, and its reply read there as urllib's would be; a request handed no opener meets one that refuses
//!   (`RuntimeError`): WinHTTP is never reached from the proxy, so nothing here goes to the network. A test's
//!   replacement of `http.checked_url` is asked where car-adv checks the address (`http::install_replaced_check`).
//!   `{"ok": {"bytes"}}`, `{"refused": word}`, `{"failed": word, "status"}` or `{"raised": class}`.

use std::cell::RefCell;

use car_adv::courier::address::{self, Shape};
use car_adv::courier::http::{self, Answer, Failure, Fault as Faulted, Opener, Request};
use car_machine::json::{Map, Str, Value};

use crate::wire::{self, field, text, word};
use crate::{Fault, list};

fn arg(args: &[Value], at: usize) -> Value {
    args.get(at).cloned().unwrap_or(Value::Null)
}

fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut map = Map::new();
    for (name, value) in pairs {
        map.insert(Str::new(name), value);
    }
    Value::Object(map)
}

fn refusal_or(found: Result<Value, address::AddressRefused>) -> Value {
    match found {
        Ok(value) => object([("ok", value)]),
        Err(refused) => object([("refused", text(refused.word))]),
    }
}

fn bytes_of(value: &Value) -> Option<Vec<u8>> {
    match field(value, "bytes") {
        Value::Array(items) => items
            .iter()
            .map(|each| match each {
                Value::Int(byte) => byte.as_i64().and_then(|byte| u8::try_from(byte).ok()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

fn byte_list(data: &[u8]) -> Value {
    object([(
        "bytes",
        Value::Array(
            data.iter()
                .map(|byte| Value::from(i64::from(*byte)))
                .collect(),
        ),
    )])
}

/// A request's seconds as the reference's JSON has them: an int where whole (`10`), else the float.
fn seconds(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9.0e15 {
        Value::from(value as i64)
    } else {
        Value::Float(value)
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(number) => number.as_i64().map(|number| number as f64),
        Value::Float(number) => Some(*number),
        _ => None,
    }
}

fn failure_value(failure: &Failure) -> Value {
    match failure {
        Failure::Failed { word, status } => object([
            ("failed", text(word)),
            ("status", status.map_or(Value::Null, Value::from)),
        ]),
        Failure::Refused(word) => object([("refused", text(word))]),
        Failure::NotSaved => object([("raised", text("NotSaved"))]),
        Failure::Raised { class, .. } => object([("raised", text(class))]),
    }
}

// ------------------------------------------------------------------ the asked opener and the asked check

/// The test's opener, asked: `{"ask": "p4b4", "session": asker, "name": "open", "request", "most"}` and its answer
/// `{"status", "body": {"bytes"} | {"fault"}, "expired"}` or `{"fault": {"status"} | "tls" | "timeout" | {"raised"}}`.
struct AskedOpener {
    asker: Value,
}

fn fault_of(value: &Value) -> Faulted {
    match value {
        Value::Str(_) if word(value) == Some("tls") => Faulted::Tls,
        Value::Str(_) => Faulted::Timeout,
        Value::Object(_) => match field(value, "raised") {
            Value::Str(_) => Faulted::Raised(
                word(field(value, "raised"))
                    .unwrap_or("Exception")
                    .to_owned(),
            ),
            _ => Faulted::Status(field(value, "status").as_i64_opt()),
        },
        _ => Faulted::Timeout,
    }
}

trait IntOpt {
    fn as_i64_opt(&self) -> Option<i64>;
}

impl IntOpt for Value {
    fn as_i64_opt(&self) -> Option<i64> {
        match self {
            Value::Int(number) => number.as_i64(),
            _ => None,
        }
    }
}

impl Opener for AskedOpener {
    fn open(&self, request: &Request, most: usize) -> Result<Answer, Faulted> {
        let headers = Value::Array(
            request
                .headers
                .iter()
                .map(|(name, value)| Value::Array(vec![text(name), text(value)]))
                .collect(),
        );
        let made = object([
            ("url", text(&request.url)),
            ("method", text(&request.method)),
            ("headers", headers),
            (
                "body",
                request.body.as_deref().map_or(Value::Null, byte_list),
            ),
            ("timeout", seconds(request.timeout)),
        ]);
        let asked = wire::ask(
            "p4b4",
            vec![
                ("session", self.asker.clone()),
                ("name", text("open")),
                ("request", made),
                ("most", Value::from(most as i64)),
            ],
        );
        let answer = match asked {
            Ok(answer) => answer,
            Err(raised) => return Err(Faulted::Raised(raised.class)),
        };
        if !matches!(field(&answer, "fault"), Value::Null) {
            return Err(fault_of(field(&answer, "fault")));
        }
        let body = field(&answer, "body");
        Ok(Answer {
            status: field(&answer, "status").as_i64_opt(),
            body: match bytes_of(body) {
                Some(read) => Ok(read),
                None => Err(fault_of(field(body, "fault"))),
            },
            expired: matches!(field(&answer, "expired"), Value::Bool(true)),
        })
    }
}

/// The opener of a request a test handed none: the proxy never reaches the network (WinHTTP is car-adv's production
/// opener, made by the courier's entry point alone).
struct NoOpener;

impl Opener for NoOpener {
    fn open(&self, _request: &Request, _most: usize) -> Result<Answer, Faulted> {
        Err(Faulted::Raised("RuntimeError".to_owned()))
    }
}

thread_local! {
    /// The asker of the request whose `checked_url` a test replaced, while car-adv's request runs.
    static CHECK: RefCell<Option<Value>> = const { RefCell::new(None) };
}

/// car-adv's `http::replaced_check` here: the test's replacement, asked, only while a request it replaced runs.
fn replaced_check(url: &str) -> Option<Result<(), Failure>> {
    let asker = CHECK.with(|check| check.borrow().clone())?;
    let asked = wire::ask(
        "p4b4",
        vec![
            ("session", asker),
            ("name", text("check")),
            ("url", text(url)),
        ],
    );
    Some(match asked {
        Err(raised) => Err(Failure::raised(&raised.class)),
        Ok(answer) => match field(&answer, "raised") {
            Value::Str(_) => Err(Failure::raised(
                word(field(&answer, "raised")).unwrap_or("Exception"),
            )),
            _ => Ok(()),
        },
    })
}

struct Checking;

impl Checking {
    fn enter(asker: Option<Value>) -> Checking {
        CHECK.with(|check| *check.borrow_mut() = asker);
        Checking
    }
}

impl Drop for Checking {
    fn drop(&mut self) {
        CHECK.with(|check| *check.borrow_mut() = None);
    }
}

fn http_call(method: &str, line: &Value) -> Value {
    let asker = field(line, "asker").clone();
    let url = word(field(line, "url")).map(str::to_owned);
    let Some(url) = url else {
        // not a text: the reference's checked_url refuses it before anything ("url"); a replaced check is asked
        return object([("refused", text("url"))]);
    };
    // A body that is not bytes: the reference's `not isinstance(body, bytes)` reads as one over MAX_BODY (ValueError,
    // after the address is checked) - the same rule of car-adv's `opened`, met by a body it refuses for its length.
    let body: Option<Vec<u8>> = match field(line, "body") {
        Value::Null => None,
        other => Some(bytes_of(other).unwrap_or_else(|| vec![0; http::MAX_BODY + 1])),
    };
    let headers: Vec<(String, String)> = list(field(line, "headers"))
        .iter()
        .filter_map(|pair| {
            let pair = list(pair);
            Some((
                word(pair.first()?)?.to_owned(),
                word(pair.get(1)?)?.to_owned(),
            ))
        })
        .collect();
    let headers: Vec<(&str, &str)> = headers
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    let timeout = number(field(line, "timeout")).unwrap_or(http::TIMEOUT as f64);
    let most = number(field(line, "most")).map_or(http::MAX_REPLY, |most| most.max(0.0) as usize);
    let asked = AskedOpener {
        asker: asker.clone(),
    };
    let opener: &dyn Opener = if matches!(field(line, "opener"), Value::Bool(true)) {
        &asked
    } else {
        &NoOpener
    };
    let _checking = Checking::enter(
        matches!(field(line, "check_replaced"), Value::Bool(true)).then_some(asker),
    );
    let found = match method {
        "http.post" => http::post(
            &url,
            body.as_deref().unwrap_or(&[]),
            &headers,
            timeout,
            opener,
        )
        .map(|said| object([("ok", text(said))])),
        "http.get" if headers.is_empty() => {
            http::get(&url, timeout, opener, most).map(|read| object([("ok", byte_list(&read))]))
        }
        _ => http::request(
            &url,
            body.as_deref(),
            &headers,
            word(field(line, "verb")).unwrap_or("POST"),
            timeout,
            opener,
            most,
        )
        .map(|read| object([("ok", byte_list(&read))])),
    };
    found.unwrap_or_else(|failure| failure_value(&failure))
}

fn shape_of(value: &Value) -> Shape {
    match word(value) {
        Some("telegram_token") => Shape::TelegramToken,
        Some("telegram_chat") => Shape::TelegramChat,
        _ => Shape::Printable,
    }
}

pub fn call(line: &Value) -> Result<Value, Fault> {
    let method = word(field(line, "method")).unwrap_or_default().to_owned();
    let args = list(field(line, "args"));
    Ok(match method.as_str() {
        "address.url" => refusal_or(address::checked_url(&arg(&args, 0)).map(Value::from)),
        "address.smtp" => refusal_or(address::checked_smtp(&arg(&args, 0))),
        "address.token" => refusal_or(
            address::checked_token(&arg(&args, 0), shape_of(&arg(&args, 1))).map(Value::from),
        ),
        "address.mailbox" => refusal_or(address::checked_mailbox(&arg(&args, 0)).map(Value::from)),
        "address.host" => object([(
            "ok",
            address::host_problem_value(&arg(&args, 0)).map_or(Value::Null, text),
        )]),
        "http.request" | "http.post" | "http.get" => http_call(&method, line),
        other => return Err(Fault::new("AttributeError", other)),
    })
}

/// What advserve installs at its start (main).
pub fn install() {
    http::install_replaced_check(Box::new(replaced_check));
}
