//! WindowAudit's page contracts. A page supplies the roles and the measured
//! content it knows. All coordinates here are absolute device pixels.
use crate::{
    access::{Focus, Ready},
    chrome::Header,
    dialog::Dialog,
    layout::{Flow, Side},
    tree::{NodeId, Tree},
};
use car_platform::ui::{
    Pixels,
    dpi::Dpi,
    frame::{Bounds, buttons},
};

#[derive(Clone, Copy)]
pub struct CardRow {
    pub row: usize,
    pub face: Pixels,
    pub need: i32,
}
#[derive(Clone, Copy)]
pub struct Version<'a> {
    pub hero: Pixels,
    pub row: Pixels,
    pub tabs: &'a [Pixels],
    pub next: Option<Pixels>,
    pub pill: Option<Pixels>,
    pub words: i32,
}
#[derive(Clone, Copy)]
pub struct Column {
    pub at: Pixels,
    pub heading: i32,
}
/// A fresh page's checks, or the extra checks following audit().
pub struct Checks {
    pub lines: Vec<String>,
    dpi: Dpi,
    rtl: bool,
}
fn intersects(a: Pixels, b: Pixels) -> bool {
    let both = a.common(b);
    both.w > 0 && both.h > 0
}
impl Checks {
    pub fn new(scale: f32, flow: Flow) -> Self {
        Self {
            lines: vec![],
            dpi: Dpi::new((scale * 96.).round() as u32),
            rtl: flow == Flow::RightToLeft,
        }
    }
    fn require(&mut self, ok: bool, message: &str) {
        if !ok {
            self.lines.push(message.to_owned());
        }
    }
    fn along(&self, r: Pixels) -> i32 {
        if self.rtl { -r.right() } else { r.x }
    }
    fn end(&self, r: Pixels) -> i32 {
        self.along(r) + r.w
    }

    /// WindowAudit.cs 838-860, 1037-1080.
    pub fn header(&mut self, card: Pixels, h: &Header) {
        let px = |n| self.dpi.pixels(n);
        let (dot, head, detail) = (h.light, h.headline, h.detail);
        let centre = dot.y + dot.bottom() - head.y - detail.bottom();
        let origin = self.along(dot) - self.along(card);
        let glow = 2 * (crate::light::extent(self.dpi.scale()) * self.dpi.scale()).round() as i32;
        let (width, pad) = (px(28.), px(20.));
        self.require(
            dot.y == head.y && dot.bottom() == detail.bottom() && centre.abs() <= 2,
            "light misses the two rows",
        );
        self.require(
            dot.w == width && (origin - pad).abs() <= 1,
            "light column moved",
        );
        self.require(dot.w.min(dot.h) >= glow, "light clips its glow");
        self.require(
            [head, detail]
                .iter()
                .all(|&r| self.along(r) >= self.end(dot)),
            "words cover the light",
        );
        let c = &h.caption;
        let (Some(a), Some(b), Some(x)) = (c.minimise, c.maximise, c.close) else {
            self.require(false, "caption command missing");
            return;
        };
        let (w, t, gap, top, inset) = (
            self.dpi.pixels(buttons::WIDTH),
            self.dpi.pixels(buttons::HEIGHT),
            self.dpi.pixels(buttons::GAP),
            self.dpi.pixels(buttons::INSET.0),
            self.dpi.pixels(buttons::INSET.1),
        );
        for p in [a, b, x] {
            self.require((p.at.w, p.at.h) == (w, t), "caption size");
            self.require(
                p.at.y == card.y + top && card.common(p.at) == p.at,
                "caption top or bounds",
            );
            self.require(!intersects(p.at, detail), "detail under caption");
        }
        self.require(
            c.mirrored == self.rtl
                && self.along(b.at) - self.end(a.at) == gap
                && self.along(x.at) - self.end(b.at) == gap,
            "caption order or gap",
        );
        self.require(
            self.end(card) - self.end(x.at) == inset,
            "caption end inset",
        );
        self.require(
            self.along(a.at) - self.end(head) >= self.dpi.pixels(8.),
            "headline too close to caption",
        );
    }

