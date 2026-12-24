use super::*;
use crate::controls::{
    curve, middle,
    words::{Margin, Words},
};
use crate::scroll::{TRACK_MARGIN, TRACK_WIDTH};
use crate::theme::{Role, mix};
use car_platform::ui::text::Align;
use car_platform::ui::{Colour, Outline, Piece};

pub(super) struct View {
    pub body: Rect,
    pub step: i32,
    pub tracks: [Rect; 2],
    pub heads: Vec<Rect>,
    pub first: usize,
    pub end: usize,
    y: f32,
    row: f32,
}
impl View {
    pub fn heading(&self, p: Point) -> Option<usize> {
        if p.x < self.body.x || p.x >= self.body.end_x() {
            return None;
        }
        self.heads.iter().position(|r| r.contains(p))
    }
    pub fn hit(&self, list: &List, p: Point) -> (Option<usize>, Option<Rect>) {
        if list.wait.waiting() || !self.body.contains(p) {
            return (None, None);
        }
        let i =
            (((p.y - self.y) * self.step as f32 / self.row).round() as usize) / self.step as usize;
        let Some(row) = list.rows.get(i) else {
            return (None, None);
        };
        let over = self
            .heads
            .iter()
            .zip(&list.columns)
            .find(|(r, c)| row.switch.is_some() && c.switch && p.x >= r.x && p.x < r.end_x());
        (Some(i), over.map(|(r, _)| self.cell(i, *r)))
    }
    pub fn placeholder(&self, i: usize, head: Rect) -> Rect {
        Rect::new(head.x, self.body.y + i as f32 * self.row, head.w, self.row)
    }
    pub fn cell(&self, i: usize, head: Rect) -> Rect {
        Rect::new(head.x, self.y + i as f32 * self.row, head.w, self.row)
    }
    pub fn rows(&self) -> std::ops::Range<usize> {
        self.first..self.end
    }
}
impl List {
    pub(super) fn view(&self, at: Where<'_>) -> View {
        let Where {
            rect,
            flow,
            scale: s,
            clock,
        } = at;
        let px = |d: f32| (d * s).round_ties_even() as i32;
        let dip = |p: i32| p as f32 / s;
        let header = px(self.header);
        let step = px(34.)
            .clamp(16, 255)
            .max((self.font_height * s).ceil() as i32)
            + 1;
        let count = self.rows.len();
        let extent = (count as i32).saturating_mul(step);
        let (m, t) = (px(TRACK_MARGIN), px(TRACK_WIDTH));
        let gutter = px(crate::scroll::GUTTER);
        let (w, h) = (px(rect.w), px(rect.h) - header);
        let mut width = (w - if extent > h { gutter } else { 0 }).max(0);
        let widths_for = |width| {
            if width >= px(160.) && self.columns.iter().any(|c| c.weight > 0) {
                fit(&self.columns, width, s)
            } else {
                let old = self.fitted.borrow();
                if old.len() == self.columns.len() {
                    old.clone()
                } else {
                    self.columns.iter().map(|c| px(c.weight as f32)).collect()
                }
            }
        };
        let mut widths = widths_for(width);
        let across = widths.iter().sum::<i32>() > width;
        let height = (h - if across { gutter } else { 0 }).max(0);
        if extent > height && width == w {
            width = (w - gutter).max(0);
            widths = widths_for(width);
        }
        self.fitted.borrow_mut().clone_from(&widths);
        let mut bars = self.bars.borrow_mut();
        if self.client.replace(Some((width, height, flow))) != Some((width, height, flow)) {
            bars[1].jump(0)
        }
        for bar in bars.iter_mut() {
            bar.native_page = true
        }
        bars[0].rows(
            Extents {
                viewport: (height / step).max(1),
                extent: count as i32,
            },
            s,
        );
        bars[1].set_extents(
            Extents {
                viewport: width,
                extent: widths.iter().sum(),
            },
            s,
        );
        let offset = bars[0].offset(clock) * step;
        let mut x = -bars[1].offset(clock);
        let place = |x, y, w, h| {
            flow.place(Rect::new(dip(x), dip(y), dip(w), dip(h)), rect.w)
                .moved(rect.x, rect.y)
        };
        let heads = widths
            .into_iter()
            .map(|n| {
                let r = place(x, 0, n, header);
                x += n;
                r
            })
            .collect();
        let body = place(0, header, width, height);
        let tracks = [
            if extent > height {
                place(w - m - t, header + m, t, height - 2 * m)
            } else {
                Rect::default()
            },
            if across {
                place(m, header + height + m, width - 2 * m, t)
            } else {
                Rect::default()
            },
        ];
        View {
            body,
            step,
            tracks,
            heads,
            first: (offset / step) as usize,
            end: ((offset + height + step - 1) / step) as usize,
            y: body.y - dip(offset),
            row: dip(step),
        }
    }
    fn draw(&self, w: &Paint<'_, '_>, v: &View) {
        let p = w.painter;
        let s = p.scale();
        let d = |n| exact(n, s);
        let theme = w.skin.theme();
        let colour = |token| theme.colour(token);
        let secondary = colour(Token::Secondary);
        let hc = theme.is_contrast();
        let hair = s.floor().max(1.) / s;
        let line = |box_: Rect| {
            p.fill(
                Rect::new(box_.x, box_.end_y() - hair, box_.w, hair),
                colour(Token::Line),
            )
        };
        let inside = |r: Rect, extra: f32| {
            Rect::new(
                r.x + if w.flow == Flow::RightToLeft {
                    d(4.) + extra
                } else {
                    d(10.)
                },
                r.y,
                (r.w - d(14.) - extra).max(0.),
                r.h,
            )
        };
        let text = |name: &str, r: Rect, ink: Colour| {
            Words::new(name, Role::Body, Align::Start, Margin::Kept).draw_line(
                w,
                r,
                Role::Body,
                ink,
            )
        };
        for (column, &head) in self.columns.iter().zip(&v.heads) {
            line(head);
            let arrow = if let Some(down) = column.descending {
                let size = d(7.);
                let half = middle(size, 0., s);
                let x = if w.flow == Flow::RightToLeft {
                    head.x + d(4.)
                } else {
                    head.end_x() - d(4.) - size
                };
                let y = head.y + middle(head.h, half, s);
                let (base, tip) = if down { (y, y + half) } else { (y + half, y) };
                let arrow = Outline {
                    start: Point::new(x, base),
                    pieces: vec![
                        Piece::Line(Point::new(x + size, base)),
                        Piece::Line(Point::new(x + half, tip)),
                    ],
                    closed: true,
                };
                if let Some(path) = curve(w, &arrow) {
                    p.fill_shape(&path, secondary)
                }
                d(13.)
            } else {
                0.
            };
            text(&column.title, inside(head, arrow), secondary)
        }
        p.clipped(v.body, |_| {
            let measuring = Measuring {
                measure: w.setter,
                text: w.text,
                scale: s,
            };
            let strength = self.wait.strength(w.clock);
            for i in v.rows() {
                let area = v.cell(i, v.body);
                if self.wait.waiting() {
                    continue;
                }
                let Some(row) = self.rows.get(i) else { break };
                let selected = self.selected == Some(i);
                let hot = if self.hot == Some(i) {
                    self.glow.value(w.clock)
                } else if self.left == Some(i) {
                    1. - self.glow.value(w.clock)
                } else {
                    0.
                };
                let ground = if selected {
                    colour(if hc { Token::AccentSoft } else { Token::Inset })
                } else if hc {
                    colour(Token::Card)
                } else {
                    mix(
                        colour(Token::Card),
                        colour(Token::Inset),
                        f64::from(hot) * 0.5,
                    )
                };
                p.fill(area, ground);
                line(area);
                let ink = colour(if hc && selected {
                    Token::OnAccent
                } else if row.quiet {
                    Token::Secondary
                } else {
                    Token::Ink
                });
                let local = Paint { ground, ..*w };
                for (j, (&head, column)) in v.heads.iter().zip(&self.columns).enumerate() {
                    let cell = inside(v.cell(i, head), 0.);
                    let name = row.cells.get(j).map_or("", String::as_str);
                    if column.switch
                        && let Some(switch) = self.switches.get(&row.key)
                    {
                        switch.paint(
                            &local,
                            self.warmth(w.clock, i),
                            Rect::new(
                                cell.x + d(2.),
                                cell.y,
                                (cell.w - 2. * d(2.)).max(0.),
                                cell.h,
                            ),
                        );
                    } else if j == 1
                        && let Some(tone) = row.chip
                    {
                        if !name.is_empty() {
                            let words = Words::new(name, Role::Body, Align::Centre, Margin::None);
                            let line = words.line(&measuring, Role::Body);
                            let width = chip_width(line.width, cell.w, s);
                            let h = line.height + d(6.);
                            let r = w
                                .flow
                                .place(Rect::new(0., middle(cell.h, h, s), width, h), cell.w)
                                .moved(cell.x, cell.y);
                            let ink = if hc && selected {
                                Token::OnAccent
                            } else {
                                tone
                            };
                            w.skin.fill(
                                p,
                                r,
                                crate::theme::Corner::Round,
                                if hc {
                                    ground
                                } else {
                                    theme.tint(Token::Surface, tone)
                                },
                            );
                            words.draw_line(&local, r, Role::Body, colour(ink));
                        }
                    } else {
                        text(
                            name,
                            cell,
                            if j == 0 || hc {
                                ink
                            } else {
                                mix(ink, secondary, 0.4)
                            },
                        )
                    }
                    if j == 0
                        && selected
                        && self.touch.press().focus() != crate::controls::Focus::Away
                    {
                        let x = if w.flow == Flow::RightToLeft {
                            head.end_x() - d(2.)
                        } else {
                            head.x + d(2.)
                        };
                        p.fill(
                            Rect::new(x - 1., cell.y + d(6.), 2., cell.h - 2. * d(6.)),
                            if hc { ink } else { colour(Token::Focus) },
                        );
                    }
                }
            }
            if strength > 0. {
                for i in 0..v.end - v.first {
                    let area = v.placeholder(i, v.body);
                    p.fill(
                        Rect::new(area.x, area.end_y() - hair, area.w, hair),
                        mix(colour(Token::Card), colour(Token::Line), strength.into()),
                    );
                    for (j, &head) in v.heads.iter().enumerate() {
                        let r = inside(v.placeholder(i, head), 0.);
                        let share = crate::skeleton::share(i, j);
                        let width = d(r.w * share).max(r.w.min(d(24.)));
                        let h = crate::skeleton::height(self.font_height, s);
                        let bar = w
                            .flow
                            .place(Rect::new(0., middle(r.h, h, s), width, h), r.w)
                            .moved(r.x, r.y);
                        crate::skeleton::bar(
                            w,
                            bar,
                            self.wait.window.unwrap_or(v.body),
                            colour(Token::Card),
                            strength,
                        );
                    }
                }
            }
        });
    }
}
impl Widget for List {
    fn name(&self) -> &str {
        &self.name
    }
    fn said(&self) -> Said<'_> {
        let mut a = Said::new(access::Role::List, &self.name);
        a.focus = access::Focus::Can;
        if !self.touch.is_ready() {
            a.ready = access::Ready::No
        }
        a
    }
    fn widths(&self, _: &Measuring<'_>) -> Widths {
        Widths {
            least: 160.,
            ideal: self
                .columns
                .iter()
                .map(|c| c.weight as f32)
                .sum::<f32>()
                .max(160.),
        }
    }
    fn height(&self, m: &Measuring<'_>, _: f32) -> f32 {
        self.header + exact(34., m.scale) + 1. / m.scale
    }
    fn paint(&self, w: &Paint<'_, '_>, rect: Rect) {
        let v = self.view(Where {
            clock: w.clock,
            rect,
            scale: w.painter.scale(),
            flow: w.flow,
        });
        let card = w.skin.colour(Token::Card);
        w.painter.fill(rect, card);
        let clip = Rect::new(v.body.x, rect.y, v.body.w, rect.h);
        w.painter.clipped(clip, |_| self.draw(w, &v));
        for (i, bar) in v.tracks.into_iter().enumerate() {
            self.bars.borrow_mut()[i].draw(w, w.painter.pixels(bar), card, i == 1);
        }
    }
}

fn chip_width(text: f32, room: f32, s: f32) -> f32 {
    let layout = &car_brand::checkbox::LAYOUT;
    (text + exact(2. * layout.at("chip_pad_x").f() as f32, s))
        .min(room.max(exact(layout.at("count_min_width").f() as f32, s)))
}
#[test]
fn list_font_without_margins() {
    // Dashboard.cs:3683-3688, SoftTheme.cs:1197-1201,1219-1236, Brand.cs:155-157.
    assert_eq!(chip_width(35., 10., 1.), 24.);
    assert_eq!(chip_width(35., 60., 1.), 35. + 2. * 9.);
}
