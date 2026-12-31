//! What a message or a reply of Telegram says: a command and its task, the messages of a reply, the first one's place.

use super::*;
use crate::courier::remote::field;
use crate::state::py::small;

/// `str.split()` of a Python text: on runs of Unicode white space.
pub(super) fn py_split(text: &str) -> Vec<&str> {
    text.split(car_machine::chars::is_space)
        .filter(|part| !part.is_empty())
        .collect()
}

/// The number a sendMessage's reply says the message sent has in its chat, where it says one: a later message's is
/// greater, whoever wrote it.
pub(super) fn number_sent(reply: &[u8]) -> Option<i64> {
    let found = crate::courier::feed::loads_bytes(reply).ok().flatten()?;
    small(field(field(&found, "result"), "message_id"))
}

/// The messages of the updates in `found` that are new from `from` on, each once, and the place after them. One below
/// that place was read before, and one without a usable update_id could come again and again: neither is among them.
pub(super) fn unseen(found: &[Map], from: i64) -> (Vec<&Value>, i64) {
    let mut numbers = Vec::new();
    let mut messages = Vec::new();
    for update in found {
        let number = small(sql::get(update, "update_id"));
        let new = number.filter(|each| (from..i64::MAX).contains(each) && !numbers.contains(each));
        if let Some(new) = new {
            numbers.push(new);
            messages.push(sql::get(update, "message"));
        }
    }
    (messages, numbers.iter().max().map_or(from, |last| last + 1))
}

impl Poller {
    /// A reply that cannot be read, asked for from `offset`: what [`Mailbox`] says comes next. The seconds to wait before
    /// it - none past [`CUT_WAITS`] replies cut at the limit, or a run of a stranger's long messages holds the paired
    /// chat's commands until they are too old.
    pub(super) fn unread(
        &mut self,
        kept: (&str, &Value),
        offset: i64,
        reply: &[u8],
    ) -> Result<f64, crate::state::Error> {
        let goes_on = match self.mailbox.unread(offset, reply) {
            Unread::Fewer => true,
            Unread::PassOver(first) => self.keep_offset(kept, offset, first + 1)?,
            Unread::Stuck => false,
        };
        Ok(self.mailbox.wait(reply, goes_on))
    }

    /// Whether `message` is `chat`'s, and neither too old nor too far ahead by this PC's clock as it is now.
    fn fresh(&self, message: &Value, chat: &Value) -> bool {
        let sender = small(field(field(message, "chat"), "id"));
        let age = small(field(message, "date")).map(|at| (self.clock)() - at as f64);
        sender.is_some()
            && sender == small(chat)
            && age.is_some_and(|age| -(AHEAD as f64) <= age && age <= FRESH as f64)
    }

    /// The new messages one read brought, each answered in its turn; whether any was ignored.
    ///
    /// `task N` is a place on the last list its sender could have seen: one sent before this read began - so a list sent
    /// here counts from the next read on, and after it a task needs a fresh one - and before the command was written, as
    /// the two messages' numbers in the chat say.
    pub(super) fn obey(&mut self, token: &str, chat: &Value, messages: &[&Value]) -> bool {
        let mut ignored = false;
        let mut sent = None;
        for &message in messages {
            if !self.fresh(message, chat) {
                ignored = true;
                continue;
            }
            if !self.stands(token, chat) {
                break;
            }
            self.keep_name(token, chat, field(message, "chat"));
            let text = field(message, "text");
            if self.elsewhere(token, text) {
                continue;
            }
            // asking a bot its own name can take as long as any request does
            if !self.stands(token, chat) {
                break;
            }
            if !self.fresh(message, chat) {
                ignored = true;
                continue;
            }
            self.offered = None;
            self.listed = self
                .listed
                .take()
                .filter(|listed| listed.token == token && small(&listed.chat) == small(chat));
            let written = small(field(message, "message_id"));
            let unseen = self.listed.take_if(|listed| {
                matches!((written, listed.message), (Some(written), Some(list)) if written < list)
            });
            let said = self.answer(text);
            if unseen.is_some() {
                self.listed = unseen;
            }
            let offered = self.offered.take();
            let before = match offered {
                Some(_) => self.listed.take(),
                None => None,
            };
            let replied = self.reply(token, chat, &said);
            if let Some((snapshot, shown)) = offered {
                sent = match replied {
                    Ok(message) => Some(Listed {
                        token: token.to_owned(),
                        chat: chat.clone(),
                        snapshot,
                        shown,
                        message,
                    }),
                    Err(_) => sent.or(before),
                };
            }
        }
        if sent.is_some() {
            self.listed = sent;
        }
        ignored
    }
}

/// `parse(text)`: (command, `task N` or None) of a message's text, or (None, None) for anything that is not one.
pub fn parse(text: &Value) -> (Option<&'static str>, Option<String>) {
    let Value::Str(raw) = text else {
        return (None, None);
    };
    if raw.code_points().count() > MAX_TEXT {
        return (None, None);
    }
    let text = address::text_of(text).unwrap_or_default();
    let words = py_split(car_machine::chars::strip(&text));
    let Some(first) = words.first() else {
        return (None, None);
    };
    let command = first.split('@').next().unwrap_or("").to_lowercase();
    let Some((name, _)) = COMMANDS.iter().find(|(name, _)| *name == command) else {
        return (None, None);
    };
    let mut rest: Vec<&str> = words[1..].to_vec();
    if !TAKES_TASK.contains(name) {
        return if rest.is_empty() {
            (Some(name), None)
        } else {
            (None, None)
        };
    }
    if rest.len() == 2 && rest[0].to_lowercase() == "task" {
        rest.remove(0);
    }
    if rest.len() == 1 {
        let number = rest[0];
        if number.is_ascii()
            && !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && !number.starts_with('0')
            && number.len() <= 4
        {
            return (Some(name), Some(format!("task {number}")));
        }
    }
    (None, None)
}

/// `readable(reply)`: the updates of a getUpdates reply, or None for a reply that cannot be read as one. `Err` is the
/// RecursionError of a reply nested too deep.
pub fn readable(reply: &[u8]) -> Result<Option<Vec<Map>>, ()> {
    channels::readable(reply)
}
