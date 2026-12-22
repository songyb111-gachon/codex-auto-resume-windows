//! `courier/channels.py` (seat S7.3b): the four channels a notice is pushed on, what a push says, and Telegram's
//! one-time pairing.
//!
//! What a push says ([`lines`]), in the person's language, at most three short lines: the event in words, then
//! `task N`, core's category word and the local time, then the edition - closed words and numbers alone.
//!
//! * ntfy: the lines POSTed as plain text, `Title` the product's name, `Tags` the event's word;
//! * webhook: `{"event", "category", "task", "at", "edition"}` as JSON, `Authorization: Bearer` where a token is kept;
//! * Telegram: the lines by `sendMessage` to the chat the pairing kept, the bot's token only in the request's path;
//! * e-mail: one plain-text message over SMTP on 465 (TLS from the start) or 587 (STARTTLS), after signing in.
//!
//! Every address and secret comes from Credential Manager under push_notices' names (`keep`). The opener
//! (`http::Opener`) and the SMTP wire (`smtp::Wire`) are the seams a test fills.

#![allow(clippy::result_unit_err)]

pub mod mime;
pub mod smtp;

use car_machine::json::{Map, Options, Str, Value, to_string};
use car_machine::localclock::LocalClock;

use crate::courier::address::{self, Shape};
use crate::courier::http::{self, Failure, Opener};
use crate::courier::keep::{self, BAD_CODES, CAPABILITY, PAIR_SECONDS};
use crate::courier::main::{EXIT_DONE, EXIT_NOT_PAIRED, EXIT_REFUSED, Runtime, exit_test};
use crate::courier::outbox;
use crate::credentials::Secrets;
use crate::state::sql::{self, Row, float, int, string};
use crate::statement::Catalogs;
use crate::vocabulary::{Actor, ArmingState, OffReason};

pub const TELEGRAM_API: &str = "https://api.telegram.org/bot";
pub const PRODUCT: &str = "Codex Auto Resume";
pub const EDITION: &str = "advanced";
/// Seconds Telegram is asked to hold one read open, while pairing.
pub const PAIR_POLL: f64 = 25.0;
pub const CONFLICT: i64 = 409;
pub const REMOTE: &str = "telegram_remote";
pub const ON: i64 = 1;
pub const OFF: i64 = 2;
/// One message's time in all over SMTP: four of the courier's timeouts.
pub const MAIL_SECONDS: i64 = 4 * http::TIMEOUT;

/// Where a push's words come from: this edition's catalogs, the person's language (None: the process's own), and the
/// local clock (`time.localtime`).
pub struct Words<'a> {
    pub catalogs: &'a Catalogs,
    pub locale: Option<&'a str>,
    pub local: &'a dyn LocalClock,
}

/// What sends: the opener for HTTPS, and a fresh SMTP wire for each message (its own time in all).
pub struct Seams<'a> {
    pub opener: &'a dyn Opener,
    pub smtp: &'a dyn Fn() -> Box<dyn smtp::Wire>,
    pub words: Words<'a>,
}

fn undecodable(_: crate::statement::Undecodable) -> Failure {
    Failure::raised("UnicodeDecodeError")
}

fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(address::text_of(&Value::Str(text.clone())).unwrap_or_default()),
        _ => None,
    }
}

fn is_number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Float(_))
}

fn number(value: &Value) -> f64 {
    crate::state::py::as_f64(value).unwrap_or(f64::NAN)
}

