//! SoftCallout and the shared SoftReveal entrance and departure.
use crate::{
    clock::{Clock, Glide, TRANSITION},
    controls::{
        exact,
        words::{Margin, Words},
    },
    layout::{Measuring, Widths},
    paint::{Body, Skin},
    theme::{Corner, Role, Token},
    tree::{Paint, Widget},
};
use car_brand::checkbox::LAYOUT;
use car_platform::ui::{Colour, Rect, text::Align};

pub struct Reveal(Glide<f32>);
impl Default for Reveal {
    fn default() -> Self {
        Self(Glide::at(1.))
    }
}
impl Reveal {
    /// A part built with the page starts fully visible. Call after layout for
    /// a part appearing later, or before removing it for a departure.
    pub fn enter(&mut self, clock: &Clock) {
        self.0.jump(0.);
        self.0.go(clock, 1., TRANSITION)
    }
    pub fn leave(&mut self, clock: &Clock) {
        self.0.go(clock, 0., TRANSITION)
    }
    pub fn opacity(&self, clock: &Clock) -> f32 {
        self.0.value(clock)
    }
}
pub struct Callout {
    words: Words,
    pub reveal: Reveal,
}
fn dimensions(scale: f32) -> [f32; 5] {
    let pad = LAYOUT.at("callout_pad").list();
    let x = pad[1].f() as f32;
    let badge = LAYOUT.at("callout_badge").f() as f32;
    let gap = LAYOUT.at("callout_gap").f() as f32;
    [x, pad[0].f() as f32, badge, x + badge + gap, x].map(|n| exact(n, scale))
}
impl Callout {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            words: Words::new(text, Role::Body, Align::Start, Margin::Kept),
            reveal: Reveal::default(),
        }
    }
}
impl Widget for Callout {
    fn name(&self) -> &str {
        self.words.text()
    }
    fn ink(&self, skin: &Skin) -> Option<Colour> {
        Some(skin.colour(Token::Ink))
    }
    fn ground(&self, skin: &Skin) -> Option<Colour> {
        Some(skin.colour(if skin.theme().is_contrast() {
            Token::Card
        } else {
            Token::AccentSoft
        }))
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        let [_, _, _, before, after] = dimensions(m.scale);
        let w = self.words.widths(m);
        Widths {
            least: w.least + before + after,
            ideal: w.ideal + before + after,
        }
    }
    fn height(&self, m: &Measuring<'_>, width: f32) -> f32 {
        let [_, top, badge, before, after] = dimensions(m.scale);
        let room = (width - before - after).max(1. / m.scale);
        self.words.extent(m, room).height.max(badge) + 2. * top
    }
    fn paint(&self, w: &Paint<'_, '_>, r: Rect) {
        let s = w.painter.scale();
        let [x, y, badge, before, after] = dimensions(s);
        let height = match w.setter.font_height(Role::Body.style(w.text)) {
            Ok(h) => h,
            Err(e) => return w.painter.fail(e),
        };
        let at = |rect| w.flow.place(rect, r.w).moved(r.x, r.y);
        let circle = at(Rect::new(x, y + (height - badge) / 2., badge, badge));
        let text = at(Rect::new(
            before,
            y,
            (r.w - before - after).max(1. / s),
            (r.h - 2. * y).max(0.),
        ));
        let c = |t| w.skin.colour(t);
        w.painter.faded(self.reveal.opacity(w.clock), |p| {
            w.skin.body(
                p,
                r,
                Body {
                    corner: Corner::Control,
                    fill: self.ground(w.skin).unwrap(),
                    edge: if w.skin.theme().is_contrast() {
                        c(Token::Line)
                    } else {
                        Colour::default()
                    },
                    depth: None,
                },
            );
            p.fill_circle(circle.centre(), badge / 2., c(Token::Accent));
            Words::new("i", Role::Heading, Align::Centre, Margin::None).draw_line(
                w,
                circle,
                Role::Heading,
                c(Token::OnAccent),
            );
            self.words.draw_down(w, text, c(Token::Ink));
        });
    }
}
/// SoftThumb. An already decoded image, at its own pixel size in a well.
pub struct Thumb {
    pub name: String,
    pub image: Option<std::rc::Rc<car_platform::ui::painter::Stamp>>,
}
impl Widget for Thumb {
    fn name(&self) -> &str {
        &self.name
    }
    fn said(&self) -> crate::access::Said<'_> {
        crate::access::Said::new(crate::access::Role::Image, &self.name)
    }
    fn paint(&self, w: &Paint<'_, '_>, rect: Rect) {
        let p = w.painter;
        w.skin.well(p, rect, Corner::Control, false);
        let Some(image) = &self.image else { return };
        let edge = crate::theme::hairline(p.scale());
        let theme = w.skin.theme();
        let radius = theme.radius(Corner::Control, rect.w.min(rect.h));
        let path = crate::paint::shape::outline(
            rect.grown(-edge),
            (radius - edge).max(0.),
            theme.smoothing(),
        );
        if let Some(clip) = crate::controls::curve(w, &path) {
            let outer = p.pixels(rect);
            let (width, height) = image.size();
            let (width, height) = (width as i32, height as i32);
            let bounds = car_platform::ui::Pixels::new(
                outer.x + (outer.w - width) / 2,
                outer.y + (outer.h - height) / 2,
                width,
                height,
            );
            p.within(&clip, |p| p.stamp(image, bounds))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_thumbnail_is_not_rescaled_or_stretched() {
        use crate::{
            clock::Motion,
            layout::Flow,
            theme::{Appearance, Design, Theme},
        };
        use car_platform::ui::{
            Drawing,
            painter::{Bitmap, Ground, Stamp},
            text::{Reading, Typesetter},
        };
        // AdvancedEditor.cs:918-924. 7 by 5 in 32 by 24 begins at (12,9).
        let drawing = Drawing::new().unwrap();
        let skin = Skin::new(&drawing, Theme::new(Appearance::Light, Design::Plain, None));
        let setter = Typesetter::new(&drawing, "en", Reading::LeftToRight);
        let clock = Clock::new(Motion::Nothing);
        let image = Stamp::new(7, 5, [1, 2, 3, 255].repeat(35), (0, 0), (0, 0)).unwrap();
        let thumb = Thumb {
            name: "Preview".into(),
            image: Some(std::rc::Rc::new(image)),
        };
        let mut bitmap = Bitmap::new(&drawing, 32, 24, 1., Ground::Opaque).unwrap();
        bitmap
            .draw(|painter| {
                thumb.paint(
                    &Paint {
                        painter,
                        skin: &skin,
                        setter: &setter,
                        clock: &clock,
                        flow: Flow::LeftToRight,
                        text: Default::default(),
                        ground: skin.colour(Token::Card),
                    },
                    Rect::new(0., 0., 32., 24.),
                )
            })
            .unwrap();
        let pixels = bitmap.pixels().unwrap();
        for (i, &p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(
                p == [1, 2, 3, 255],
                (12..19).contains(&(i % 32)) && (9..14).contains(&(i / 32))
            );
        }
    }
    #[test]
    fn badge_gap_and_reveal() {
        // SoftCallout.cs:40-41,126-129 and SoftDepth.cs:1034-1040.
        for s in [1., 1.25, 1.5, 2., 2.5] {
            assert_eq!(
                dimensions(s),
                [12., 10., 18., 12. + 18. + 10., 12.].map(|d| exact(d, s))
            );
        }
        let clock = Clock::new(crate::clock::Motion::All);
        let mut c = Callout::new("Message");
        assert_eq!(c.reveal.opacity(&clock), 1.);
        c.reveal.enter(&clock);
        assert_eq!(c.reveal.opacity(&clock), 0.);
        clock.tick(TRANSITION);
        assert_eq!(c.reveal.opacity(&clock), 1.);
        c.reveal.leave(&clock);
        clock.tick(TRANSITION * 2);
        assert_eq!(c.reveal.opacity(&clock), 0.);
    }
}
