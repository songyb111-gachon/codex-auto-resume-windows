use super::*;
pub(crate) fn prefix<'a>(
    locale: &str,
    typed: &str,
    from: Option<usize>,
    count: usize,
    word: impl Fn(usize) -> &'a str,
) -> Option<usize> {
    let initial = typed.chars().next()?;
    let repeated = typed
        .chars()
        .all(|c| c.to_uppercase().eq(initial.to_uppercase()));
    let wanted = if repeated {
        &typed[..initial.len_utf8()]
    } else {
        typed
    };
    let start = from.map_or(0, |i| i + usize::from(repeated));
    (0..count)
        .map(|i| (i + start) % count)
        .find(|&i| car_platform::ui::popup::starts(locale, word(i), wanted))
}
impl List {
    pub fn focused(&self) -> Option<&Row> {
        self.rows.get(self.focused?)
    }
    pub fn letter(&mut self, at: Where<'_>, ch: char) -> Option<Event> {
        if ch.is_control() || self.wait.waiting() || !self.touch.is_ready() {
            return None;
        }
        if at.clock.now().saturating_sub(self.last) >= self.search_timeout {
            self.search.clear()
        }
        self.search.push(ch);
        self.last = at.clock.now();
        let i = prefix(
            &self.locale,
            &self.search,
            self.focused,
            self.rows.len(),
            |i| self.rows[i].first(),
        )?;
        self.choose(at, i)
    }
    fn walk(&mut self, at: Where<'_>, i: usize, focus_only: bool) -> Option<Event> {
        self.search.clear();
        if !focus_only {
            return self.choose(at, i);
        }
        if self.touch.is_ready() && !self.wait.waiting() && i < self.rows.len() {
            self.focused = Some(i);
            self.show(at, i);
            self.rehit(at);
        }
        None
    }
    /// Single selection. Shift moves the selection, Ctrl walks focus.
    pub fn modified(&mut self, at: Where<'_>, k: Key, ctrl: bool, shift: bool) -> Option<Event> {
        if !self.touch.is_ready() || self.wait.waiting() {
            return None;
        }
        let last = self.rows.len().checked_sub(1)?;
        let i = match k {
            Key::Left | Key::Right => {
                self.wheel(
                    at,
                    if k == Key::Right { 120 } else { -120 },
                    Wheel::Lines(1),
                    true,
                );
                return None;
            }
            Key::End => last,
            Key::Home => 0,
            Key::Down => self.focused.map_or(0, |i| (i + 1).min(last)),
            Key::Up => self.focused.unwrap_or(0).saturating_sub(1),
            Key::Space if ctrl && self.focused == self.selected && self.selected.is_some() => {
                self.selected = None;
                return Some(Event::Cleared);
            }
            Key::Space => self.focused?,
            _ => return None,
        };
        self.walk(at, i, ctrl && !shift && k != Key::Space)
    }
    pub fn page(&mut self, at: Where<'_>, forward: bool) -> Option<Event> {
        self.page_with(at, forward, false)
    }
    pub fn page_with(&mut self, at: Where<'_>, forward: bool, focus_only: bool) -> Option<Event> {
        let v = self.view(at);
        let n = self.bars.borrow()[0].extents().viewport as usize;
        let last = self.rows.len().checked_sub(1)?;
        let i = self.focused.unwrap_or(0);
        let edge = (v.first + n - 1).min(last);
        let to = if forward {
            if i < edge {
                edge
            } else {
                (i + n.saturating_sub(1).max(1)).min(last)
            }
        } else if i > v.first {
            v.first
        } else {
            i.saturating_sub(n.saturating_sub(1).max(1))
        };
        self.walk(at, to, focus_only)
    }
    /// Vertical SCROLLINFO counts rows, horizontal SCROLLINFO pixels.
    pub fn wheel(&mut self, at: Where<'_>, delta: i32, wheel: Wheel, across: bool) -> bool {
        if !self.touch.is_ready() {
            return false;
        }
        self.view(at);
        let b = &mut self.bars.get_mut()[usize::from(across)];
        if !b.extents().overflows() {
            return false;
        }
        let delta = if across && at.flow == Flow::LeftToRight {
            delta.saturating_neg()
        } else {
            delta
        };
        let unit = if across {
            (self.char_width * at.scale).round_ties_even().max(1.) as i32
        } else {
            1
        };
        let offset = b.extents().wheel(delta, wheel, unit);
        b.jump(b.target().saturating_add(offset));
        self.rehit(at);
        true
    }
}
