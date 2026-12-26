//! SettingsApp.BuildHeader / BuildFooter / FitVersionPill. Every slot is
//! logical until Tree applies the one mirror to chrome and page together.
use crate::{data::Data, hero::Hero, pages::STANDARD, plug::WindowPlug};
use car_platform::ui::{
    Colour, Pixels, Rect,
    dpi::Dpi,
    frame::{Bounds, Button as Command},
};
use car_ui::{
    access::{self, Said},
    audit::{self, Checks, Version},
    chrome::{self, CaptionButton, Spoken},
    clock::Clock,
    controls::{
        button::{Button, Weight},
        pill::Pill,
        tab::{PAD, PAD_LEAST, Stand, Tab},
    },
    layout::{Edges, Flow, Measuring, Style},
    paint::Skin,
    theme::{Role, Theme, Token},
    tree::{Label, NodeId, Paint, Room, Tree, Widget},
};

pub struct Card;
impl Widget for Card {
    fn arrives(&self) -> bool {
        true
    }
    fn overhang(&self) -> f32 {
        // Dirty regions must also cover the dark recipe's wider shadow.
        static REACH: std::sync::LazyLock<f32> = std::sync::LazyLock::new(|| {
            ["light", "dark"]
                .into_iter()
                .flat_map(|name| car_brand::reach("card", Some(name), 1.).expect("brand card"))
                .max()
                .unwrap_or_default() as f32
                + 1.
        });
        *REACH
    }
    fn ground(&self, skin: &Skin) -> Option<Colour> {
        Some(skin.colour(Token::Card))
    }
    fn paint_lift(&self, p: &Paint<'_, '_>, at: Rect) {
        p.skin.card_lift(p.painter, at);
    }
    fn paint(&self, p: &Paint<'_, '_>, at: Rect) {
        p.skin.card_face(p.painter, at);
        p.skin.accent_bar(
            p.painter,
            at,
            car_ui::theme::Corner::Card,
            p.skin.colour(Token::Accent),
            p.flow,
        )
    }
}
struct Strip(String);
impl Widget for Strip {
    fn said(&self) -> Said<'_> {
        Said::new(access::Role::Tabs, &self.0)
    }
}

pub const COMMANDS: [Command; 3] = [Command::Minimise, Command::Maximise, Command::Close];
pub struct Shell {
    pub tree: Tree,
    pub hero: Pixels,
    pub header: chrome::Header,
    pub captions: [NodeId; 3],
    pub tabs: Vec<NodeId>,
    pub names: Vec<&'static str>,
    pub pill: Option<NodeId>,
    pub page: NodeId,
    pub nodes: crate::page::Nodes,
    pub slots: Vec<(NodeId, Pixels)>,
    pub footer: Option<[NodeId; 2]>,
    pub light: NodeId,
    pub labels: [NodeId; 2],
    pub room: Room,
    pub(crate) heading: NodeId,
    pub(crate) pill_in_header: bool,
}

pub struct Layout<'a> {
    pub locale: &'a str,
    pub room: Room,
    pub measure: Measuring<'a>,
    pub theme: &'a Theme,
    pub clock: &'a Clock,
    pub commands: [String; 3],
    pub dirty: bool,
    pub note: bool,
}

struct Builder {
    tree: Tree,
    slots: Vec<(NodeId, Pixels)>,
}
impl Builder {
    fn put(&mut self, holder: NodeId, rect: Pixels, widget: impl Widget) -> NodeId {
        let id = self
            .tree
            .add(holder, Style::default(), Some(Box::new(widget)))
            .unwrap();
        self.slots.push((id, rect));
        id
    }
}

