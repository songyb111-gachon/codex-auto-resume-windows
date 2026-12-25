//! What a window's parts are drawn with (SoftTheme.cs `Soft`): a body with its shadows and its edge, a focus ring, a
//! well, a bar of the accent, the fade at the top of a scrolled page.
//!
//! Every box is laid on whole device pixels, and its outline is made once for each size and corner and moved to where
//! it is wanted.

pub mod depth;
pub mod shape;

use std::cell::{Ref, RefCell};
use std::collections::HashMap;

use car_platform::ui::painter::{Painter, Stroke};
use car_platform::ui::{Colour, Drawing, Geometry, Pixels, Point, Rect, to_dips, to_pixels};

use crate::layout::Flow;
use crate::theme::{Corner, Recipe, Theme, Token, hairline};
use depth::{Cast, Depth, Side};

/// How wide the ring round what has the keyboard is, and how far from it.
pub const RING_WIDTH: f32 = 2.0;
pub const RING_GAP: f32 = 2.0;
/// How wide the bar of the accent down a card's start is.
pub const ACCENT_BAR: f32 = 3.0;
/// How many outlines are kept; past it they are made again.
pub const OUTLINES: usize = 256;

/// How a box is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub corner: Corner,
    pub fill: Colour,
    /// The line round it, inside its edge; `Colour::default()` for none.
    pub edge: Colour,
    /// The shadows it casts and holds.
    pub depth: Option<Recipe>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct OutlineKey {
    size: (i32, i32),
    /// The painter's: an outline is in DIPs, which the same pixels are fewer or more of on another screen.
    scale: u32,
    /// Taken off every side, in 1/1024 of a pixel.
    inset: i32,
    radius: u32,
}

/// The look a window is drawn in, and what is kept of having drawn it.
pub struct Skin {
    drawing: Drawing,
    theme: Theme,
    depth: Depth,
    outlines: RefCell<HashMap<OutlineKey, Geometry>>,
}