// ------------------------------------------------------------------------------------------ what a push says
/// `lines(event, category, task, at, locale)`.
pub fn lines(
    event: &str,
    category: &Value,
    task: &Value,
    at: &Value,
    words: &Words<'_>,
) -> Result<Vec<String>, Failure> {
    let said = words
        .catalogs
        .text(&format!("page.push.{event}"), words.locale, &[])
        .map_err(undecodable)?
        .filter(|said| !said.is_empty())
        .unwrap_or_else(|| event.to_owned());
    let mut detail: Vec<String> = [as_text(task), as_text(category)]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect();
    if is_number(at) {
        // time.localtime: NaN is a ValueError, an infinity an OverflowError, before the C runtime is asked.
        let seconds = number(at);
        if seconds.is_nan() {
            return Err(Failure::raised("ValueError"));
        }
        if seconds.is_infinite() {
            return Err(Failure::raised("OverflowError"));
        }
        let tm = words.local.localtime(number(at)).map_err(Failure::raised)?;
        detail.push(format!("{:02}:{:02}", tm.hour, tm.min));
    }
    let mut found = vec![said];
    if !detail.is_empty() {
        found.push(detail.join(" \u{b7} "));
    }
    found.push(
        words
            .catalogs
            .text("page.push.edition", words.locale, &[])
            .map_err(undecodable)?
            .filter(|said| !said.is_empty())
            .unwrap_or_else(|| format!("{PRODUCT} ({EDITION})")),
    );
    found.truncate(3);
    Ok(found)
}

/// `int(x)` of a number as a JSON value (a float truncated towards zero); `Err` for NaN (ValueError) or an infinity
/// (OverflowError).
fn py_int(value: &Value) -> Result<Value, Failure> {
    match value {
        Value::Int(_) => Ok(value.clone()),
        Value::Float(x) if x.is_nan() => Err(Failure::raised("ValueError")),
        Value::Float(x) if x.is_infinite() => Err(Failure::raised("OverflowError")),
        Value::Float(x) => {
            let whole = x.trunc();
            if whole.abs() < 9.0e18 {
                Ok(Value::from(whole as i64))
            } else {
                car_machine::json::Int::parse(&format!("{whole:.0}"))
                    .map(Value::Int)
                    .ok_or_else(|| Failure::raised("OverflowError"))
            }
        }
        _ => Err(Failure::raised("TypeError")),
    }
}

/// `webhook_body(event, category, task, at)`.
pub fn webhook_body(
    event: &str,
    category: &Value,
    task: &Value,
    at: &Value,
) -> Result<Value, Failure> {
    let keep_text = |value: &Value| {
        if matches!(value, Value::Str(_)) {
            value.clone()
        } else {
            Value::Null
        }
    };
    let mut body = Map::new();
    body.insert(Str::from("event"), Value::from(event));
    body.insert(Str::from("category"), keep_text(category));
    body.insert(Str::from("task"), keep_text(task));
    body.insert(
        Str::from("at"),
        if is_number(at) {
            py_int(at)?
        } else {
            Value::Null
        },
    );
    body.insert(Str::from("edition"), Value::from(EDITION));
    Ok(Value::Object(body))
}

fn dumps(value: &Value, options: &Options) -> Result<Vec<u8>, Failure> {
    to_string(value, options)
        .map(String::into_bytes)
        .map_err(|_| Failure::raised("UnicodeEncodeError"))
}

fn saved_text(secrets: &Secrets<'_>, name: &str) -> Result<Option<String>, Failure> {
    keep::read(secrets, name).map_err(|_| Failure::raised("SecretError"))
}

/// The webhook's address and the token that belongs to it. The Dashboard may save another pair between the two reads
/// (`keep::change` writes the address before its token), so the address is read again after the token: one that moved
/// says the token may be the other's.
fn webhook_saved(secrets: &Secrets<'_>) -> Result<(String, Option<String>), Failure> {
    let mut url = saved_text(secrets, "webhook_url")?;
    for _ in 0..3 {
        let token = saved_text(secrets, "webhook_token")?;
        let again = saved_text(secrets, "webhook_url")?;
        if again == url {
            return Ok((url.ok_or(Failure::NotSaved)?, token));
        }
        url = again;
    }
    Err(Failure::failed("timeout", None))
}

