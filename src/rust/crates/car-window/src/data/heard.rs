//! Which status is news. A redrawn list or a read without a status brings none, and what is known stands.
use super::{Data, Read};
use car_surface::wire::StatusSnapshot;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Heard {
    /// How many statuses have come to stand as the window's own.
    pub status: u64,
    /// How often an open Settings page has asked, and what it was last told, with which of its questions that answers.
    pub asked: u64,
    pub poll: Option<(u64, StatusSnapshot)>,
}
impl Heard {
    pub fn stated(&mut self) {
        self.status += 1;
        self.poll = None
    }
    pub fn polled(&mut self, status: StatusSnapshot) {
        self.poll = Some((self.asked, status))
    }
}

/// The reads of Diagnostics that go out again while an earlier one is still under way: which was asked for when. What is
/// shown is never replaced by the answer of an earlier question.
#[derive(Default)]
pub(super) struct Order {
    serial: u64,
    first: HashMap<Read, u64>,
    shown: HashMap<Read, u64>,
}
impl Order {
    /// The name `r` goes out under.
    pub fn asked(&mut self, r: Read, under_way: bool) -> Read {
        let again = match r {
            Read::Plugin => Read::PluginAt,
            Read::Access => Read::AccessAt,
            Read::Host => Read::HostAt,
            _ => return r,
        };
        self.serial += 1;
        if under_way {
            return again(self.serial);
        }
        self.first.insert(r, self.serial);
        r
    }
    /// What an answer is to, and the number of its question.
    pub fn answered(&self, r: Read) -> (Read, u64) {
        match r {
            Read::PluginAt(n) => (Read::Plugin, n),
            Read::AccessAt(n) => (Read::Access, n),
            Read::HostAt(n) => (Read::Host, n),
            _ => (r, self.first.get(&r).copied().unwrap_or_default()),
        }
    }
    pub fn old(&self, r: Read, number: u64) -> bool {
        self.shown.get(&r).is_some_and(|shown| number < *shown)
    }
    pub fn show(&mut self, r: Read, number: u64) {
        if number > 0 {
            self.shown.insert(r, number);
        }
    }
}
impl Data {
    // These reads can outlive their batch's Compatibility reply.
    pub(crate) fn diagnostics(&mut self) {
        if self.loading(Read::Compatibility) {
            return;
        }
        for r in [Read::Plugin, Read::Access, Read::Host, Read::Compatibility] {
            self.ask(r)
        }
    }
}

#[test]
fn a_later_answer_stands_whatever_order_they_end_in() {
    let answer = |app: &str| {
        let raw = format!(r#"{{"ok":true,"result":{{"app":"{app}"}}}}"#);
        super::tests::good(&raw)
    };
    for reversed in [false, true] {
        let mut d = Data::default();
        d.diagnostics();
        d.complete(Read::Compatibility, super::tests::good(r#"{"ok":true}"#), 0);
        d.diagnostics();
        let asked: Vec<_> = d
            .drain()
            .into_iter()
            .filter(|(_, call)| call.command == "host-app")
            .map(|(read, _)| read)
            .collect();
        assert_eq!(asked.len(), 2);
        let mut ends = [(asked[0], "outside"), (asked[1], "inside")];
        if reversed {
            ends.reverse()
        }
        for (read, app) in ends {
            d.complete(read, answer(app), 1);
        }
        let shown = &d.results[&Read::Host];
        assert_eq!(crate::display::text(shown, "app"), Some("inside"));
        assert!(!d.loading(Read::Host));
    }
}