impl Skin {
    pub fn new(drawing: &Drawing, theme: Theme) -> Skin {
        Skin {
            drawing: drawing.clone(),
            theme,
            depth: Depth::default(),
            outlines: RefCell::default(),
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The factories a control makes a shape of its own with: a tick, a wedge, an arc.
    pub(crate) fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    pub fn colour(&self, token: Token) -> Colour {
        self.theme.colour(token)
    }

    /// Another look from now on; what was kept of the last one goes. The page has to be drawn again, not laid out.
    pub fn set_theme(&mut self, theme: Theme) {
        if theme != self.theme {
            self.theme = theme;
            self.forget();
        }
    }

    /// Drops the shadows and outlines kept: the window is hidden.
    pub fn forget(&self) {
        self.depth.forget();
        self.outlines.borrow_mut().clear();
    }

    /// How many shadows and outlines are kept.
    pub fn kept(&self) -> usize {
        self.depth.kept() + self.outlines.borrow().len()
    }

    /// The outline of a box of `size` pixels with corners of `radius` DIPs, `inset` DIPs in from its edge on every
    /// side, standing at the origin. The corner of an outline further in is that much less round.
    fn outline(
        &self,
        painter: &Painter<'_>,
        size: (i32, i32),
        radius: f32,
        inset: f32,
    ) -> Option<Ref<'_, Geometry>> {
        let scale = painter.scale();
        let key = OutlineKey {
            size,
            scale: scale.to_bits(),
            inset: (inset * scale * 1024.0).round() as i32,
            radius: (radius * scale * 1024.0).round() as u32,
        };
        let found = self.outlines.borrow().contains_key(&key);
        if !found {
            let rect = Rect::new(0.0, 0.0, to_dips(size.0, scale), to_dips(size.1, scale));
            let made = shape::outline(
                rect.grown(-inset),
                (radius - inset).max(0.0),
                self.theme.smoothing(),
            );
            let made = self
                .drawing
                .geometry(&made.chorded(scale))
                .map_err(|error| painter.fail(error))
                .ok()?;
            let mut outlines = self.outlines.borrow_mut();
            if outlines.len() >= OUTLINES {
                outlines.clear();
            }
            outlines.insert(key, made);
        }
        Ref::filter_map(self.outlines.borrow(), |outlines| outlines.get(&key)).ok()
    }

    fn radius(&self, painter: &Painter<'_>, corner: Corner, pixels: Pixels) -> f32 {
        let side = to_dips(pixels.w.min(pixels.h), painter.scale());
        self.theme.radius(corner, side)
    }

    /// Draws with the outline of `rect` where it stands.
    fn with_outline(
        &self,
        painter: &Painter<'_>,
        rect: Rect,
        corner: Corner,
        inset: f32,
        draw: impl FnOnce(&Painter<'_>, &Geometry),
    ) {
        let pixels = painter.pixels(rect);
        if pixels.w <= 0 || pixels.h <= 0 {
            return;
        }
        let radius = self.radius(painter, corner, pixels);
        if let Some(outline) = self.outline(painter, (pixels.w, pixels.h), radius, inset) {
            painter.moved(rect.at(), |painter| draw(painter, &outline));
        }
    }

    fn shadows(&self, painter: &Painter<'_>, rect: Rect, corner: Corner, cast: Cast) {
        let bounds = painter.pixels(rect);
        let radius = self.radius(painter, corner, bounds);
        // A shadow inside lies in the line round the box, not on it.
        let (bounds, radius) = match cast.side {
            Side::Out => (bounds, radius),
            Side::In => {
                let line = hairline(painter.scale());
                let pixels = to_pixels(line, painter.scale());
                (
                    Pixels::new(
                        bounds.x + pixels,
                        bounds.y + pixels,
                        bounds.w - 2 * pixels,
                        bounds.h - 2 * pixels,
                    ),
                    (radius - line).max(0.0),
                )
            }
        };
        let radius = f64::from(radius) * f64::from(painter.scale());
        self.depth.draw(painter, &self.theme, cast, bounds, radius);
    }

    /// A box: what it casts, its fill, what falls in it, its edge.
    pub fn body(&self, painter: &Painter<'_>, rect: Rect, body: Body) {
        if let Some(recipe) = body.depth {
            self.lift(painter, rect, body.corner, recipe);
        }
        self.face(painter, rect, body);
    }

    fn lift(&self, painter: &Painter<'_>, rect: Rect, corner: Corner, recipe: Recipe) {
        self.shadows(
            painter,
            rect,
            corner,
            Cast {
                recipe,
                side: Side::Out,
                lights: true,
            },
        );
    }

    fn face(&self, painter: &Painter<'_>, rect: Rect, body: Body) {
        self.fill(painter, rect, body.corner, body.fill);
        if let Some(recipe) = body.depth {
            self.shadows(
                painter,
                rect,
                body.corner,
                Cast {
                    recipe,
                    side: Side::In,
                    lights: true,
                },
            );
        }
        self.edge(
            painter,
            rect,
            body.corner,
            body.edge,
            hairline(painter.scale()),
        );
    }

    /// A card on the page.
    pub fn card(&self, painter: &Painter<'_>, rect: Rect) {
        self.card_lift(painter, rect);
        self.card_face(painter, rect);
    }

    /// The card's contribution to the ground beneath all its neighbours.
    pub fn card_lift(&self, painter: &Painter<'_>, rect: Rect) {
        self.lift(painter, rect, Corner::Card, Recipe::Card);
    }

    /// The opaque part of a card, once the ground holds all the lifts.
    pub fn card_face(&self, painter: &Painter<'_>, rect: Rect) {
        self.face(
            painter,
            rect,
            Body {
                corner: Corner::Card,
                fill: self.colour(Token::Card),
                edge: self.colour(Token::Line),
                depth: Some(Recipe::Card),
            },
        );
    }

    /// A well something is written in; `focused` while the keyboard writes there, which its edge says.
    pub fn well(&self, painter: &Painter<'_>, rect: Rect, corner: Corner, focused: bool) {
        self.body(
            painter,
            rect,
            Body {
                corner,
                fill: self.colour(Token::Inset),
                edge: if focused {
                    Colour::default()
                } else {
                    self.colour(Token::Line)
                },
                depth: Some(Recipe::Inset),
            },
        );
        if focused {
            self.edge(painter, rect, corner, self.colour(Token::Focus), RING_WIDTH);
        }
    }

    pub fn fill(&self, painter: &Painter<'_>, rect: Rect, corner: Corner, fill: Colour) {
        if fill.a == 0 {
            return;
        }
        if corner == Corner::Square {
            painter.fill(rect, fill);
            return;
        }
        self.with_outline(painter, rect, corner, 0.0, |painter, outline| {
            painter.fill_shape(outline, fill);
        });
    }

    /// A line `width` wide along the inside of a box's edge.
    pub fn edge(
        &self,
        painter: &Painter<'_>,
        rect: Rect,
        corner: Corner,
        colour: Colour,
        width: f32,
    ) {
        if colour.a == 0 {
            return;
        }
        self.with_outline(painter, rect, corner, width / 2.0, |painter, outline| {
            painter.stroke_shape(outline, colour, Stroke::plain(width));
        });
    }

    /// The ring round what has the keyboard, outside it.
    pub fn ring(&self, painter: &Painter<'_>, rect: Rect, corner: Corner) {
        let out = -(RING_GAP + RING_WIDTH / 2.0);
        let colour = self.colour(Token::Focus);
        self.with_outline(painter, rect, corner, out, |painter, outline| {
            painter.stroke_shape(outline, colour, Stroke::plain(RING_WIDTH));
        });
    }

    /// The bar down the start of a card that says something, inside its edge; only in a design that has one.
    pub fn accent_bar(
        &self,
        painter: &Painter<'_>,
        rect: Rect,
        corner: Corner,
        colour: Colour,
        flow: Flow,
    ) {
        if !self.theme.accent_bar() {
            return;
        }
        let scale = painter.scale();
        let line = hairline(scale);
        let rect = painter.pixels(rect);
        // Whole pixels before it is turned round, so that it is as wide on either side.
        let start = to_pixels(line, scale);
        let wide = to_pixels(ACCENT_BAR, scale).min((rect.w - 2 * start).max(0));
        let bar = flow.place_pixels(Pixels::new(start, 0, wide, rect.h), rect.w);
        let dips = |at: Pixels| {
            let [x, y, w, h] = [at.x, at.y, at.w, at.h].map(|each| to_dips(each, scale));
            Rect::new(x, y, w, h)
        };
        let (rect, bar) = (dips(rect), dips(bar));
        self.with_outline(painter, rect, corner, line, |painter, outline| {
            painter.within(outline, |painter| {
                painter.fill(bar, colour);
            });
        });
    }

    /// The top of a scrolled page: `ground` over it, thinning out downward, so that what goes under it goes softly.
    pub fn fade_top(&self, painter: &Painter<'_>, rect: Rect, ground: Colour) {
        painter.fade(rect, ground, ground.at(0.0));
    }

    /// The pill of a scroll bar in its groove (`groove`, already drawn): the drop it casts stays in the groove, and
    /// it has no light edge.
    pub(crate) fn pill(&self, painter: &Painter<'_>, groove: Rect, pill: Rect, body: Body) {
        if self.theme.depth() {
            let line = hairline(painter.scale());
            let inner = groove.grown(-line);
            let origin = groove.at();
            self.with_outline(painter, groove, Corner::Round, line, |painter, outline| {
                painter.within(outline, |painter| {
                    painter.moved(Point::new(-origin.x, -origin.y), |painter| {
                        painter.clipped(inner, |painter| {
                            let cast = Cast {
                                recipe: Recipe::Control,
                                side: Side::Out,
                                lights: false,
                            };
                            self.shadows(painter, pill, Corner::Round, cast);
                        });
                    });
                });
            });
        }
        self.body(painter, pill, body);
    }
}
