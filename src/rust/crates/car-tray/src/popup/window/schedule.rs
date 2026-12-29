use super::*;

// The same one-second samples as before. Only the next sample that can
// change a label needs a new view. A task reaches zero after its last
// displayed second, even when its pattern contains no clock.
pub(super) fn next_change(view: &PopupView, now: f64) -> f64 {
    let mut next = f64::INFINITY;
    let mut due = |end: f64, counts: bool| {
        if end > now {
            next = next.min(if counts { now } else { end });
        }
    };
    let timestamp = |key: &str| view.as_map().get(key).and_then(number);
    if let Some(until) = timestamp("notice_until") {
        due(until, false)
    }
    if let Some(end) = timestamp("next_at")
        && let Some([_, _, pair, ..]) = view.counts()
        && list(pair).len() >= 2
        && end - now >= 1.
    {
        due(end, true)
    }
    for task in view.tasks().unwrap_or_default() {
        if let Some(end) = number(get(task, "due")) {
            due(end, text(task, "pattern").contains("{time}"))
        }
    }
    next
}

impl Window {
    // Late frames move the next sample. Round only when choosing the
    // wait so a later sample still sees the original wall deadline.
    pub(super) fn change_sample(&self) -> Duration {
        let (at, wall) = self.sampled;
        let first = self.check.saturating_sub(at).as_secs_f64();
        let skip = (self.change - wall - first).ceil().clamp(0., 29.) as u64;
        self.check + Duration::from_secs(skip)
    }
    fn seasonal(&self) -> bool {
        self.display.surface.as_ref().is_some_and(|s| {
            let theme = s.canvas.skin.theme();
            theme.design() != Design::Classic && !theme.is_contrast()
        })
    }
    // Messages can move the anchor, or the wall clock can jump while the
    // monotonic clock stands still. Neither needs text measurement by itself.
    pub(super) fn changed(&self, now: Duration, icon: &Icon) -> bool {
        let (at, wall) = self.sampled;
        let current = icon::now();
        current >= self.change
            || current < wall
            || (current - wall - now.saturating_sub(at).as_secs_f64()).abs() > 0.5
            || (self.seasonal() && icon::day() != self.day)
            || icon.rect().or(self.anchor) != self.anchor
    }
    pub(super) fn layout(&mut self, clock: &Clock, icon: &Icon) -> Drawn<()> {
        let Some(s) = &mut self.display.surface else {
            return Ok(());
        };
        let refresh = self.refresh;
        if refresh {
            s.canvas = Canvas::new(&self.c.locale, &self.c.settings, &self.c.letters)?;
            s.fit = None;
            self.refresh = false;
        }
        let theme = s.canvas.skin.theme();
        let seasonal = theme.design() != Design::Classic && !theme.is_contrast();
        let day = seasonal.then(icon::day).flatten();
        self.day = day;
        let now = icon::now();
        let aside = self
            .aside_on
            .then(|| text(&self.c.catalog, "status.aside"))
            .filter(|x| !x.is_empty());
        let Some(view) = self.model.overlay_at(day, aside, now) else {
            return Ok(());
        };
        self.sampled = (clock.now(), now);
        self.change = next_change(&view, now);
        let light = view.light().and_then(|s| s.as_str()).unwrap_or_default();
        if self.light != light {
            self.since = clock.now();
            self.light = light.into()
        }
        let point = self.pointer;
        let before = self.anchor;
        self.anchor = icon.rect().or(self.anchor);
        let anchor = self.anchor.map(edges);
        let monitor =
            paint::screen(anchor.unwrap_or([point.0, point.1, point.0 + 1, point.1 + 1]))?;
        let base = monitor.dpi.dots() as f64 / 96.;
        let gap = round(12. * base);
        let layout = if !refresh
            && self.anchor == before
            && s.shown
                .as_ref()
                .is_some_and(|old| old.view.as_map() == view.as_map())
        {
            s.shown.take().expect("compared").layout
        } else {
            let make = |scale| {
                s.canvas.set_scale(scale);
                layout::layout(&view, scale, &self.c.locale, &s.canvas)
            };
            #[cfg(test)]
            {
                hours::LAYOUTS.set(hours::LAYOUTS.get() + 1);
            }
            layout::fitted(
                &mut s.fit,
                base,
                s.canvas.text_scale(),
                [monitor.work.w - 2 * gap, monitor.work.h - 2 * gap],
                make,
            )
        };
        let focus = &self.display.focus;
        if focus.as_ref().is_some_and(|k| !layout.keys.contains(k)) {
            self.display.focus = None
        }
        if self.gate.keyboard && self.display.focus.is_none() {
            self.display.focus = layout.keys.first().cloned()
        }
        let body = if s.plain {
            Pixels::new(0, 0, layout.plan.size[0], layout.plan.size[1])
        } else {
            pixels(layout.plan.card)
        };
        let (x, y, _) = placement::place(
            (body.w.into(), body.h.into()),
            edges(monitor.work).map(i64::from),
            edges(monitor.whole).map(i64::from),
            anchor.map(|a| a.map(i64::from)),
            Some((point.0.into(), point.1.into())),
            gap.into(),
        );
        let origin = (x as i32 - body.x, y as i32 - body.y);
        let menus = self
            .model
            .field
            .as_ref()
            .map(|f| f.menus.clone())
            .unwrap_or_default();
        s.shown = Some(Painted {
            layout,
            view,
            origin,
            menus,
        });
        self.dirty = false;
        Ok(())
    }
}
