use super::*;
use crate::{measure::padding, theme::TextSize};
use car_platform::ui::painter::{Bitmap, Ground};

// DashboardActions.cs 113-126. Measure the wrapped lines at the proposed width.
pub(super) fn message(body: &str, m: Measuring<'_>) -> f32 {
    let style = Role::Body.style(m.text);
    let exact = |v| controls::exact(v * m.text.factor(), m.scale);
    let top = exact(420.);
    let line = m.measure.extent(body, &Setting::line(style));
    let (a, b) = padding(line.height, m.scale);
    let used = m
        .measure
        .extent(body, &Setting::words(style, top - a - b))
        .width;
    (used + a + b).clamp(exact(300.), top)
}
impl Dialog {
    pub fn name(&self) -> &str {
        self.tree.get::<Root>(self.tree.root()).unwrap().name()
    }
    /// SoftChrome.cs 263-310,1748-64,1927-58. Measure actual device ink,
    /// including the ellipsis, with the same painter as the window.
    fn scan(
        &self,
        widget: &dyn Widget,
        rect: Pixels,
        setter: &Typesetter,
        text: TextSize,
        from_end: bool,
    ) -> Drawn<Option<i32>> {
        let scale = self.room.scale;
        let w = rect.w.clamp(1, 4096);
        let h = rect.h.max(1);
        let mut bitmap = Bitmap::new(
            self.skin.drawing(),
            w as u32,
            h as u32,
            scale,
            Ground::Opaque,
        )?;
        let ground = self.skin.colour(Token::Canvas);
        bitmap.draw(|painter| {
            painter.clear(ground);
            let clock = Clock::new(Motion::Nothing);
            let p = Paint {
                skin: &self.skin,
                painter,
                clock: &clock,
                flow: self.room.flow,
                ground,
                setter,
                text,
            };
            widget.paint(&p, Rect::new(0., 0., w as f32 / scale, h as f32 / scale));
        })?;
        let bytes = bitmap.pixels()?;
        Ok((0..w).find(|i| {
            let x = if from_end { w - 1 - i } else { *i };
            (0..h).any(|y| {
                let p = (4 * (y * w + x)) as usize;
                bytes[p].abs_diff(ground.b) > 48
                    || bytes[p + 1].abs_diff(ground.g) > 48
                    || bytes[p + 2].abs_diff(ground.r) > 48
            })
        }))
    }
    pub(crate) fn ink(&self, setter: &Typesetter, text: TextSize) -> Drawn<Option<(i32, i32)>> {
        let Some(title) = self.tree.widget(self.title) else {
            return Ok(None);
        };
        let lead = self
            .scan(
                title,
                self.tree.pixels(self.title),
                setter,
                text,
                self.room.flow == Flow::RightToLeft,
            )?
            .unwrap_or_else(|| {
                let scale = self.room.scale;
                let line = setter
                    .paragraph("Ag", &Setting::line(Role::Heading.style(text)))
                    .map_or(0., |l| l.extent().height);
                let (a, b) = padding(line, scale);
                ((a + b) * scale).round() as i32 / 2
            });
        let x = CaptionButton::new(Command::Close, "", self.skin.theme());
        Ok(self
            .scan(&x, self.tree.pixels(self.close), setter, text, true)?
            .map(|end| (lead, end)))
    }
    /// For the first layout and every size or title change (SoftChrome.cs 2220-37).
    pub fn arrange(
        &mut self,
        setter: &Typesetter,
        m: Measuring<'_>,
        room: Room,
        title: &str,
    ) -> Drawn<()> {
        self.room = room;
        setter.set_scale(room.scale);
        self.tree.change::<Root>(self.tree.root(), |r| {
            title.clone_into(&mut r.0);
            Some(Change::Look)
        });
        self.tree.change::<Title>(self.title, |t| t.0.set(title));
        self.tree.arrange(room, m);
        let Some((lead, end)) = self.ink(setter, m.text)? else {
            return Ok(());
        };
        let band = self.tree.holder(self.title).unwrap();
        let spacer = self.tree.shown_children(band)[1];
        let mut style = *self.tree.style(band);
        let scale = room.scale;
        let reserve = self.tree.pixels(spacer).w + (style.pad.end * scale).round() as i32;
        let inset = ((style.pad.start * scale).round() as i32 + lead - end).clamp(0, reserve);
        style.pad.end = inset as f32 / scale;
        self.tree.set_style(band, style);
        self.tree.set_style(
            spacer,
            Style::default().least((reserve - inset) as f32 / scale, 0.),
        );
        self.tree.arrange(room, m);
        Ok(())
    }
}
