//! A label with a W1 placeholder. One Wait per group, one sweep across the page.
use super::{Label, Wait};
use car_platform::ui::{Colour, Rect};
use car_ui::{
    layout::{Flow, Measuring, Widths},
    paint::Skin,
    skeleton,
    tree::{Paint, Widget},
};
use std::{cell::RefCell, rc::Rc};
pub struct Fact {
    pub label: Label,
    pub wait: Rc<RefCell<Wait>>,
    pub width: f32,
}
impl Widget for Fact {
    fn name(&self) -> &str {
        self.label.name()
    }
    fn ink(&self, skin: &Skin) -> Option<Colour> {
        self.label.ink(skin)
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        if self.wait.borrow().waiting() {
            Widths {
                least: 0.,
                ideal: self.width,
            }
        } else {
            self.label.widths(m)
        }
    }
    fn height(&self, m: &Measuring<'_>, width: f32) -> f32 {
        self.label.height(m, width)
    }
    fn paint(&self, p: &Paint<'_, '_>, r: Rect) {
        let w = self.wait.borrow();
        let strength = w.strength(p.clock);
        if !w.waiting() {
            self.label.paint(p, r)
        }
        if strength > 0. {
            let h = skeleton::height(r.h, p.painter.scale());
            let width = r.w.min(self.width);
            let x = if p.flow == Flow::RightToLeft {
                r.end_x() - width
            } else {
                r.x
            };
            skeleton::bar(
                p,
                Rect {
                    x,
                    y: r.y + (r.h - h) / 2.,
                    w: width,
                    h,
                },
                w.window.unwrap_or(r),
                p.skin.colour(car_ui::theme::Token::Canvas),
                strength,
            )
        }
    }
}
