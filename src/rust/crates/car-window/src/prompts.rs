//! Shared SoftDialog questions, refusals and watcher starts.
use crate::{
    bridge::{Answer, Call, Mode},
    data::Data,
    display::{object, text},
    hero::word,
    page::{Ask, Effect, Key, Message, Work},
};
use car_surface::wire::Reply;
use car_ui::{
    controls::button::Weight,
    dialog::{self, Dialog, Prompt},
};

pub fn say(locale: &str, key: Key, body: String, affirm: Option<&str>) -> Effect {
    question(locale, key, body, affirm, false)
}

/// Dashboard.Dialog with its own dismissal makes that the primary button.
pub fn careful(locale: &str, key: Key, body: String, affirm: &str) -> Effect {
    question(locale, key, body, Some(affirm), true)
}

fn question(locale: &str, key: Key, body: String, affirm: Option<&str>, careful: bool) -> Effect {
    let close = word(locale, "action.close");
    let cancel = word(locale, "action.cancel");
    let accept = affirm.map(str::to_owned);
    Effect::Ask(
        key,
        Ask::Dialog(Box::new(move |setter, m, room, skin| {
            let answer = match &accept {
                None => dialog::Answer::Notice,
                Some(accept) => dialog::Answer::Question {
                    accept,
                    cancel: if !careful && accept.eq_ignore_ascii_case(&cancel) {
                        &close
                    } else {
                        &cancel
                    },
                    weight: if careful {
                        Weight::Plain
                    } else {
                        Weight::Primary
                    },
                    start_on_cancel: false,
                },
            };
            Dialog::build(
                Prompt {
                    title: "Codex Auto Resume",
                    close: &close,
                    body: &body,
                    answer,
                },
                setter,
                m,
                room.flow,
                skin,
            )
        })),
    )
}
pub fn report(locale: &str, a: &Answer, out: &mut Vec<Effect>) {
    if matches!(a, Ok(Reply::Ok(_))) {
        return;
    }
    let mut lead = word(locale, "action.failed");
    if let Ok(Reply::Refused(r)) = a {
        let code = r.error_code.as_str().unwrap_or_default();
        let said = word(locale, &format!("error.{code}"));
        if code != "request_failed" && !said.is_empty() {
            lead = said
        } else if let Some(english) = r.error.as_str().filter(|s| !s.is_empty()) {
            lead.push_str("\r\n\r\n");
            lead.push_str(english)
        }
    }
    out.push(say(locale, "report", lead, None))
}
/// As [`report`], over the dialog it was asked from, which stays as it is.
pub fn report_over(locale: &str, a: &Answer, out: &mut Vec<Effect>) {
    let mut said = vec![];
    report(locale, a, &mut said);
    out.extend(said.into_iter().map(over));
}
/// The same question over the dialog its page has open.
pub fn over(asked: Effect) -> Effect {
    match asked {
        Effect::Ask(key, ask) => Effect::Over(key, ask),
        other => other,
    }
}
/// The caller routes both the press and the reply here (also Diagnostics).
pub fn watcher(locale: &str, m: &Message, data: &Data, out: &mut Vec<Effect>) {
    match m {
        Message::Press("start") if data.busy.start() => {
            out.push(Effect::Starting);
            out.push(Effect::Call(
                "start",
                Call {
                    mode: Mode::Once,
                    ..Call::read("start-watcher")
                },
                Work::Read,
            ))
        }
        Message::Reply("start", Ok(Reply::Ok(map))) => {
            let detail = match object(map, "result").and_then(|m| text(m, "state")) {
                Some("running" | "already-running") => None,
                Some("exited") => Some("start.exited"),
                _ => Some("start.unconfirmed"),
            };
            out.push(Effect::Started(detail))
        }
        Message::Reply("start", a) => {
            out.push(Effect::Started(None));
            let mut body = word(locale, "start.failed");
            if let Ok(Reply::Refused(r)) = a
                && let Some(s) = r.error.as_str()
            {
                body.push_str("\r\n\r\n");
                body.push_str(s)
            }
            out.push(say(locale, "failed", body, None))
        }
        _ => {}
    }
}
