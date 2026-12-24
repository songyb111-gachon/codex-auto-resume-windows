//! The common frame. The platform deals with the non-client mouse, snap layouts,
//! drag, double click and Alt+Space. Only client presses and UIA call Window::act.
use crate::{
    access::{self, Said},
    clock::{Clock, Glide, PRESS, Quiet, TRANSITION},
    controls::{Ability, Access, Action, Control, Input, Keys, Kind, Reply, Touch, Where, mark},
    layout::{Flow, Measuring, Widths},
    paint::{Body, shape},
    render_job::window::Corner as Cut,
    theme::{Appearance, Corner, Recipe, Theme, Token},
    tree::{Change, Paint, Widget},
};
use car_brand::{
    scale::{LAYOUT, WINDOW_SQUIRCLE},
    shape::Profile,
};
use car_platform::ui::{
    Colour, Outline, Pixels, Rect,
    dpi::Dpi,
    edge::{Route, rim},
    frame::{
        Button, Caption, Look, Placed,
        buttons::{self, Contrast, Face, Glyph, Tints},
    },
    png::Picture,
    taskbar,
    window::{Framed, Window},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Curve {
    smoothing: f64,
    profile: RefCell<Option<(f64, f64, Profile)>>,
}
impl Curve {
    fn new(theme: &Theme) -> Self {
        Self {
            smoothing: theme.smoothing(),
            profile: RefCell::default(),
        }
    }
}
impl rim::Shape for Curve {
    fn outline(&self, rect: Rect, radius: f32) -> Outline {
        shape::outline(rect, radius, self.smoothing)
    }
    fn distance(&self, (x, y): (f64, f64), (w, h): (f64, f64), radius: f64) -> f64 {
        // As paint::shape::Mask, with the profile kept across a whole companion.
        let side = w.min(h);
        let mut cached = self.profile.borrow_mut();
        if !cached
            .as_ref()
            .is_some_and(|(r, s, _)| (*r, *s) == (radius, side))
        {
            *cached = Some((
                radius,
                side,
                car_brand::shape::profile(radius, self.smoothing, side),
            ));
        }
        let profile = &cached.as_ref().unwrap().2;
        let p = profile.p;
        let (a, b) = (x.abs() - (w - p), y.abs() - (h - p));
        if a <= 0. || b <= 0. {
            return a.max(b) - p;
        }
        if !car_brand::shape::smoothed(&profile.corner) {
            return a.hypot(b) - p;
        }
        let index = (b / (a + b) * (profile.rho.len() - 1) as f64 + 0.5) as usize;
        (a.hypot(b) - profile.rho[index]) * profile.lean[index]
    }
}
pub fn framed(theme: &Theme) -> Framed {
    Framed {
        route: Route::Region,
        corner: WINDOW_SQUIRCLE.b(),
        look: rim::Look {
            shape: Rc::new(Curve::new(theme)),
            radius: theme.radius(Corner::Card, f32::INFINITY),
            ground: theme.colour(Token::Canvas),
            line: theme.colour(Token::Line),
            shade: theme.colour(if theme.appearance() == Appearance::Dark {
                Token::ShadowDark
            } else {
                Token::Ink
            }),
        },
    }
}

/// WindowRender.cs 1633, 1648. Round takes a device radius and adds no hairline.
pub fn cut(picture: &mut Picture, theme: &Theme, corner: Cut, dpi: u32) -> bool {
    let (w, h) = (picture.width, picture.height);
    if w == 0 || h == 0 || (w as u64 * h as u64).checked_mul(4) != Some(picture.bytes.len() as u64)
    {
        return false;
    }
    match corner {
        Cut::Own => {
            let look = framed(theme).look;
            let rim =
                rim::Corners::default().rim(&look, (w as i32, h as i32), Dpi::new(dpi).scale());
            rim.cut_still(&look, &mut picture.bytes);
        }
        Cut::Round(r) if r > 0 && r.saturating_mul(2) < w.min(h) => {
            let mask = shape::Mask::new(w as usize, h as usize, r.into(), 0.);
            for y in 0..r {
                for x in 0..r {
                    let amount = mask.coverage(x as isize, y as isize);
                    for row in [y, h - y - 1] {
                        for col in [x, w - x - 1] {
                            let at = 4 * (row as usize * w as usize + col as usize);
                            let alpha = &mut picture.bytes[at + 3];
                            *alpha = (f64::from(*alpha) * amount).round() as u8;
                        }
                    }
                }
            }
        }
        _ => {}
    }
    true
}

/// Run on the returned deadline even during Seen(false). The caller dresses
/// the button on day changes, invalidating its saved key.
#[derive(Default)]
pub struct TaskbarMark(mark::Mark);
impl TaskbarMark {
    pub fn follow(&mut self, state: crate::light::State) {
        self.0.follow(state);
    }
    pub fn update(
        &mut self,
        button: &mut taskbar::Button,
        clock: &Clock,
        quiet: Quiet,
        gone: bool,
        day: Option<&str>,
    ) -> Option<Duration> {
        let size = button.size()?;
        let (frame, next) = self
            .0
            .show(clock, mark::may_move(quiet, gone, Some(size)))?;
        button.show(frame.key(), || {
            taskbar::Icon::new(size, &self.0.pixels(frame, size, day)?)
        });
        next
    }
}

/// SettingsApp.cs BuildHeader. The second line gets all the width below the buttons.
pub struct Header {
    pub light: Pixels,
    pub headline: Pixels,
    pub detail: Pixels,
    pub caption: Caption,
}
/// SettingsApp.cs 1646-1664. Both keep the whole accessible name.
pub fn titles(headline: &str, detail: &str) -> [crate::tree::Label; 2] {
    use crate::{theme::Role, tree::Label};
    [
        Label::new(headline, Role::Display, Token::Ink).one_line(),
        Label::new(detail, Role::Body, Token::Secondary).one_line(),
    ]
}
pub fn header(card: Pixels, dpi: Dpi, flow: Flow, lines: [i32; 2]) -> Header {
    let mirrored = flow == Flow::RightToLeft;
    let px = |n| dpi.pixels(n);
    let pad = px(LAYOUT.at("hero_pad").list()[1].f() as f32);
    let top = px(15.);
    let gap = px(2.);
    let line = lines[0]
        .max(lines[1] + gap)
        .max(px(buttons::INSET.0 + buttons::HEIGHT) - top);
    let glow = (crate::light::extent(dpi.scale()) * dpi.scale()).round() as i32;
    let body = (2 * line)
        .max(2 * glow + gap)
        .max(px(76.) - 2 * top)
        .max(card.h - 2 * top);
    let start = pad + px(28.);
    let place = |x, y, w: i32, h| {
        Pixels::new(
            card.x + if mirrored { card.w - x - w } else { x },
            card.y + y,
            w.max(0),
            h,
        )
    };
    let [minimise, maximise, close] = [Button::Minimise, Button::Maximise, Button::Close];
    let positions = buttons::places(&[minimise, maximise, close], card, mirrored, dpi);
    let at = |i: usize| {
        Some(Placed {
            at: positions[i].1,
            on: true,
        })
    };
    let end = px(buttons::INSET.1) + 3 * px(buttons::WIDTH) + 2 * px(buttons::GAP) + px(8.);
    Header {
        light: place(pad, top, px(28.), body),
        headline: place(start, top, card.w - start - end.max(pad), body / 2),
        detail: place(
            start,
            top + body / 2 + gap,
            card.w - start - pad,
            body - body / 2 - gap,
        ),
        caption: Caption {
            mirrored,
            minimise: at(0),
            maximise: at(1),
            close: at(2),
            solid: vec![],
        },
    }
}

// SoftChrome.cs 379, 1689. The scene under the glyph is already on opaque ground.
pub fn under_glyph(picture: &Picture, dpi: Dpi) -> Option<Colour> {
    let side = dpi.pixels(LAYOUT.at("caption_glyph").f() as f32).max(1) as u32;
    let x = picture.width.checked_sub(side)? / 2;
    let y = picture.height.checked_sub(side)? / 2;
    let mut sum = [0u64; 3];
    for row in y..y + side {
        for col in x..x + side {
            let [b, g, r, _] = picture.pixel(col, row);
            for (total, value) in sum.iter_mut().zip([r, g, b]) {
                *total += u64::from(value);
            }
        }
    }
    let [r, g, b] = sum.map(|v| (v / u64::from(side).pow(2)) as u8);
    Some(Colour::rgb(r, g, b))
}
fn tints(theme: &Theme, under: Option<Colour>) -> Tints {
    let colour = |token| theme.colour(token);
    let (muted, ink, on_accent) = (
        colour(Token::Muted),
        colour(Token::Ink),
        colour(Token::OnAccent),
    );
    let muted = if let Some(under) = under {
        let ratio = |c| crate::audit::contrast(c, under).unwrap_or_default();
        if ratio(muted) >= 3. {
            muted
        } else if ratio(ink) >= ratio(on_accent) {
            ink
        } else {
            on_accent
        }
    } else {
        muted
    };
    Tints {
        muted,
        ink,
        on_accent,
        inset: colour(Token::Inset),
        line: colour(Token::Line),
        danger: colour(Token::Danger),
        contrast: match theme.appearance() {
            Appearance::Contrast(c) => Some(Contrast {
                text: c.window_text,
                grey: c.grey_text,
                highlight: c.highlight,
                highlight_text: c.highlight_text,
            }),
            _ => None,
        },
    }
}

pub struct CaptionButton {
    pub command: Button,
    name: String,
    restores: bool,
    touch: Touch,
    nc: Look,
    state: Look,
    tints: Tints,
    colours: Glide<[Colour; 3]>,
    progress: Glide<f32>,
    tip: Option<Duration>,
}
fn colours(face: Face) -> [Colour; 3] {
    [face.fill, face.line, face.ink]
}
impl CaptionButton {
    pub fn new(command: Button, name: impl Into<String>, theme: &Theme) -> Self {
        let tints = tints(theme, None);
        Self {
            command,
            name: name.into(),
            restores: false,
            touch: Touch::new(Keys::None),
            nc: Look::Rest,
            state: Look::Rest,
            tints,
            colours: Glide::at(colours(Face::of(command, Look::Rest, true, &tints))),
            progress: Glide::at(1.),
            tip: None,
        }
    }
    pub fn refresh(&mut self, window: &Window) {
        self.stance(window.stance());
        if let Some(name) = window.word(self.command) {
            self.name = name;
        }
    }
    pub fn stance(&mut self, stance: car_platform::ui::frame::Stance) {
        self.restores = stance == car_platform::ui::frame::Stance::Maximised;
    }
    pub fn dress(&mut self, theme: &Theme, under: Option<Colour>) {
        self.tints = tints(theme, under);
        self.colours.jump(colours(self.target()));
        self.progress.jump(1.);
    }
    fn target(&self) -> Face {
        Face::of(self.command, self.state, self.touch.is_ready(), &self.tints)
    }
    pub fn face(&self, clock: &Clock) -> Face {
        let [fill, line, ink] = self.colours.value(clock);
        Face {
            fill,
            line,
            ink,
            well: self.target().well && self.progress.value(clock) >= 0.5,
        }
    }
    pub fn tip_at(&self, snap_layouts: bool) -> Option<(Duration, &str)> {
        if snap_layouts && self.command == Button::Maximise || self.name.is_empty() {
            return None;
        }
        Some((self.tip?, &self.name))
    }
    /// Event::Caption is visual only. Windows has already sent the command.
    pub fn non_client(&mut self, clock: &Clock, look: Look) -> Option<Change> {
        self.nc = look;
        self.sync(clock, false)
    }
    fn sync(&mut self, clock: &Clock, force: bool) -> Option<Change> {
        let press = self.touch.press();
        let next = if !self.touch.is_ready() {
            Look::Rest
        } else if press.is_down() || self.nc == Look::Down {
            Look::Down
        } else if press.over() || self.nc == Look::Under {
            Look::Under
        } else {
            Look::Rest
        };
        if !force && self.state == next {
            return None;
        }
        let before = self.state;
        self.state = next;
        self.tip = if next == Look::Under && before == Look::Rest {
            Some(clock.now() + Duration::from_millis(500))
        } else {
            None
        };
        let duration = if next == Look::Down || before == Look::Down {
            PRESS
        } else {
            TRANSITION
        };
        let target = colours(self.target());
        if self.tints.contrast.is_some() {
            self.colours.jump(target);
            self.progress.jump(1.);
        } else {
            self.colours.go(clock, target, duration);
            self.progress.jump(0.);
            self.progress.go(clock, 1., duration);
        }
        Some(Change::Look)
    }
}
impl Control for CaptionButton {
    type Event = Button;
    fn touch(&self) -> &Touch {
        &self.touch
    }
    fn hand(&self) -> bool {
        false
    }
    fn access(&self) -> Access<'_> {
        Access {
            tab_stop: false,
            ..Access::pressed(Kind::Button, &self.name, Action::Press, &self.touch)
        }
    }
    fn set_ability(&mut self, clock: &Clock, ability: Ability) -> Option<Change> {
        self.touch.set_ability(clock, ability)?;
        self.sync(clock, true)
    }
    fn handle(&mut self, at: Where<'_>, input: Input) -> Reply<Button> {
        if matches!(input, Input::Focus(_) | Input::KeyDown(_) | Input::KeyUp(_)) {
            return Reply::passed();
        }
        let (felt, _) = self.touch.feel(at, input);
        if matches!(input, Input::Leave)
            || matches!(input, Input::Move(_)) && !self.touch.press().over()
        {
            self.touch.feel(at, Input::Lost);
        }
        Reply {
            taken: felt.taken,
            event: felt.click.then_some(self.command),
            change: self.sync(at.clock, false),
        }
    }
}
impl Widget for CaptionButton {
    fn name(&self) -> &str {
        &self.name
    }
    fn said(&self) -> Said<'_> {
        Said {
            press: Some(access::Press),
            ready: if self.touch.is_ready() {
                access::Ready::Yes
            } else {
                access::Ready::No
            },
            ..Said::new(access::Role::Button, &self.name)
        }
    }
    fn widths(&self, with: &Measuring<'_>) -> Widths {
        let w = crate::controls::exact(buttons::WIDTH, with.scale);
        Widths { least: w, ideal: w }
    }
    fn height(&self, with: &Measuring<'_>, _: f32) -> f32 {
        crate::controls::exact(buttons::HEIGHT, with.scale)
    }
    fn paint(&self, with: &Paint<'_, '_>, rect: Rect) {
        let face = self.face(with.clock);
        if face.fill.a > 0 || face.line.a > 0 {
            with.skin.body(
                with.painter,
                rect,
                Body {
                    fill: face.fill,
                    edge: face.line,
                    corner: Corner::Small,
                    depth: face.well.then_some(Recipe::Inset),
                },
            );
        }
        let scale = with.painter.scale();
        let [x, y, w, h] = [rect.x, rect.y, rect.w, rect.h].map(|n| (n * scale).round() as i32);
        let dpi = Dpi::new((scale * 96.).round() as u32);
        match Glyph::new(
            with.skin.drawing(),
            self.command,
            self.restores,
            Pixels::new(x, y, w, h),
            dpi,
            &Curve::new(with.skin.theme()),
        ) {
            Ok(glyph) => glyph.draw(with.painter, face.ink),
            Err(error) => with.painter.fail(error),
        }
    }
}