// ------------------------------------------------------------------------------------------ sending
/// `send(channel, row, secrets, opener=, smtp=, locale=)`: "2xx", or Failed, NotSaved or AddressRefused.
pub fn send(
    channel: &str,
    row: &Row,
    secrets: &Secrets<'_>,
    seams: &Seams<'_>,
) -> Result<&'static str, Failure> {
    let get = |key: &str| row.get(key).cloned().unwrap_or(Value::Null);
    let Some(event_value) = row.get("event") else {
        return Err(Failure::raised("KeyError"));
    };
    let event = car_machine::pytext::py_str(event_value);
    let (category, task, at) = (get("category"), get("alias"), get("at"));
    let text = lines(&event, &category, &task, &at, &seams.words)?.join("\n");
    match channel {
        "ntfy" => {
            let url = saved_text(secrets, "ntfy_url")?.ok_or(Failure::NotSaved)?;
            let url = address::checked_url_text(&url)?;
            http::post(
                &url,
                text.as_bytes(),
                &[
                    ("Title", PRODUCT),
                    ("Tags", &event),
                    ("Content-Type", "text/plain; charset=utf-8"),
                ],
                http::TIMEOUT as f64,
                seams.opener,
            )
        }
        "webhook" => {
            let (url, token) = webhook_saved(secrets)?;
            let mut headers: Vec<(&str, String)> =
                vec![("Content-Type", "application/json".into())];
            if let Some(token) = &token {
                let token = address::checked_token(&Value::from(token.as_str()), Shape::Printable)?;
                headers.push(("Authorization", format!("Bearer {token}")));
            }
            let body = dumps(
                &webhook_body(&event, &category, &task, &at)?,
                &Options::new().separators(",", ":"),
            )?;
            let url = address::checked_url_text(&url)?;
            let headers: Vec<(&str, &str)> =
                headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
            http::post(&url, &body, &headers, http::TIMEOUT as f64, seams.opener)
        }
        "telegram" => {
            let token = saved_text(secrets, "telegram_token")?;
            let chat = saved_text(secrets, "telegram_chat")?;
            let (Some(token), Some(chat)) = (token, chat) else {
                return Err(Failure::NotSaved);
            };
            address::checked_token(&Value::from(token.as_str()), Shape::TelegramToken)?;
            address::checked_token(&Value::from(chat.as_str()), Shape::TelegramChat)?;
            let chat_id = car_machine::json::Int::parse(&chat)
                .map(Value::Int)
                .ok_or_else(|| Failure::raised("ValueError"))?;
            let mut body = Map::new();
            body.insert(Str::from("chat_id"), chat_id);
            body.insert(Str::from("text"), Value::from(text.as_str()));
            body.insert(Str::from("disable_web_page_preview"), Value::Bool(true));
            let body = dumps(&Value::Object(body), &Options::new().ensure_ascii(false))?;
            http::post(
                &format!("{TELEGRAM_API}{token}/sendMessage"),
                &body,
                &[("Content-Type", "application/json")],
                http::TIMEOUT as f64,
                seams.opener,
            )
        }
        "email" => {
            let blob = saved_text(secrets, "smtp")?.ok_or(Failure::NotSaved)?;
            let loaded = match crate::courier::feed::loads_bytes(blob.as_bytes()) {
                Ok(Some(value)) => value,
                Ok(None) => return Err(Failure::Refused("smtp")),
                Err(()) => return Err(Failure::raised("RecursionError")),
            };
            let settings = address::checked_smtp(&loaded).map_err(|_| Failure::Refused("smtp"))?;
            mail(&settings, &event, &text, (seams.smtp)().as_ref())
        }
        _ => Err(Failure::raised("ValueError")),
    }
}