    /// WindowAudit.cs 870-966, SettingsApp.cs 1517.
    pub fn tabs(&mut self, v: Version<'_>) {
        let inset = self.dpi.pixels(4.);
        let gap = self.dpi.pixels(10.);
        self.require(
            v.next
                .is_some_and(|r| (r.y - v.row.bottom() - gap).abs() <= 1)
                && (v.row.y - v.hero.bottom() - gap).abs() <= 1,
            "tab row spacing",
        );
        self.require(
            v.tabs
                .first()
                .is_some_and(|&r| (self.along(r) - self.along(v.hero) - inset).abs() <= 1),
            "first tab inset",
        );
        self.require(
            v.tabs
                .windows(2)
                .all(|pair| self.end(pair[0]) <= self.along(pair[1])),
            "tab reading order",
        );
        let Some(pill) = v.pill else {
            self.require(v.words == 0, "version missing");
            return;
        };
        self.require(pill.w >= v.words, "version cut short");
        self.require(v.row.common(pill) == pill, "version outside tabs");
        self.require(
            (self.end(v.hero) - self.end(pill) - inset).abs() <= 1,
            "version end inset",
        );
        for &tab in v.tabs {
            self.require(!intersects(tab, pill), "version covers tab");
            self.require(
                (tab.y + tab.bottom() - pill.y - pill.bottom()).abs() <= 2,
                "version off centre",
            );
        }
    }

    /// WindowAudit.cs 566-634. inner excludes the page's bottom padding.
    pub fn overview(&mut self, inner: Pixels, cards: &[CardRow], opening: bool) {
        let Some(need) = cards.iter().map(|c| c.need).max() else {
            self.require(false, "no grid");
            return;
        };
        let tolerance = self.dpi.pixels(3.);
        let cap = need + self.dpi.pixels(24.);
        let mut rows = std::collections::BTreeMap::new();
        let mut bottom = inner.y;
        for c in cards {
            bottom = bottom.max(c.face.bottom());
            let high = c.face.h;
            self.require(high >= c.need, "card too short");
            self.require(high <= cap + tolerance, "card floats");
            self.require(
                *rows.entry(c.row).or_insert(high) == high,
                "unequal cards in row",
            );
        }
        let band = inner.bottom() - bottom;
        let highest = *rows.values().max().unwrap();
        let lowest = *rows.values().min().unwrap();
        self.require(band >= -tolerance, "grid enters padding");
        self.require(
            band <= tolerance || opening && highest >= cap - tolerance,
            "unused space under grid",
        );
        self.require(
            !opening || band <= self.dpi.pixels(36.) + tolerance,
            "opening band too tall",
        );
        self.require(
            !opening
                || highest - lowest <= 1
                || rows.values().sum::<i32>() + band.max(0) < rows.len() as i32 * need,
            "unequal rows with room to spare",
        );
    }

    /// AuditPin, AuditLead and Covered, lines 1319-1381. Supply actual
    /// letter boxes (including descendants), excluding the pinned control.
    pub fn pin(&mut self, inner: Pixels, button: Pixels, side: Side, gap: i32, ink: &[Pixels]) {
        let edge = |r| {
            if side == Side::Start {
                self.along(r)
            } else {
                self.end(r)
            }
        };
        let aligned = (edge(inner) - edge(button)).abs() <= 1;
        self.require(
            aligned && (inner.bottom() - button.bottom()).abs() <= 1,
            "button misses bottom corner",
        );
        let above = Pixels::new(inner.x, button.y - gap, inner.w, gap);
        self.require(
            !ink.iter().any(|&r| intersects(button, r)),
            "button covers words",
        );
        self.require(
            !ink.iter().any(|&r| intersects(above, r)),
            "gap above button",
        );
    }