/// W1b supplies Control::access separately from Widget. Keep the control
/// itself, including its input state, as the single source for both trees.
pub struct Spoken<T>(pub T);
impl<T: Widget> Widget for Spoken<T> {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn said(&self) -> Said<'_> {
        use crate::controls::{self, Kind::*, Value};
        use access::{Edit, Role};
        let Some(a) = controls::access(&self.0) else {
            return self.0.said();
        };
        let role = match a.kind {
            Button => Role::Button,
            Tab => Role::Tab,
            Link => Role::Link,
            Switch => Role::Switch,
            CheckBox => Role::Check,
            Radio => Role::Radio,
            Spinner => return self.0.said(),
            Progress | Meter => Role::Progress,
            Status => Role::Image,
            Text => Role::Text,
        };
        let mut s = Said::new(role, a.name);
        s.help = a.help.into();
        if a.action == Action::Press {
            s.press = Some(access::Press);
        }
        if a.tab_stop {
            s.focus = access::Focus::Can;
        }
        if a.ability != Ability::Ready {
            s.ready = access::Ready::No;
        }
        match a.value {
            Value::On(on) => {
                s.checked = Some(if on {
                    access::Checked::On
                } else {
                    access::Checked::Off
                })
            }
            Value::Chosen(on) => {
                s.chosen = Some(if on {
                    access::Chosen::Yes
                } else {
                    access::Chosen::No
                })
            }
            Value::Percent(n) => {
                s.value = access::Value::Range {
                    at: n.into(),
                    least: 0.,
                    most: 100.,
                    step: 1.,
                    edit: Edit::ReadOnly,
                }
            }
            Value::Text(t) => s.value = access::Value::Text(t.into(), Edit::ReadOnly),
            _ => {}
        }
        s
    }
    fn ink(&self, s: &crate::paint::Skin) -> Option<Colour> {
        self.0.ink(s)
    }
    fn ground(&self, s: &crate::paint::Skin) -> Option<Colour> {
        self.0.ground(s)
    }
    fn widths(&self, m: &Measuring<'_>) -> Widths {
        self.0.widths(m)
    }
    fn height(&self, m: &Measuring<'_>, w: f32) -> f32 {
        self.0.height(m, w)
    }
    fn overhang(&self) -> f32 {
        self.0.overhang()
    }
    fn paint(&self, p: &Paint<'_, '_>, r: Rect) {
        self.0.paint(p, r)
    }
}
impl<T: Control> Control for Spoken<T> {
    type Event = T::Event;
    fn touch(&self) -> &Touch {
        self.0.touch()
    }
    fn hand(&self) -> bool {
        self.0.hand()
    }
    fn access(&self) -> Access<'_> {
        self.0.access()
    }
    fn handle(&mut self, at: Where<'_>, input: Input) -> Reply<T::Event> {
        self.0.handle(at, input)
    }
    fn set_ability(&mut self, clock: &Clock, a: Ability) -> Option<Change> {
        self.0.set_ability(clock, a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clock::Motion, theme::Design};
    use car_platform::ui::{
        Point,
        frame::{Grip, Hit, hit},
    };
    #[test]
    fn header_and_snap() {
        // SettingsApp.cs 1389, 1632, 1697-1709 and SoftChrome.cs 663
        for dots in [96, 120, 144, 192, 240] {
            let dpi = Dpi::new(dots);
            for lang in ["en", "ar", "he", "fa"] {
                let card = Pixels::new(0, 0, dpi.pixels(800.), dpi.pixels(76.));
                let h = header(
                    card,
                    dpi,
                    Flow::of(lang),
                    [dpi.pixels(20.), dpi.pixels(16.)],
                );
                assert_eq!(h.light.w, dpi.pixels(28.));
                let size = (card.w, card.h);
                let max = h.caption.maximise.unwrap().at;
                assert_eq!(hit((max.x, max.y), size, Grip::Fixed, &h.caption).code(), 9);
                assert_eq!(
                    hit((h.headline.x, h.headline.y), size, Grip::Fixed, &h.caption),
                    Hit::Caption
                );
                let x = if lang == "en" { card.w - 1 } else { 0 };
                assert_eq!(
                    hit((x, 0), size, Grip::Maximised, &h.caption),
                    Hit::Button(Button::Close)
                );
                let min = h.caption.minimise.unwrap().at;
                let gap = if lang == "en" {
                    min.x - h.headline.x - h.headline.w
                } else {
                    h.headline.x - min.x - min.w
                };
                assert_eq!(gap, dpi.pixels(8.));
                assert!(h.detail.y >= min.y + min.h);
            }
        }
    }
    #[test]
    fn colours_and_input() {
        // SoftChrome.cs 428, 1225, 1578-1592, 1722
        for design in Design::ALL {
            for a in [Appearance::Dark, Appearance::Light] {
                let theme = Theme::new(a, design, None);
                let clock = Clock::new(Motion::All);
                let mut b = CaptionButton::new(Button::Maximise, "Max", &theme);
                b.non_client(&clock, Look::Under);
                assert_eq!(b.tip_at(true), None);
                assert_eq!(b.tip_at(false), Some((Duration::from_millis(500), "Max")));
                assert!(!b.face(&clock).well);
                clock.tick(TRANSITION);
                assert!(b.face(&clock).well);
                assert_eq!(b.face(&clock).fill, theme.colour(Token::Inset));
                b.non_client(&clock, Look::Down);
                assert_eq!(b.tip_at(false), None);
                clock.tick(TRANSITION + PRESS);
                assert_eq!(b.face(&clock).line, theme.colour(Token::Line));
                let mut x = CaptionButton::new(Button::Close, "X", &theme);
                let at = Where {
                    clock: &clock,
                    flow: Flow::default(),
                    scale: 1.,
                    rect: Rect::new(0., 0., 34., 26.),
                };
                let p = Point::new(1., 1.);
                x.handle(at, Input::Move(p));
                clock.tick(2 * TRANSITION + PRESS);
                assert_eq!(x.face(&clock).fill, theme.colour(Token::Danger));
                x.handle(at, Input::Down(p));
                x.handle(at, Input::Leave);
                assert_eq!(x.handle(at, Input::Up(p)).event, None);
                x.handle(at, Input::Down(p));
                assert_eq!(x.handle(at, Input::Up(p)).event, Some(Button::Close));
                assert!(!x.access().tab_stop);
                assert_eq!(x.said().focus, access::Focus::Never);
                assert!(x.said().can_act());
                x.set_ability(&clock, Ability::Off);
                assert_eq!(x.said().ready, access::Ready::No);
            }
        }
    }
    #[test]
    fn still_and_taskbar() {
        // WindowRender.cs 1633, 1648 and Marks.cs TaskbarMark
        let theme = Theme::new(Appearance::Light, Design::Soft, None);
        for corner in [Cut::Own, Cut::Round(8)] {
            let mut p = Picture::of(96, 84, [20, 30, 40, 255]);
            assert!(cut(&mut p, &theme, corner, 96));
            assert_eq!(p.pixel(0, 0)[3], 0);
            assert_eq!(under_glyph(&p, Dpi::PLAIN), Some(Colour::rgb(40, 30, 20)));
        }
        let q = Quiet {
            unseen: true,
            ..Quiet::default()
        };
        let c = Clock::new(Motion::of(q));
        let mut mark = TaskbarMark::default();
        mark.follow(crate::light::State::Monitoring);
        let frame = || mark.0.show(&c, mark::may_move(q, false, Some(48))).unwrap();
        let (first, next) = frame();
        // Marks.cs 819 ticks even when adjacent samples quantise to the same icon.
        let step = next.unwrap();
        let mut changed = false;
        for i in 1..=10 {
            c.tick(step * i);
            let (shown, following) = frame();
            changed |= first != shown;
            assert_eq!(following, Some(step));
        }
        assert!(changed);
    }
}