impl Layout<'_> {
    pub fn build(&self, data: &Data, hero: &Hero, plug: &dyn WindowPlug) -> Shell {
        self.mount(data, hero, plug, &mut crate::page::Book::default())
    }
    pub fn mount(
        &self,
        data: &Data,
        hero: &Hero,
        plug: &dyn WindowPlug,
        book: &mut crate::page::Book,
    ) -> Shell {
        let room = self.room;
        let m = &self.measure;
        m.measure.set_scale(room.scale);
        let dpi = Dpi::new((room.scale * 96.).round() as u32);
        let px = |v| dpi.pixels(v);
        let up = |v| m.up(v);
        let mut builder = Builder {
            tree: Tree::new(Style::default(), None),
            slots: vec![],
        };
        let root = builder.tree.root();
        let (dot, [title, detail]) = chrome::hero(&hero.headline, &hero.detail, hero.light);
        let lines = [
            up(title.height(m, 1000.)),
            up(detail.height(m, 1000.)).max(up(m.measure.font_height(Role::Body.style(m.text)))),
        ];
        let mut card = Pixels::new(px(14.), px(12.), room.width - 2 * px(14.), px(76.));
        let mut h = chrome::header_at(card, dpi, Flow::LeftToRight, lines, m.text);
        card.h = h.light.h + 2 * px(15.);
        let top = builder.put(root, card, crate::day::Heading::default());
        let light = builder.put(top, h.light, dot);
        let pages = STANDARD
            .iter()
            .chain(plug.pages().iter().filter(|_| book.tabs_ready()))
            .copied()
            .collect::<Vec<_>>();
        let mut strip = pages
            .iter()
            .chain(plug.held_tabs().iter().filter(|_| book.tabs_ready()))
            .map(|p| {
                Tab::new(
                    plug.tab_text(p.tab)
                        .unwrap_or_else(|| data.word(self.locale, p.tab)),
                    Stand::Strip,
                )
            })
            .collect::<Vec<_>>();
        let mut pill = Pill::new(&hero.version, hero.edition.as_deref());
        let known = !hero.version.is_empty();
        let (pw, ph) = (up(pill.widths(m).ideal), up(pill.height(m, 0.)));
        let ring = px(4.);
        let start = px(14.);
        let end = room.width - px(18.);
        let fit = |tabs: &mut [Tab], taken: i32| {
            for pad in (px(PAD_LEAST)..=px(PAD)).rev() {
                let mut width = 0;
                for tab in tabs.iter_mut() {
                    tab.set_pad(dpi.dips(pad));
                    width += up(tab.widths(m).ideal) + px(2.);
                }
                if width + taken <= end - start {
                    return true;
                }
            }
            false
        };
        let in_row = known && fit(&mut strip, pw + px(12.));
        if !in_row {
            fit(&mut strip, 0);
        }
        let height = strip.iter().map(|t| up(t.height(m, 0.))).max().unwrap_or(0);
        let line_height = height;
        let wrap = strip.len() > STANDARD.len();
        let mut positions = Vec::new();
        let mut x = start;
        let mut offset = 0;
        for tab in &strip {
            let width = up(tab.widths(m).ideal);
            if wrap && x > start && x + width > end {
                offset += line_height;
                x = start;
            }
            positions.push((x, offset, width));
            x += width + px(2.);
        }
        let height = line_height + offset;
        let y = card.bottom() + px(2.) + px(4.);
        let pill_in_header = known && !in_row;
        let pill_y = if pill_in_header {
            h.detail.w = card.right() - px(4.) - pw - px(12.) - h.detail.x;
            h.headline.bottom() + (h.light.bottom() - h.headline.bottom() - ph) / 2
        } else {
            y + (height - ph) / 2
        };
        let labels = [
            builder.put(top, h.headline, title),
            builder.put(top, h.detail, detail),
        ];
        let mut places = [h.caption.minimise, h.caption.maximise, h.caption.close].into_iter();
        let captions = std::array::from_fn(|i| {
            let at = places.next().flatten().unwrap().at;
            builder.put(
                top,
                at,
                CaptionButton::new(COMMANDS[i], &self.commands[i], self.theme),
            )
        });
        let nav = builder.put(
            root,
            Pixels::new(start, y, end - start, height),
            Strip(data.word(self.locale, "nav.settings")),
        );
        let mut tabs = Vec::new();
        for ((spec, mut tab), (x, dy, width)) in pages.iter().zip(strip).zip(positions) {
            tab.set_chosen(self.clock, spec.name == data.page);
            tabs.push(builder.put(nav, Pixels::new(x, y + dy, width, line_height), Spoken(tab)));
        }
        let pill = known.then(|| {
            pill.set_rises(in_row);
            pill.follow(self.clock, self.theme, self.theme.day());
            builder.put(
                if in_row { nav } else { top },
                Pixels::new(
                    if in_row { end } else { card.right() - px(4.) } - pw,
                    pill_y,
                    pw,
                    ph,
                ),
                Spoken(pill),
            )
        });
        let page = builder.tree.add(root, Style::default(), None).unwrap();
        let mut bottom = room.height;
        let footer = (data.page == "settings").then(|| {
            let restore = Button::new(data.word(self.locale, "action.restore"), Weight::Plain);
            let save = Button::new(
                data.word(self.locale, "action.save"),
                if self.dirty {
                    Weight::Primary
                } else {
                    Weight::Plain
                },
            );
            let sw = up(save.widths(m).ideal);
            let rw = up(restore.widths(m).ideal);
            let sx = card.right() - px(12.) - sw;
            let rx = sx - px(9.) - rw;
            let bh = up(save
                .height(m, dpi.dips(sw))
                .max(restore.height(m, dpi.dips(rw))));
            let note = Label::new(
                data.word(self.locale, "note.reopen_pending"),
                Role::Body,
                Token::Secondary,
            )
            .note(6);
            let nx = card.x + px(18.);
            let nw = (rx - px(9.) - px(8.) - nx).max(0);
            let nh = if self.note && nw > 0 {
                up(note.height(m, dpi.dips(nw)))
            } else {
                0
            };
            let fh = nh.max(bh) + 2 * px(10.);
            let fy = room.height - px(12.) - fh;
            bottom = fy - px(10.);
            let foot = builder.put(root, Pixels::new(card.x, fy, card.w, fh), Card);
            if self.note {
                builder.put(foot, Pixels::new(nx, fy + (fh - nh) / 2, nw, nh), note);
            }
            let by = fy + (fh - bh) / 2;
            [
                builder.put(foot, Pixels::new(rx, by, rw, bh), Spoken(restore)),
                builder.put(foot, Pixels::new(sx, by, sw, bh), Spoken(save)),
            ]
        });
        let mut tree = builder.tree;
        let mut nodes = crate::page::Nodes::default();
        if let Some(spec) = pages.iter().find(|p| p.name == data.page) {
            book.mount(
                *spec,
                &mut crate::page::View {
                    tree: &mut tree,
                    host: page,
                    nodes: &mut nodes,
                    data,
                    locale: self.locale,
                    theme: self.theme,
                    clock: self.clock,
                    room,
                    measure: *m,
                    plug,
                },
            );
        }
        // PageRoom belongs inside SoftPage. Its padding scrolls, the bar
        // stays at the window edge and the first card can cast into the band.
        let top_pad = px(10.) - ring;
        let slot = if tree.page(page).is_some() {
            let style = *tree.style(page);
            tree.set_style(
                page,
                style.pad(Edges {
                    start: 16.,
                    top: dpi.dips(top_pad),
                    end: 17.,
                    bottom: 17.,
                }),
            );
            Pixels::new(0, y + height, room.width, (bottom - y - height).max(0))
        } else if plug.split_page(&data.page) {
            // A split view owns its top gutter and the scrollbar at the far edge.
            Pixels::new(
                px(16.),
                y + height,
                room.width - px(16.),
                (bottom - y - height - px(17.)).max(0),
            )
        } else {
            let page_y = y + height + top_pad;
            Pixels::new(
                px(16.),
                page_y,
                room.width - px(16.) - px(17.),
                (bottom - page_y - px(17.)).max(0),
            )
        };
        builder.slots.push((page, slot));
        plug.built(&mut tree);
        tree.arrange_slots(room, *m, &builder.slots);
        h.light = tree.pixels(light);
        [h.headline, h.detail] = labels.map(|id| tree.pixels(id));
        h.caption.mirrored = room.flow == Flow::RightToLeft;
        for (slot, id) in [
            &mut h.caption.minimise,
            &mut h.caption.maximise,
            &mut h.caption.close,
        ]
        .into_iter()
        .zip(captions)
        {
            slot.as_mut().unwrap().at = tree.pixels(id)
        }
        h.caption.solid = tabs
            .iter()
            .copied()
            .chain(pill)
            .chain(footer.into_iter().flatten())
            .chain([page])
            .map(|id| tree.pixels(id))
            .collect();
        let mut shell = Shell {
            nodes,
            slots: builder.slots,
            tree,
            hero: card,
            header: h,
            captions,
            tabs,
            names: pages.iter().map(|p| p.name).collect(),
            pill,
            page,
            footer,
            light,
            labels,
            room,
            pill_in_header,
            heading: top,
        };
        book.restore(&mut shell);
        if plug.pages().iter().any(|p| p.name == data.page) {
            book.update(&mut crate::page::View {
                tree: &mut shell.tree,
                host: page,
                nodes: &mut shell.nodes,
                data,
                locale: self.locale,
                theme: self.theme,
                clock: self.clock,
                room,
                measure: *m,
                plug,
            });
            if shell.tree.is_stale(room) {
                shell.tree.arrange_slots(room, *m, &shell.slots);
            }
        }
        shell.place_day(self.theme, *m);
        shell
    }
}