    /// Lines 1564-1610, 2083-2097, 2226. The card is the list's ground.
    pub fn list(&mut self, list: Pixels, card: Option<Pixels>, columns: &[Column]) {
        self.require(
            card.is_some_and(|face| face.common(list) == list),
            "list off card",
        );
        let margin = self.dpi.pixels(14.);
        self.require(
            columns.iter().map(|c| c.at.w).sum::<i32>() <= list.w,
            "columns scroll sideways",
        );
        self.require(
            columns.iter().all(|c| c.heading <= c.at.w - margin),
            "column heading cut",
        );
        self.require(
            columns
                .first()
                .is_some_and(|c| (self.along(c.at) - self.along(list)).abs() <= 1)
                && columns
                    .windows(2)
                    .all(|p| self.end(p[0].at) <= self.along(p[1].at)),
            "column reading order",
        );
    }
    pub fn combo(&mut self, at: Pixels, field_height: i32, widest: i32) {
        self.require(at.h == field_height, "combo height");
        self.require(at.w >= widest, "choice cut short");
    }
    pub fn page(&mut self, view: Pixels, extent: (i32, i32), allow_scroll: bool) {
        self.require(extent.0 <= view.w, "page scrolls sideways");
        self.require(
            allow_scroll || extent.1 <= view.h,
            "unexpected vertical scrolling",
        );
    }
    pub fn shortest(&mut self, height: i32, extent: i32, one_less_extent: i32) {
        self.require(
            extent <= height && one_less_extent >= height,
            "wrong shortest height",
        );
    }
    pub fn flow(&mut self, height: i32, needed: i32) {
        self.require(height <= needed + self.dpi.pixels(1.), "empty flow band");
    }
    pub fn single_line(&mut self, room: Pixels, words: (i32, i32)) {
        self.require(
            room.w >= words.0 && room.h >= words.1,
            "line clipped or wrapped",
        );
    }
    pub fn stable(&mut self, before: Pixels, now: Pixels) {
        self.require(before == now, "state moved a fixed control");
    }

    /// The route actually visited, including the return to its first
    /// node. Starting on the default rather than the first stop is legal.
    pub fn walk(&mut self, tree: &Tree, visited: &[NodeId], back: bool) {
        let mut stops = Vec::new();
        tree.walk(|item| {
            if let Some(w) = item.widget {
                let said = w.said();
                if said.focus == Focus::Can && said.ready == Ready::Yes {
                    stops.push(item.id);
                }
            }
        });
        if back {
            stops.reverse();
        }
        if let Some(index) = stops.iter().position(|id| Some(id) == visited.first()) {
            stops.rotate_left(index);
        }
        if let Some(&first) = stops.first() {
            stops.push(first);
        }
        self.require(
            stops == visited,
            "tab walk skipped, repeated or reordered a stop",
        );
    }

    /// WindowAudit.cs 2178-2244. For the same words with RTL forced.
    /// Use stable semantic paths across two separately built trees.
    pub fn mirror(&mut self, width: i32, across: &[(&str, Pixels)], back: &[(&str, Pixels)]) {
        let opposite: std::collections::HashMap<_, _> = back.iter().copied().collect();
        self.require(self.rtl, "not mirrored");
        self.require(
            opposite.len() == back.len() && across.len() == back.len(),
            "mirror count changed",
        );
        for &(name, r) in across {
            let Some(b) = opposite.get(name) else {
                self.lines.push(format!("missing mirror of {name}"));
                continue;
            };
            if (width - r.right() - b.x).abs() > 1
                || (r.y - b.y).abs() > 1
                || (r.w - b.w).abs() > 1
                || (r.h - b.h).abs() > 1
            {
                self.lines.push(format!("wrong mirror of {name}"));
            }
        }
    }
}