/// `mail(settings, event, text, smtp=)`: one plain-text message over SMTP as `settings` say: "2xx", or Failed -
/// "4xx" for a refusal (a 5xx reply, the sign-in refused), "5xx" for the server's own trouble (a 4xx reply), "tls" for
/// a server that would not verify or offer STARTTLS, "timeout" for no answer.
pub fn mail(
    settings: &Value,
    event: &str,
    text: &str,
    wire: &dyn smtp::Wire,
) -> Result<&'static str, Failure> {
    let field = |key: &str| match settings {
        Value::Object(map) => map
            .get(key)
            .map(car_machine::pytext::py_str)
            .unwrap_or_default(),
        _ => String::new(),
    };
    let port = match settings {
        Value::Object(map) => map
            .get("port")
            .and_then(crate::state::py::small)
            .unwrap_or(0),
        _ => 0,
    };
    let (host, from, to) = (field("host"), field("from"), field("to"));
    let message = mime::flatten(&format!("{PRODUCT}: {event}"), &from, &to, text);
    // `factory = smtp or _Clocked(whole)`: a test's smtplib stand-in (smtp::replaced), else the wire's byte session
    let stand_in = smtp::stand_in();
    let on_wire = smtp::OnWire { wire };
    let factory: &dyn smtp::Factory = match &stand_in {
        Some(found) => found.as_ref(),
        None => &on_wire,
    };
    let mut server: Option<Box<dyn smtp::Client + '_>> = None;
    let done = (|| -> Result<(), smtp::Error> {
        let server = if port == 465 {
            server.insert(factory.open(&host, 465, http::TIMEOUT, true)?)
        } else {
            let server = server.insert(factory.open(&host, 587, http::TIMEOUT, false)?);
            server.starttls()?;
            server
        };
        server.login(&field("user"), &field("password"))?;
        server.send_message(&from, &to, &message)
    })();
    if let Some(server) = server {
        server.quit();
    }
    match done {
        Ok(()) => Ok("2xx"),
        Err(smtp::Error::NotSupported) => Err(Failure::failed("tls", None)),
        Err(smtp::Error::Authentication(_)) => Err(Failure::failed("4xx", Some(535))),
        Err(smtp::Error::Response(code)) => Err(Failure::failed(
            if code >= 500 { "4xx" } else { "5xx" },
            Some(code),
        )),
        Err(smtp::Error::Recipients) => Err(Failure::failed("4xx", None)),
        Err(smtp::Error::Tls) => Err(Failure::failed("tls", None)),
        Err(smtp::Error::Value) => Err(Failure::raised("Error")),
        Err(smtp::Error::Smtp | smtp::Error::Os) => Err(Failure::failed("timeout", None)),
    }
}

/// `test(runtime, channel, secrets, ...)`: the Dashboard's Send a test - the fixed test notice on `channel`, now; its
/// outcome as the courier's exit code.
pub fn test(runtime: &dyn Runtime, channel: &str, secrets: &Secrets<'_>, seams: &Seams<'_>) -> i32 {
    if !keep::saved(secrets, channel) {
        return EXIT_REFUSED;
    }
    let mut row = Row::new();
    row.insert(Str::from("event"), Value::from("test"));
    row.insert(Str::from("at"), Value::Float(runtime.clock()));
    let word = match send(channel, &row, secrets, seams) {
        Ok(word) => word,
        Err(Failure::Failed { word, .. }) => word,
        Err(failure) if failure.is_value_error() || failure == Failure::NotSaved => {
            return EXIT_REFUSED;
        }
        Err(_) => return EXIT_REFUSED,
    };
    exit_test(word).unwrap_or(EXIT_REFUSED)
}

/// What `drain` and `pair` raise beyond their own answers: the state's error or an exception out of a send.
#[derive(Debug)]
pub enum Raised {
    State(crate::state::Error),
    Send(Failure),
}

impl From<crate::state::Error> for Raised {
    fn from(error: crate::state::Error) -> Raised {
        Raised::State(error)
    }
}

fn counted(
    runtime: &dyn Runtime,
    capability: &str,
    code: &str,
) -> Result<bool, crate::state::Error> {
    runtime
        .state()
        .counted(&string(capability), &string(code), &Value::Null)
}