impl Shell {
    pub fn audit(&self, skin: &Skin, m: Measuring<'_>) -> Vec<String> {
        let mut lines = audit::audit("window", &self.tree, skin, m, self.room.flow);
        let mut checks = Checks::new(self.room.scale, self.room.flow);
        checks.header(self.hero, &self.header);
        let ring = (4. * self.room.scale).round_ties_even() as i32;
        let faces = self
            .tabs
            .iter()
            .map(|&id| {
                let p = self.tree.pixels(id);
                Pixels::new(p.x + ring, p.y + ring, p.w - 2 * ring, p.h - 2 * ring)
            })
            .collect::<Vec<_>>();
        let pill = self.pill.map(|id| self.tree.pixels(id));
        let need = self
            .pill
            .and_then(|id| self.tree.get::<Spoken<Pill>>(id))
            .map_or(0, |p| m.up(p.widths(&m).ideal));
        let row = Pixels::new(
            self.hero.x,
            faces[0].y,
            self.hero.w,
            faces.last().unwrap().bottom() - faces[0].y,
        );
        checks.tabs(Version {
            hero: self.hero,
            row,
            tabs: &faces,
            next: Some({
                let mut content = self.tree.pixels(self.page);
                content.y +=
                    (self.tree.style(self.page).pad.top * self.room.scale).round_ties_even() as i32;
                content
            }),
            pill,
            words: need,
            text_room: pill.map_or(0, |p| p.w),
            header_words: self
                .pill_in_header
                .then_some([self.header.headline, self.header.detail]),
        });
        lines.extend(checks.lines);
        lines
    }
}