impl Checks {
    /// WindowAudit.cs 1090-1212. In a retained tree the strip is the first
    /// child and the buttons paint after the title. Test the actual order.
    pub fn dialog(
        &mut self,
        d: &Dialog,
        setter: &car_platform::ui::text::Typesetter,
        text: crate::theme::TextSize,
    ) {
        use crate::{measure::Measure, theme::Role};
        use car_platform::ui::text::{Align, Fit, Setting};
        let tree = &d.tree;
        let get = |id| tree.pixels(id);
        let root = tree.root();
        let (strip, title, close, card) = (get(d.strip), get(d.title), get(d.close), get(d.card));
        let width = d.room.width;
        let dpi = self.dpi;
        let px = |n| dpi.pixels(n);
        let heading = Role::Heading.style(text);
        setter.set_scale(d.room.scale);
        let line = Measure::font_height(setter, heading)
            .max(setter.extent("Ag", &Setting::line(heading)).height);
        let high = px(line).max(px(buttons::HEIGHT));
        let above = px(8.);
        let start = px(16.) + px(6.);
        self.require(
            strip == Pixels::new(0, 0, width, 2 * above + high),
            "dialog title strip",
        );
        self.require(
            title.y == above && title.h == high && self.along(title) - self.along(strip) == start,
            "title inset or height",
        );
        self.require(
            self.along(close) - self.end(title) >= px(8.),
            "title crowds close",
        );
        self.require(
            close.w == px(buttons::WIDTH)
                && close.h == px(buttons::HEIGHT)
                && close.y == above + (high - close.h) / 2
                && strip.common(close) == close,
            "close size or position",
        );
        if let Some(id) = d.maximise {
            let max = get(id);
            self.require(
                max.y == close.y
                    && max.h == close.h
                    && max.w == close.w
                    && self.along(close) - self.end(max) == px(buttons::GAP)
                    && self.along(max) - self.end(title) >= px(8.),
                "maximise outside title group",
            );
        }
        let children = tree.shown_children(root);
        let row = tree.shown_children(d.strip);
        self.require(
            row.len() == 1
                && tree.shown_children(row[0]).first() == Some(&d.title)
                && tree.shown_children(row[0]).last() == Some(&d.close)
                && tree.get::<crate::chrome::CaptionButton>(d.close).is_some(),
            "missing or buried close",
        );
        self.require(
            children.len() == 2
                && children.first() == Some(&d.strip)
                && tree.holder(d.card) == children.get(1).copied(),
            "dialog needs a strip and one card ground",
        );
        self.require(
            card == Pixels::new(
                px(16.),
                strip.bottom() + px(16.),
                width - 2 * px(16.),
                d.room.height - strip.bottom() - px(16.) - px(17.),
            ),
            "card margins",
        );
        let mut lowest = 0;
        for id in [d.accept, d.cancel].into_iter().flatten() {
            let at = get(id);
            self.require(
                card.common(at) == at && at.y >= get(d.body).bottom() + px(12.),
                "dialog button outside foot",
            );
            lowest = lowest.max(at.bottom());
        }
        self.require(
            lowest == 0 || (card.bottom() - px(12.) - lowest).abs() <= px(2.),
            "dialog buttons above foot",
        );
        let Some(w) = tree.widget(d.title) else {
            self.require(false, "missing title");
            return;
        };
        let scale = d.room.scale;
        let (lead, trail) = crate::measure::padding(
            setter.extent(w.name(), &Setting::line(heading)).height,
            scale,
        );
        let room = dpi.dips(title.w) - lead - trail;
        let ink = setter
            .paragraph(
                w.name(),
                &Setting {
                    style: heading,
                    room,
                    fit: Fit::Ellipsis,
                    align: Align::Start,
                },
            )
            .and_then(|p| p.ink());
        let bearing = ink.map(|r| {
            if self.rtl {
                room - r.end_x() + trail
            } else {
                lead + r.x
            }
        });
        let cross = ((close.w as f32 - 10. * scale) / 2.).round_ties_even()
            + 9. * scale
            + (1.3 * scale).max(1.) / 2.;
        let end_gap = self.end(strip) - self.end(close) + close.w - cross.ceil() as i32;
        self.require(
            bearing.is_ok_and(|n| (start + px(n) - end_gap).abs() <= 1),
            "unbalanced title ink",
        );
    }
}