/// `drain(runtime, secrets, ...)`: one pass over the outbox; how many went.
pub fn drain(
    runtime: &dyn Runtime,
    secrets: &Secrets<'_>,
    seams: &Seams<'_>,
    now: Option<f64>,
) -> Result<i64, Raised> {
    drain_while(runtime, secrets, seams, now, &|| true)
}

/// [`drain`], `go_on` asked before each send as push_notices' own state is: a pass over a full outbox lasts minutes, and
/// what is turned off or paused during it sends nothing more. What waits then waits on.
pub fn drain_while(
    runtime: &dyn Runtime,
    secrets: &Secrets<'_>,
    seams: &Seams<'_>,
    now: Option<f64>,
    go_on: &dyn Fn() -> bool,
) -> Result<i64, Raised> {
    let state = runtime.state();
    let now = now.unwrap_or_else(|| runtime.clock());
    for channel in outbox::expire(state, now)? {
        counted(
            runtime,
            CAPABILITY,
            &format!("dropped_{}", car_machine::pytext::py_str(&channel)),
        )?;
    }
    let since = state
        .arming()
        .ok()
        .and_then(|arming| match arming.get(CAPABILITY) {
            Some(Value::Object(row)) => row.get("since").cloned(),
            _ => None,
        })
        .unwrap_or(Value::Null);
    for channel in outbox::stale(state, &since, now)? {
        counted(
            runtime,
            CAPABILITY,
            &format!("dropped_{}", car_machine::pytext::py_str(&channel)),
        )?;
    }
    for channel in outbox::spent(state, now)? {
        counted(
            runtime,
            CAPABILITY,
            &format!("dropped_{}", car_machine::pytext::py_str(&channel)),
        )?;
    }
    // the pass's own time goes on as the state's clock does: each send is dated when it went, not when the pass began
    let began = state.clock_now();
    let moment = || now + (state.clock_now() - began).max(0.0);
    let on = || {
        let states = runtime.states();
        states.is_ok_and(|states| states.state_of(CAPABILITY) == ArmingState::Armed)
    };
    let mut sent = 0;
    for row in outbox::due(state, now)? {
        if !on() || !go_on() || outbox::sent_lately(state, moment())? >= outbox::HOURLY {
            break;
        }
        let channel = car_machine::pytext::py_str(sql::get(&row, "channel"));
        let item = sql::get(&row, "item_id").clone();
        let options = state.options(&string(CAPABILITY))?;
        if !sql::py_eq(sql::get(&options, &channel), &int(ON)) {
            drop_row(runtime, &row, &channel, now)?;
            continue;
        }
        let Some(tries) = outbox::try_now(state, &item)? else {
            continue;
        };
        let answer = send(&channel, &row, secrets, seams);
        // one reading of the clock: the day a refusal is counted in is the day it is looked up in
        let at = moment();
        match answer {
            Ok(_) => {}
            Err(failure) if failure == Failure::NotSaved || failure.is_value_error() => {
                drop_row(runtime, &row, &channel, at)?;
                continue;
            }
            Err(Failure::Failed { word, .. }) => {
                let word = if outbox::FAILED.contains(&word) {
                    word
                } else {
                    "timeout"
                };
                state.counted(
                    &string(CAPABILITY),
                    &string(&format!("refused_{channel}_{word}")),
                    &Value::Float(at),
                )?;
                if outbox::tried(state, &item, tries, false, at)? == "dropped" {
                    counted(runtime, CAPABILITY, &format!("dropped_{channel}"))?;
                }
                if outbox::REFUSING.contains(&word)
                    && outbox::refusals_today(state, &Value::from(channel.as_str()), at)?
                        >= outbox::TRIPWIRE
                {
                    let tripped = (|| -> Result<(), crate::state::Error> {
                        let generation = sql::get(&state.meta()?, "generation").clone();
                        state.set_option(
                            &string(CAPABILITY),
                            &string(&channel),
                            &int(OFF),
                            &generation,
                            &string(Actor::Tripwire.as_str()),
                            &Value::Null,
                        )?;
                        counted(runtime, CAPABILITY, &format!("off_{channel}"))?;
                        Ok(())
                    })();
                    let _ = tripped;
                }
                continue;
            }
            Err(other) => return Err(Raised::Send(other)),
        }
        outbox::tried(state, &item, tries, true, at)?;
        counted(runtime, CAPABILITY, &format!("sent_{channel}"))?;
        sent += 1;
    }
    Ok(sent)
}

