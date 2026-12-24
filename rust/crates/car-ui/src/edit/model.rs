//! Clean UTF-16 offsets throughout, including selection direction across a wrap.
use super::{Editor, Kind};
use car_platform::ui::text::breaks;
use std::ops::Range;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub caret: usize,
    pub upstream: bool,
}
impl Selection {
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
}

#[derive(Default, Clone, Debug, PartialEq)]
pub(super) struct History {
    undo: Vec<(String, Selection)>,
    redo: Vec<(String, Selection)>,
    pub(super) typing: bool,
}

pub(super) fn units(s: &str) -> usize {
    s.encode_utf16().count()
}
fn cost(s: &str) -> usize {
    units(s) + s.matches('\n').count()
}
pub(super) fn byte(s: &str, n: usize) -> usize {
    let mut i = 0;
    for (b, c) in s.char_indices() {
        if i >= n {
            return b;
        }
        i += c.len_utf16();
    }
    s.len()
}
pub(super) fn slice(s: &str, r: Range<usize>) -> &str {
    &s[byte(s, r.start)..byte(s, r.end)]
}
pub(super) fn stops(s: &str, word: bool) -> Vec<usize> {
    breaks(&s.encode_utf16().collect::<Vec<_>>(), word)
}
pub(super) fn snap(stops: &[usize], pos: usize) -> usize {
    stops[stops.partition_point(|&i| i < pos).min(stops.len() - 1)]
}
impl Editor {
    pub fn selection(&self) -> Selection {
        self.sel
    }
    pub fn select(&mut self, anchor: usize, caret: usize) {
        let all = stops(&self.value, false);
        self.sel = Selection {
            anchor: snap(&all, anchor),
            caret: snap(&all, caret),
            upstream: false,
        };
        self.history.typing = false;
        self.caret_on = true;
        self.goal = None;
        self.follow.set(true);
    }
    pub fn selected(&self) -> Option<&str> {
        (self.field.kind != Kind::Password).then(|| slice(&self.value, self.sel.range()))
    }
    pub fn append(&mut self, text: &str) {
        if self.field.kind == Kind::Log {
            self.value.push_str(&self.field.clean(text));
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }
    pub fn undo(&mut self, redo: bool) -> bool {
        self.history.typing = false;
        let (from, to) = if redo {
            (&mut self.history.redo, &mut self.history.undo)
        } else {
            (&mut self.history.undo, &mut self.history.redo)
        };
        let Some((text, sel)) = from.pop() else {
            return false;
        };
        to.push((
            std::mem::replace(&mut self.value, text),
            std::mem::replace(&mut self.sel, sel),
        ));
        self.follow.set(true);
        self.goal = None;
        true
    }
    pub fn insert(&mut self, input: &str) -> bool {
        self.replace(input, false, self.sel.range())
    }
    pub(super) fn replace(&mut self, input: &str, typing: bool, range: Range<usize>) -> bool {
        if !self.field.writable() {
            return false;
        }
        let mut s = self.field.clean(input);
        let start = byte(&self.value, range.start);
        let end = byte(&self.value, range.end);
        let room = self
            .field
            .limit
            .saturating_sub(cost(&self.value[..start]) + cost(&self.value[end..]));
        if cost(&s) > room {
            let data: Vec<_> = s.encode_utf16().collect();
            let mut fit = 0;
            let mut used = 0;
            for i in breaks(&data, false).into_iter().skip(1) {
                used += i - fit + data[fit..i].iter().filter(|&&u| u == 10).count();
                if used > room {
                    break;
                }
                fit = i;
            }
            s.truncate(byte(&s, fit));
        }
        if s.is_empty() && (!input.is_empty() || range.is_empty()) {
            return false;
        }
        if self.field.kind == Kind::Number {
            let mut draft = self.value.clone();
            draft.replace_range(start..end, &s);
            if !draft
                .strip_prefix('-')
                .unwrap_or(&draft)
                .bytes()
                .all(|c| c.is_ascii_digit())
            {
                return false;
            }
        }
        let h = &mut self.history;
        if self.field.kind != Kind::Password && !(typing && h.typing && range.is_empty()) {
            if h.undo.len() == 100 {
                h.undo.remove(0);
            }
            h.undo.push((self.value.clone(), self.sel));
        }
        h.redo.clear();
        self.value.replace_range(start..end, &s);
        let at = range.start + units(&s);
        self.select(at, at);
        self.history.typing = typing && range.is_empty();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Field, TextField};
    #[test]
    fn offsets_and_native_input_budget() {
        let mut e = Editor::new(Field::new(Kind::Multi, ""));
        e.field.limit = 8;
        assert!(e.insert("😀\r\n한e\u{301}🇰🇷"));
        assert_eq!(e.value(), "😀\n한e\u{301}");
        e.select(5, 1);
        assert_eq!(e.selected(), Some("\n한e\u{301}"));
        assert!(!e.insert("👩🏽‍💻"));
        assert!(e.insert("🇰🇷"));
        assert_eq!(e.value(), "😀🇰🇷");
        assert!(e.undo(false));
        assert_eq!(e.sel.anchor, 6);
        assert!(e.undo(true));
        assert_eq!(stops("한👩🏽‍💻", false), [0, 1, 8]);
    }
    #[test]
    fn typing_groups_and_the_last_hundred_steps() {
        let mut e = Editor::new(Field::new(Kind::Line, ""));
        for _ in 0..3 {
            e.replace("x", true, e.sel.range());
        }
        assert!(e.undo(false));
        assert_eq!(e.value(), "");
        for _ in 0..101 {
            e.insert("x");
        }
        for _ in 0..100 {
            assert!(e.undo(false));
        }
        assert_eq!(e.value(), "x");
        assert!(!e.undo(false));
        e.insert("z");
        assert!(!e.undo(true));
    }
    #[test]
    fn secrets_never_leave_and_logs_refuse_changes() {
        let mut e = Editor::new(Field::new(Kind::Password, ""));
        e.insert("abc");
        e.select(0, 3);
        assert_eq!(e.selected(), None);
        assert!(!e.undo(false));
        let mut e = Editor::new(Field::new(Kind::Log, ""));
        e.append("one");
        assert!(!e.insert("two"));
        assert_eq!(e.value(), "one");
    }
}
