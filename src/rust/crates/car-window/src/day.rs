//! W2f owns the calendar, special-day scene and falling pieces.
//! No drawing or timer until a scene actually starts.
use car_platform::ui::{Pixels, Rect};
use car_ui::{clock::Clock, theme::Day, tree::Paint};

pub enum Burst {
    Confetti,
    Day(Day),
}
pub fn start(_kind: Burst, _clock: &Clock, _pill: Rect) -> bool {
    false
}
pub fn paint(_p: &Paint<'_, '_>, _header: Pixels, _pill: Option<Rect>) {}