/// A row dropped for what it needed and did not have; its tries stay the ones it had before this pass.
fn drop_row(
    runtime: &dyn Runtime,
    row: &Row,
    channel: &str,
    now: f64,
) -> Result<(), crate::state::Error> {
    runtime.state().writing(|connection| {
        sql::exec(
            connection,
            "UPDATE outbox SET state = 'dropped', tries = ?, finished_at = ? WHERE item_id = ? AND state = 'waiting'",
            &[
                sql::get(row, "tries").clone(),
                float(now),
                sql::get(row, "item_id").clone(),
            ],
        )?;
        Ok(())
    })?;
    counted(runtime, CAPABILITY, &format!("dropped_{channel}"))?;
    Ok(())
}

// ------------------------------------------------------------------------------------------ Telegram's pairing
/// The pairing of the code `digest` ended; whether it was still the one under way. Another code, a forgotten bot or
/// another one leaves the row to whoever wrote it.
fn end_pairing(
    runtime: &dyn Runtime,
    digest: &Value,
    offset: i64,
    bad: i64,
) -> Result<bool, crate::state::Error> {
    runtime.state().writing(|connection| {
        let ended = sql::exec(
            connection,
            "UPDATE remote SET code_digest = NULL, code_expires_at = NULL, paired_at = NULL, update_offset = ?, \
             bad_codes = ? WHERE channel = 'telegram' AND code_digest = ?",
            &[int(offset), int(bad), digest.clone()],
        )?;
        Ok(ended != 0)
    })
}

/// What one reply to a pairing came to.
enum Read {
    /// The code has not come: the pairing goes on, from this place in the messages.
    On(i64),
    /// The chat that sent the code is kept.
    Paired,
    /// The last of [`BAD_CODES`] other codes came.
    TooMany,
    /// The code this reply was waited for is no longer the one under way, or its bot is not the one kept.
    NotOurs,
}

