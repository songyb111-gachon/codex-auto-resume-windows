use super::{
    Editor, Kind,
    input::segment,
    model::{byte, units},
};
use car_platform::ui::ime::{Feed, Message};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Preedit {
    active: bool,
    pub(super) text: String,
    cursor: usize,
    attributes: Vec<u8>,
    clauses: Vec<usize>,
    late: Option<String>,
}
impl Editor {
    pub fn composing(&self) -> bool {
        self.compose.active
    }
    pub(super) fn preview(&self) -> Option<String> {
        if self.compose.text.is_empty() {
            return None;
        }
        let r = self.sel.range();
        let mut s = self.value.clone();
        s.replace_range(byte(&s, r.start)..byte(&s, r.end), &self.compose.text);
        Some(s)
    }
    pub(super) fn visible_cursor(&self) -> usize {
        if self.compose.text.is_empty() {
            self.sel.caret
        } else {
            self.sel.range().start + self.compose.cursor
        }
    }
    pub fn clauses(&self) -> Vec<(Range<usize>, u8)> {
        let mut runs = Vec::new();
        let base = self.sel.range().start;
        let p = &self.compose;
        let mut at = 0;
        let end = units(&p.text);
        for i in 1..=end {
            if i == end || p.attributes.get(i) != p.attributes.get(at) || p.clauses.contains(&i) {
                runs.push((
                    base + at..base + i,
                    p.attributes.get(at).copied().unwrap_or_default(),
                ));
                at = i;
            }
        }
        runs
    }
    pub fn finish(&mut self) {
        let old = std::mem::take(&mut self.compose);
        if !old.text.is_empty() {
            self.insert(&old.text);
            self.compose.late = Some(old.text);
        } else {
            self.compose.late = old.late
        }
        self.history.typing = false;
    }
    pub fn ime(&mut self, msg: Message) -> Option<Feed> {
        if !self.field.writable() || self.field.kind == Kind::Password {
            return None;
        }
        self.follow.set(true);
        match msg {
            Message::Confirm(r) => {
                if r.start > r.end || r.end > units(&self.value) {
                    return None;
                }
                self.select(r.start, r.end);
                return Some(Feed {
                    text: String::new(),
                    target: r,
                });
            }
            Message::Feed(reconvert) => {
                let mut target = self.sel.range();
                if reconvert && target.is_empty() {
                    target = segment(&self.value, target.start.saturating_sub(1));
                }
                return Some(Feed {
                    text: self.value.clone(),
                    target,
                });
            }
            Message::Start => {
                self.history.typing = false;
                self.compose = Preedit {
                    active: true,
                    ..Default::default()
                };
            }
            Message::Change(change) => {
                if let Some(s) = change.result {
                    let late = self.compose.late.take();
                    self.compose = Preedit::default();
                    if !s.is_empty() && late.as_ref() != Some(&s) {
                        self.insert(&s);
                    }
                }
                let p = &mut self.compose;
                if let Some(s) = change.preedit {
                    p.text = s;
                    p.active = true;
                    p.cursor = units(&p.text);
                    p.attributes.clear();
                    p.clauses.clear();
                }
                if let Some(x) = change.cursor {
                    p.cursor = x.min(units(&p.text));
                }
                if let Some(a) = change.attributes {
                    p.attributes = a;
                }
                if let Some(c) = change.clauses {
                    p.clauses = c;
                }
            }
            Message::Complete => self.finish(),
            Message::End => self.compose = Default::default(),
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Field, TextField};
    use car_platform::ui::ime::Update;
    #[test]
    fn result_alone_combined_cancel_and_delayed_completion() {
        let mut e = Editor::new(Field::new(Kind::Multi, ""));
        let result = |s: &str| {
            Message::Change(Update {
                result: Some(s.into()),
                ..Default::default()
            })
        };
        e.ime(result("한"));
        e.ime(Message::Start);
        e.ime(Message::Change(Update {
            preedit: Some("국어".into()),
            attributes: Some(vec![1, 2]),
            ..Default::default()
        }));
        assert_eq!(e.display(), "한국어");
        assert_eq!(e.clauses(), [(1..2, 1), (2..3, 2)]);
        e.ime(Message::End);
        assert_eq!(e.value(), "한");
        e.ime(Message::Change(Update {
            result: Some("국".into()),
            preedit: Some("어".into()),
            ..Default::default()
        }));
        e.finish();
        e.ime(result("어"));
        assert_eq!(e.value(), "한국어");
        assert_eq!(e.ime(Message::Feed(true)).unwrap().target, 0..3);
        e.ime(Message::Confirm(0..2));
        e.ime(result("韓國"));
        assert_eq!(e.value(), "韓國어");
    }
}
