//! Keep the log's editor (including a selection or a scrolled position)
//! through step changes. Only the pixels of a leaving log remain, in its
//! own place. It stops taking input immediately.
use crate::log::Log as Editor;
use crate::{view::View, window::Action};
use car_platform::ui::Rect;
use car_ui::{
    clock::{Clock, Glide, TRANSITION},
    edit::{Field, Kind},
    theme::Token,
    tree::{Change, Paint, Widget},
};

pub(crate) struct Reveal {
    amount: Glide<f32>,
    leaving: Option<(Editor, Rect)>,
}
impl Reveal {
    pub fn new(v: &View) -> Self {
        Self {
            amount: Glide::at(if v.node(Action::Log).is_some() {
                1.
            } else {
                0.
            }),
            leaving: None,
        }
    }
    pub fn refit(&mut self, c: &Clock, old: &mut View, next: &mut View) {
        if old.page != next.page || old.room.scale != next.room.scale {
            *self = Self::new(next);
            return;
        }
        let shown = next.node(Action::Log);
        if let Some(id) = old.node(Action::Log) {
            let at = old.tree.rect(id);
            old.tree.change::<Editor>(id, |e| {
                if let Some(dest) = shown {
                    next.tree.change::<Editor>(dest, |fresh| {
                        std::mem::swap(e, fresh);
                        Some(Change::Look)
                    });
                } else {
                    let editor = std::mem::replace(e, Editor::new(Field::new(Kind::Log, "")));
                    self.leaving = Some((editor, at))
                }
                None
            });
        }
        if shown.is_some() {
            self.leaving = None
        }
        self.amount
            .go(c, if shown.is_some() { 1. } else { 0. }, TRANSITION);
    }
    pub fn paint(&self, v: &mut View, p: &Paint<'_, '_>) {
        let opacity = self.amount.value(p.clock);
        let at = if let Some((e, r)) = &self.leaving {
            if opacity <= 0. {
                return;
            }
            e.paint(p, *r);
            *r
        } else if let Some(id) = v.node(Action::Log) {
            if opacity >= 1. {
                return;
            }
            v.tree.rect(id)
        } else {
            return;
        };
        p.painter
            .fill(at, p.skin.colour(Token::Card).at(f64::from(1. - opacity)));
        v.tree.mark_area(at);
    }
    pub fn settle(&mut self, c: &Clock) {
        if !self.amount.moves(c) {
            self.leaving = None
        }
    }
}