/// One reply's messages held to the code `digest`, in one transaction with what they change - the chat, the place in
/// the messages, the codes counted - so that a reply waited for a code, a bot or a pairing since replaced changes
/// nothing. `read_at` is when it arrived, None where it held no message.
fn read_codes(
    runtime: &dyn Runtime,
    secrets: &Secrets<'_>,
    token: &str,
    digest: &Value,
    updates: &[Map],
    read_at: Option<f64>,
) -> Result<Read, Raised> {
    let mut chat_kept: Option<(keep::Before, Value)> = None;
    let mut refused = false;
    let done = runtime.state().writing(|connection| {
        let row = keep::pairing_in(connection)?.unwrap_or_default();
        if !sql::py_eq(sql::get(&row, "code_digest"), digest)
            || keep::read(secrets, "telegram_token").ok().flatten().as_deref() != Some(token)
        {
            return Ok(Read::NotOurs);
        }
        // a code counts until it expires, and not after - however late the reply that brings it
        let expires = crate::state::py::as_f64(sql::get(&row, "code_expires_at"));
        let live = read_at.is_some_and(|at| expires.is_some_and(|expires| at < expires));
        let mut offset = or_zero(sql::get(&row, "update_offset"));
        let mut bad = or_zero(sql::get(&row, "bad_codes"));
        let mut read = None;
        for update in updates {
            if let Some(number) = update.get("update_id").and_then(crate::state::py::small)
                && number >= offset
            {
                offset = number + 1;
            }
            let message = match update.get("message") {
                Some(Value::Object(message)) => message.clone(),
                _ => Map::new(),
            };
            let text = match message.get("text") {
                Some(Value::Str(text)) => car_machine::pytext::strip(
                    &as_text(&Value::Str(text.clone())).unwrap_or_default(),
                )
                .to_owned(),
                _ => String::new(),
            };
            let chat = match message.get("chat") {
                Some(Value::Object(chat)) => chat.get("id").cloned(),
                _ => None,
            };
            let Some(Value::Int(chat)) = chat else {
                continue;
            };
            if !live || !keep::is_code(&text) {
                continue;
            }
            if sql::py_eq(&Value::from(keep::digest(&text)), digest) {
                // the name kept is the old chat's: it goes with it, and the new one's is written where it has one
                let id = car_machine::pytext::py_str(&Value::Int(chat));
                let own = [(keep::CHAT_NAME, None)];
                match keep::change(secrets, ("telegram_chat", &id), &own) {
                    Ok(before) => {
                        let named = message.get("chat").cloned().unwrap_or(Value::Null);
                        chat_kept = Some((before, named));
                    }
                    Err(_) => {
                        refused = true;
                        return Err(crate::state::Error::state("the chat could not be kept"));
                    }
                }
                read = Some(Read::Paired);
                break;
            }
            bad += 1;
            if bad >= BAD_CODES {
                bad = BAD_CODES;
                read = Some(Read::TooMany);
                break;
            }
        }
        match read {
            None => {
                sql::exec(
                    connection,
                    "UPDATE remote SET update_offset = ?, bad_codes = ? WHERE channel = 'telegram'",
                    &[int(offset), int(bad)],
                )?;
                Ok(Read::On(offset))
            }
            Some(read) => {
                let (paired_at, bad) = match (&read, read_at) {
                    (Read::Paired, Some(at)) => (float(at), 0),
                    _ => (Value::Null, bad),
                };
                sql::exec(
                    connection,
                    "UPDATE remote SET code_digest = NULL, code_expires_at = NULL, paired_at = ?, update_offset = ?, \
                     bad_codes = ? WHERE channel = 'telegram'",
                    &[paired_at, int(offset), int(bad)],
                )?;
                Ok(read)
            }
        }
    });
    match (done, chat_kept) {
        (Ok(read), kept) => {
            if let Some((_, named)) = kept {
                keep::keep_chat_name(secrets, &named);
            }
            Ok(read)
        }
        (Err(_), _) if refused => Err(Raised::Send(Failure::raised("SecretError"))),
        (Err(error), kept) => {
            if let Some((before, _)) = kept {
                before.put_back(secrets);
            }
            Err(error.into())
        }
    }
}

/// `_updates(reply)` / `telegram.readable`: the updates of a getUpdates reply, or None for one that cannot be read as
/// one; `Err` is the RecursionError of a reply nested too deep.
pub fn readable(reply: &[u8]) -> Result<Option<Vec<Map>>, ()> {
    let Some(Value::Object(found)) = crate::courier::feed::loads_bytes(reply)? else {
        return Ok(None);
    };
    if !matches!(found.get("ok"), Some(Value::Bool(true))) {
        return Ok(None);
    }
    match found.get("result") {
        Some(Value::Array(result)) => Ok(Some(
            result
                .iter()
                .filter_map(|entry| match entry {
                    Value::Object(entry) => Some(entry.clone()),
                    _ => None,
                })
                .collect(),
        )),
        _ => Ok(None),
    }
}

fn trip_remote(runtime: &dyn Runtime) {
    if runtime.registry().get(REMOTE).is_none() {
        return;
    }
    if let Ok(states) = runtime.states()
        && states.state_of(REMOTE) != ArmingState::Off
    {
        let _ = runtime.trip(REMOTE, OffReason::BadCodes);
    }
}

/// `row[key] or 0` of a whole number the state kept.
fn or_zero(value: &Value) -> i64 {
    crate::state::py::small(value).unwrap_or(0)
}

