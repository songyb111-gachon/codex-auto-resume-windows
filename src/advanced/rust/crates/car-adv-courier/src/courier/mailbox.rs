//! A bot's messages read through replies of a bounded length, for whoever reads them: the resident's poll and a pairing.
//!
//! A reply past `http::MAX_REPLY` is cut and cannot be read. The next one asks for half as many messages, down to one, and
//! one that alone still cannot be read is passed over by its update_id. Anyone may send a bot long messages: after
//! [`CUT_WAITS`] cut replies they cost no more waits, and no more is asked for than went through, until none is left.

use car_machine::json::Map;

use crate::courier::http;
use crate::courier::telegram::AFTER_FAILURE;
use crate::state::py::small;
use crate::state::sql;

pub const CUT_WAITS: usize = 2;

/// What a reply that cannot be read leaves to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// The next read asks for fewer.
    Fewer,
    /// The one message asked for is passed over: its update_id.
    PassOver(i64),
    /// One was asked for, and the reply does not say which it is.
    Stuck,
}

/// How many messages a read asks for: `most`, and fewer while replies come cut.
pub struct Mailbox {
    most: i64,
    limit: i64,
    /// The replies cut at the limit since a read brought nothing.
    pub cut: usize,
}

impl Mailbox {
    pub fn new(most: i64) -> Mailbox {
        Mailbox {
            most,
            limit: most,
            cut: 0,
        }
    }

    pub fn limit(&self) -> i64 {
        self.limit
    }

    /// A reply was read; `nothing`, it held no message.
    pub fn read(&mut self, nothing: bool) {
        if nothing {
            self.cut = 0;
        }
        self.widen();
    }

    fn widen(&mut self) {
        if self.cut <= CUT_WAITS {
            self.limit = self.most;
        }
    }

    /// A reply asked for from `offset` cannot be read.
    pub fn unread(&mut self, offset: i64, reply: &[u8]) -> Unread {
        if reply.len() >= http::MAX_REPLY {
            self.cut += 1;
        }
        if self.limit > 1 {
            self.limit /= 2;
            return Unread::Fewer;
        }
        self.widen();
        first_update_id(reply)
            .filter(|first| (offset..i64::MAX).contains(first))
            .map_or(Unread::Stuck, Unread::PassOver)
    }

    /// The seconds to wait after such a reply; `goes_on`, the next read does not ask for the same again.
    pub fn wait(&self, reply: &[u8], goes_on: bool) -> f64 {
        if goes_on && reply.len() >= http::MAX_REPLY && self.cut > CUT_WAITS {
            0.0
        } else {
            AFTER_FAILURE
        }
    }
}

/// The updates of `found` that are new from `from` on, each once, and the place after them. One below that place was
/// read before, and one without a usable update_id could come again and again: neither is among them.
pub fn unseen(found: &[Map], from: i64) -> (Vec<&Map>, i64) {
    let mut numbers = Vec::new();
    let new = |update: &&Map| {
        let number = small(sql::get(update, "update_id"));
        let new = number.filter(|each| (from..i64::MAX).contains(each) && !numbers.contains(each));
        numbers.extend(new);
        new.is_some()
    };
    let updates = found.iter().filter(new).collect();
    (updates, numbers.iter().max().map_or(from, |last| last + 1))
}

/// `UPDATE_ID.search(reply)`: the first `"update_id": N` after `{` or `,` (N of 1 to 19 digits), as a number.
pub fn first_update_id(reply: &[u8]) -> Option<i64> {
    let key = b"\"update_id\"";
    let mut at = 0;
    while at < reply.len() {
        if reply[at] == b'{' || reply[at] == b',' {
            let mut cursor = at + 1;
            while cursor < reply.len() && is_regex_space(reply[cursor]) {
                cursor += 1;
            }
            if reply[cursor..].starts_with(key) {
                cursor += key.len();
                while cursor < reply.len() && is_regex_space(reply[cursor]) {
                    cursor += 1;
                }
                if reply.get(cursor) == Some(&b':') {
                    cursor += 1;
                    while cursor < reply.len() && is_regex_space(reply[cursor]) {
                        cursor += 1;
                    }
                    let start = cursor;
                    while cursor < reply.len()
                        && reply[cursor].is_ascii_digit()
                        && cursor - start < 19
                    {
                        cursor += 1;
                    }
                    if cursor > start {
                        let digits = std::str::from_utf8(&reply[start..cursor]).ok()?;
                        return digits.parse::<i64>().ok().or(Some(i64::MAX));
                    }
                }
            }
        }
        at += 1;
    }
    None
}

/// `\s` of a bytes pattern: ASCII white space.
fn is_regex_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}
