//! Paragraphs keep their DirectWrite layouts even after Typesetter's shared
//! shelf evicts them. Offsets and positions are outside the cached paragraph.
use super::{Editor, model::units};
use car_platform::ui::{
    Drawn, Point, Rect,
    text::{Fit, Paragraph, Reading, Setting, Style, Typesetter},
};
use std::{collections::HashMap, rc::Rc};

pub(super) struct Block {
    pub content: std::cell::OnceCell<Rc<crate::access::Content>>,
    pub start: usize,
    pub top: f32,
    pub len: usize,
    pub text: Rc<Paragraph>,
}

#[derive(Default)]
pub(super) struct Layout {
    bytes: usize,
    key: Option<(&'static str, Reading, f32, Setting)>,
    pub blocks: Vec<Block>,
    pub height: f32,
    pub room: Rect,
    pub dx: f32,
    pub dy: f32,
    #[cfg(test)]
    made: usize,
}
impl Layout {
    pub fn rtl(&self) -> bool {
        self.key.is_some_and(|k| k.1 == Reading::RightToLeft)
    }
    pub(super) fn set(
        &mut self,
        s: &str,
        t: &Typesetter,
        setting: Setting,
        log: bool,
        overflow: Option<f32>,
    ) -> Drawn<()> {
        let key = (t.face(), t.reading(), t.scale(), setting);
        // Between loads a log can only grow. Keep even the position table.
        // A full-width trial already taller than the viewport needs no more lines.
        if log
            && self.key == Some(key)
            && let Some(last) = self.blocks.last()
        {
            if self.bytes == s.len() || overflow.is_some_and(|h| self.height > h) {
                return Ok(());
            }
            let suffix = &s[self.bytes..];
            let (from, mut start, mut top, keep) = if suffix.starts_with('\n') {
                (
                    self.bytes + 1,
                    last.start + last.len + 1,
                    self.height,
                    self.blocks.len(),
                )
            } else {
                (
                    self.bytes - last.text.text().len(),
                    last.start,
                    last.top,
                    self.blocks.len() - 1,
                )
            };
            let mut added = Vec::new();
            for line in s[from..].split('\n') {
                #[cfg(test)]
                {
                    self.made += 1;
                }
                let text = t.paragraph(line, &setting)?;
                let len = units(line);
                let height = text.extent().height;
                added.push(Block {
                    start,
                    top,
                    len,
                    text,
                    content: Default::default(),
                });
                start += len + 1;
                top += height;
            }
            self.blocks.truncate(keep);
            self.blocks.extend(added);
            self.height = top;
            self.bytes = s.len();
            return Ok(());
        }
        let mut kept = HashMap::new();
        if self.key == Some(key) {
            for b in &self.blocks {
                kept.insert(b.text.text(), b);
            }
        }
        let mut next = Vec::new();
        let (mut start, mut top) = (0, 0.);
        for line in s.split('\n') {
            let (text, len) = if let Some(b) = kept.get(line) {
                (b.text.clone(), b.len)
            } else {
                #[cfg(test)]
                {
                    self.made += 1;
                }
                (t.paragraph(line, &setting)?, units(line))
            };
            let height = text.extent().height;
            let content = kept
                .get(line)
                .map(|b| b.content.clone())
                .unwrap_or_default();
            next.push(Block {
                content,
                start,
                top,
                len,
                text,
            });
            start += len + 1;
            top += height;
        }
        self.bytes = s.len();
        self.key = Some(key);
        self.height = top;
        self.blocks = next;
        Ok(())
    }
    pub fn block(&self, pos: usize) -> &Block {
        &self.blocks[self
            .blocks
            .partition_point(|b| b.start <= pos)
            .saturating_sub(1)]
    }
    pub fn at(&self, b: &Block) -> Point {
        Point::new(self.room.x - self.dx, self.room.y + b.top - self.dy)
    }
    pub fn caret(&self, pos: usize, up: bool) -> Drawn<Rect> {
        let b = self.block(pos);
        let origin = self.at(b);
        Ok(b.text
            .caret((pos - b.start).min(b.len), up)?
            .moved(origin.x, origin.y))
    }
    pub fn hit(&self, p: Point) -> Drawn<(usize, bool)> {
        let y = p.y - self.room.y + self.dy;
        let b = &self.blocks[self
            .blocks
            .partition_point(|b| b.top <= y)
            .saturating_sub(1)];
        let at = self.at(b);
        let (index, up) = b.text.hit(Point::new(p.x - at.x, p.y - at.y))?;
        Ok((b.start + index, up))
    }
    pub fn scroll(&mut self, to: f32) -> bool {
        let old = self.dy;
        self.dy = to.clamp(0., (self.height - self.room.h).max(0.));
        old != self.dy
    }
}
impl Editor {
    /// Before dispatch and paint, in client DIPs. Returns the scrolled caret.
    pub fn arrange(&self, t: &Typesetter, style: Style, room: Rect) -> Drawn<Rect> {
        self.scale.set(t.scale());
        let mut l = self.layout.borrow_mut();
        let setting = Setting {
            room: room.w.max(1.),
            fit: if self.field.multiline() {
                Fit::Words
            } else {
                Fit::Line
            },
            ..Setting::line(style)
        };
        let changed = l.room != room || l.key != Some((t.face(), t.reading(), t.scale(), setting));
        l.set(
            &self.display(),
            t,
            setting,
            self.field.kind == super::Kind::Log,
            None,
        )?;
        l.room = room;
        let dy = l.dy;
        l.scroll(dy);
        let pos = self.visible_cursor();
        let up = self.sel.upstream;
        if self.follow.replace(false) || changed {
            let r = l.caret(pos, up)?;
            let dy = l.dy + (r.end_y() - room.end_y()).max(0.) + (r.y - room.y).min(0.);
            l.scroll(dy);
            if !self.field.multiline() {
                let width = l.blocks[0].text.extent().width;
                if width <= room.w {
                    l.dx = 0.;
                }
                let r = l.caret(pos, up)?;
                l.dx += (r.x - room.end_x() + 1.).max(0.) + (r.x - room.x).min(0.);
            }
        }
        l.caret(pos, up)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        edit::{Field, Kind, TextField},
        theme::{Role, TextSize},
    };
    use car_platform::ui::Drawing;
    #[test]
    fn one_more_log_paragraph_costs_one_layout_even_after_eviction() {
        let t = Typesetter::new(&Drawing::new().unwrap(), "ko", Reading::LeftToRight);
        let mut e = Editor::new(Field::new(Kind::Log, "log"));
        e.load(
            &(0..1100)
                .map(|n| format!("로그 {n}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let style = Role::Body.style(TextSize::default());
        let room = Rect::new(0., 0., 240., 80.);
        e.arrange(&t, style, room).unwrap();
        e.append("\n끝");
        e.arrange(&t, style, room).unwrap();
        assert_eq!(e.layout.borrow().made, 1101);
        t.set_scale(1.5);
        e.arrange(&t, style, room).unwrap();
        assert_eq!(e.layout.borrow().made, 2202);
    }
}