/// `pair(runtime, secrets, opener=, clock=, sleep=)`: the bot's messages read until the one-time code arrives, it
/// expires, PAIR_SECONDS pass or BAD_CODES other codes came; the courier's exit code.
pub fn pair(
    runtime: &dyn Runtime,
    secrets: &Secrets<'_>,
    opener: &dyn Opener,
    clock: &dyn Fn() -> f64,
    sleep: &dyn Fn(f64),
) -> Result<i32, Raised> {
    loop {
        // each code is read for with the bot it was made for: a code or a bot replaced under way starts this again
        if let Some(code) = pair_one(runtime, secrets, opener, clock, sleep)? {
            return Ok(code);
        }
    }
}

/// [`pair`] for the code and the bot kept now; None where another one took its place before this one ended.
fn pair_one(
    runtime: &dyn Runtime,
    secrets: &Secrets<'_>,
    opener: &dyn Opener,
    clock: &dyn Fn() -> f64,
    sleep: &dyn Fn(f64),
) -> Result<Option<i32>, Raised> {
    let token = match keep::read(secrets, "telegram_token") {
        Ok(token) => token.unwrap_or_default(),
        Err(_) => return Ok(Some(EXIT_REFUSED)),
    };
    if !address::fits(&token, Shape::TelegramToken) {
        return Ok(Some(EXIT_REFUSED));
    }
    let row = keep::pairing(runtime.state())?;
    let start = clock();
    let Some(row) = row else {
        return Ok(Some(EXIT_REFUSED));
    };
    let digest = sql::get(&row, "code_digest").clone();
    let expires = match sql::get(&row, "code_expires_at") {
        Value::Float(at) if !matches!(digest, Value::Null) && *at > start => *at,
        _ => return Ok(Some(EXIT_REFUSED)),
    };
    let deadline = expires.min(start + PAIR_SECONDS);
    let mut offset = or_zero(sql::get(&row, "update_offset"));
    let ended = |offset: i64, code: i32| -> Result<Option<i32>, Raised> {
        let bad =
            keep::pairing(runtime.state())?.map_or(0, |row| or_zero(sql::get(&row, "bad_codes")));
        Ok(end_pairing(runtime, &digest, offset, bad)?.then_some(code))
    };
    let off = || {
        let states = runtime.states();
        states.is_ok_and(|states| states.state_of(CAPABILITY) == ArmingState::Off)
    };
    let was_off = off();
    while clock() < deadline {
        let wait = (deadline - clock()).clamp(1.0, PAIR_POLL) as i64;
        let url = format!(
            "{TELEGRAM_API}{token}/getUpdates?timeout={wait}&offset={}",
            offset
        );
        let reply = match http::get(&url, (wait + http::TIMEOUT) as f64, opener, http::MAX_REPLY) {
            Ok(reply) => reply,
            Err(Failure::Failed { word, status }) => {
                if outbox::REFUSING.contains(&word) && status != Some(CONFLICT) {
                    return ended(offset, EXIT_REFUSED);
                }
                sleep(2.0);
                continue;
            }
            Err(other) => return Err(Raised::Send(other)),
        };
        let updates = readable(&reply)
            .map_err(|()| Raised::Send(Failure::raised("RecursionError")))?
            .unwrap_or_default();
        if !was_off && off() {
            return ended(offset, EXIT_REFUSED);
        }
        let read_at = (!updates.is_empty()).then(clock);
        match read_codes(runtime, secrets, &token, &digest, &updates, read_at)? {
            Read::On(at) => offset = at,
            Read::Paired => return Ok(Some(EXIT_DONE)),
            Read::TooMany => {
                trip_remote(runtime);
                return Ok(Some(EXIT_NOT_PAIRED));
            }
            Read::NotOurs => return Ok(None),
        }
    }
    ended(offset, EXIT_NOT_PAIRED)
}
