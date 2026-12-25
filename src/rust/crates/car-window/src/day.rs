//! The header reserves the day's band. W2f supplies the artwork and falling pieces.
//! No drawing or timer until a scene actually starts.
use crate::header::{Card, Shell};
use car_brand::days::{SCENE_FOCUS, SCENE_HEIGHT, SCENE_WIDTH, WIDE};
use car_platform::ui::{Colour, Pixels, Rect, frame::Bounds};
use car_ui::{
    clock::Clock,
    layout::{Flow, Measuring},
    paint::Skin,
    theme::{self, Day, Theme},
    tree::{Change, Label, Paint, Widget},
};

/// The band's physical client bounds and the space kept clear on its
/// outer side. The background extends under the caption buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub day: Day,
    pub at: Pixels,
    pub unit: f64,
    pub fade: i32,
    pub keep: i32,
    pub scene: bool,
}

impl Band {
    // SettingsApp.PlaceDayScene and SoftDays.Fit use two different ends:
    // the last safe scene pixel and the edge of the entire band.
    fn fit(day: Day, hero: Pixels, end: i32, reach: i32, scale: f32, rtl: bool) -> Option<Self> {
        let px = |v: f32| (v * scale).round_ties_even() as i32;
        let hair = px(theme::hairline(scale));
        let outer = hero.w - hair;
        let gap = px(WIDE.at("gap").f() as f32);
        let left = (end + gap).max(0);
        let wide = px(WIDE.at("fade").f() as f32);
        let height = hero.h - 2 * hair;
        if outer - left < wide / 2 + px(24.) || height <= 0 {
            return None;
        }
        let keep = if reach > hair { reach - hair + gap } else { 0 };
        let unit = f64::from(height) / SCENE_HEIGHT.f();
        let focal = SCENE_WIDTH.f() - SCENE_FOCUS.at(day.name()).f();
        let free = outer - keep - left - px(2.);
        let room = (f64::from(free) - focal * unit) as i32;
        let scene = room >= px(28.);
        let fade = (if scene { room } else { free - px(24.) })
            .min(wide)
            .max(px(2.));
        Some(Self {
            day,
            unit,
            fade,
            keep,
            scene,
            at: Pixels::new(
                hero.x + if rtl { hair } else { left },
                hero.y + hair,
                outer - left,
                height,
            ),
        })
    }

    // W2f paints here, after the card and before the caption buttons.
    fn paint(self, _p: &Paint<'_, '_>) {}
}

/// No hit target, focus stop or accessible child for decoration.
#[derive(Default)]
pub(crate) struct Heading(Option<Band>);
impl Widget for Heading {
    fn overhang(&self) -> f32 {
        Card.overhang()
    }
    fn ground(&self, skin: &Skin) -> Option<Colour> {
        Card.ground(skin)
    }
    fn paint_lift(&self, p: &Paint<'_, '_>, at: Rect) {
        Card.paint_lift(p, at)
    }
    fn paint(&self, p: &Paint<'_, '_>, at: Rect) {
        Card.paint(p, at);
        if let Some(band) = self.0 {
            band.paint(p)
        }
    }
}

impl Shell {
    fn band(&self, theme: &Theme, m: Measuring<'_>) -> Option<Band> {
        let day = theme.day()?;
        if theme.accent_bar() || self.pill_in_header {
            return None;
        }
        let rtl = self.room.flow == Flow::RightToLeft;
        let start = |p: Pixels| {
            if rtl {
                self.hero.right() - p.right()
            } else {
                p.x - self.hero.x
            }
        };
        let mut end = 0;
        for id in self.labels {
            let p = self.tree.pixels(id);
            let line = self.tree.get::<Label>(id)?;
            end = end.max(start(p) + m.up(line.widths(&m).ideal).min(p.w));
        }
        let reach = self
            .captions
            .map(|id| self.hero.w - start(self.tree.pixels(id)))
            .into_iter()
            .max()
            .unwrap_or(0);
        Band::fit(day, self.hero, end, reach, self.room.scale, rtl)
    }

    pub(crate) fn place_day(&mut self, theme: &Theme, m: Measuring<'_>) {
        let band = self.band(theme, m);
        self.tree.change::<Heading>(self.heading, |h| {
            let changed = h.0 != band;
            h.0 = band;
            changed.then_some(Change::Look)
        });
    }

    pub fn day_band(&self) -> Option<Band> {
        self.tree.get::<Heading>(self.heading)?.0
    }
}

pub enum Burst {
    Confetti,
    Day(Day),
}
pub fn start(_kind: Burst, _clock: &Clock, _pill: Rect) -> bool {
    false
}
pub fn paint(_p: &Paint<'_, '_>, _header: Pixels, _pill: Option<Rect>) {}

#[test]
fn caption_room_changes_the_scene_but_never_cuts_the_band() {
    let hero = Pixels::new(21, 18, 1458, 114);
    let fit = |end, rtl| Band::fit(Day::Birthday, hero, end, 189, 1.5, rtl);
    let full = fit(480, false).unwrap();
    assert_eq!(full.keep, 200);
    assert_eq!(full.at, Pixels::new(513, 19, 965, 112));
    assert_eq!(full.fade, 144);
    assert_eq!(full.unit, 112. / 66.);
    assert!(full.scene);
    assert_eq!(fit(480, true).unwrap().at, Pixels::new(22, 19, 965, 112));
    let narrow = fit(1337, false).unwrap();
    assert!(!narrow.scene);
    assert_eq!(narrow.fade, 3);
    assert_eq!(narrow.at.w, 108);
    assert_eq!(fit(1338, false), None);
}
