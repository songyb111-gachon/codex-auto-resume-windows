//! Permit DirectWrite to wrap long identifiers, keeping UIA's string intact.
use car_platform::ui::{Colour, Rect, text::breaks};
use car_ui::{
    layout::{Measuring, Widths},
    paint::Skin,
    theme::{Role, Token},
    tree::{Label, Paint, Widget},
};

pub struct Prose(String, Label);
impl Prose {
    pub fn new(s: String, token: Token) -> Self {
        let mut display = String::with_capacity(s.len());
        for part in s.split_inclusive(char::is_whitespace) {
            if part.chars().count() <= 32 {
                display.push_str(part);
                continue;
            }
            let units: Vec<_> = part.encode_utf16().collect();
            let mut start = 0;
            for at in breaks(&units, false) {
                if at - start >= 24 && at < units.len() {
                    display.push_str(&String::from_utf16_lossy(&units[start..at]));
                    display.push('\u{200b}');
                    start = at;
                }
            }
            display.push_str(&String::from_utf16_lossy(&units[start..]));
        }
        Self(s, Label::new(display, Role::Body, token))
    }
}
impl Widget for Prose {
    fn name(&self) -> &str {
        &self.0
    }
    fn ink(&self, skin: &Skin) -> Option<Colour> {
        self.1.ink(skin)
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        self.1.widths(m)
    }
    fn height(&self, m: &Measuring<'_>, width: f32) -> f32 {
        self.1.height(m, width)
    }
    fn paint(&self, p: &Paint<'_, '_>, r: Rect) {
        self.1.paint(p, r)
    }
}
#[test]
fn the_spoken_name_has_no_extra_breaks() {
    let s = "A".repeat(72);
    assert_eq!(Prose::new(s.clone(), Token::Ink).name(), s)
}
