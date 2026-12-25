//! The still frame of the day's scene in the tip. The positions and the
//! shapes come from car-brand, including the specks beyond the motif.
use crate::{
    paint::{Canvas, dips},
    plan::*,
    wire::{get, number, text},
    words::flag,
};
use car_brand::days::*;
use car_machine::json::Value;
use car_platform::ui::{
    Colour, Outline, Piece, Point, Rect,
    painter::{Painter, Stroke},
};
use car_ui::{paint::shape::outline, theme::Corner, tree::Paint};

pub(crate) fn colour(hex: &str) -> Colour {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or_default();
    Colour::rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn piece(c: &Canvas, p: &Painter<'_>, shape: Shape, unit: f32, at: impl Fn(f32, f32) -> Point) {
    let n = |i: usize| shape.numbers[i].f() as f32;
    let ink = colour(&shape.colour).at(shape.opacity.f());
    let centre = at(n(0), n(1));
    let radius = n(2) * unit;
    let fill = |o: Outline| match c.drawing.geometry(&o) {
        Ok(g) => p.fill_shape(&g, ink),
        Err(e) => p.fail(e),
    };
    match shape.kind.as_str() {
        "circle" => p.fill_circle(centre, radius, ink),
        "ring" => p.stroke_circle(centre, radius, ink, n(3) * unit),
        "round" => {
            let left = centre.x.min(at(n(0) + n(2), n(1)).x);
            let r = Rect::new(left, centre.y, radius, n(3) * unit);
            if n(4) > 0. {
                fill(outline(r, n(4) * unit, 0.))
            } else {
                p.fill(r, ink)
            }
        }
        "ellipse" => {
            let point = |i: i32| {
                let a = i as f32 * std::f32::consts::TAU / 48.;
                Point::new(
                    centre.x + radius * a.cos(),
                    centre.y + n(3) * unit * a.sin(),
                )
            };
            fill(Outline {
                start: point(0),
                pieces: (1..48).map(|i| Piece::Line(point(i))).collect(),
                closed: true,
            })
        }
        "glow" => {
            let whole = n(3);
            let stops = [(0., 1.), (0.3, 0.55), (0.65, 0.16), (1., 0.)];
            let mut alpha = 0.;
            for i in (0..=64).rev() {
                let t = i as f32 / 64.;
                let pair = stops.windows(2).find(|v| v[1].0 >= t).unwrap();
                let a =
                    pair[0].1 + (pair[1].1 - pair[0].1) * (t - pair[0].0) / (pair[1].0 - pair[0].0);
                let target = shape.opacity.f() * f64::from(a);
                if target > alpha {
                    p.fill_circle(
                        centre,
                        radius * (whole + (1. - whole) * t),
                        colour(&shape.colour).at((target - alpha) / (1. - alpha)),
                    );
                    alpha = target
                }
            }
        }
        "poly" | "stroke" => {
            let closed = shape.kind == "poly";
            let start = usize::from(!closed);
            let path = Outline {
                start: at(n(start), n(start + 1)),
                pieces: (start + 2..shape.numbers.len())
                    .step_by(2)
                    .map(|i| Piece::Line(at(n(i), n(i + 1))))
                    .collect(),
                closed,
            };
            if closed {
                fill(path)
            } else {
                match c.drawing.geometry(&path) {
                    Ok(g) => p.stroke_shape(&g, ink, Stroke::plain(n(0) * unit)),
                    Err(e) => p.fail(e),
                }
            }
        }
        _ => {}
    }
}

pub fn draw(canvas: &Canvas, paint: &Paint<'_, '_>, plan: &Plan, item: &Value) {
    draw_at(canvas, paint, plan, item, 0.)
}
pub fn draw_at(canvas: &Canvas, paint: &Paint<'_, '_>, plan: &Plan, item: &Value, ms: f64) {
    let p = paint.painter;
    let s = p.scale();
    let band = dips(rect(item, "rect"), s);
    let look = text(item, "scene");
    let unit = number(get(item, "unit")).unwrap_or_default() as f32 / s;
    if unit <= 0. {
        return;
    }
    let flipped = plan.rtl;
    let width = plan.size[0] as f32 / s;
    let edge = car_ui::paint::surface_line(s);
    let r = dips(plan.card, s).grown(-edge);
    let radius = paint.skin.theme().radius(Corner::Card, r.h) - edge;
    let clip = match canvas
        .drawing
        .geometry(&outline(r, radius, paint.skin.theme().smoothing()))
    {
        Ok(v) => v,
        Err(e) => return p.fail(e),
    };
    p.within(&clip, |p| {
        p.clipped(band, |p| {
            p.fill(band, colour(DAY_LOOKS.at(look).list()[2].s()));
            let band_width = SPECK_BAND.f() as f32 * unit;
            let mut offset = 0.;
            while offset < band.w {
                for v in speck_frame(look, ms, None).unwrap_or_default() {
                    piece(canvas, p, v, unit, |x, y| {
                        Point::new(
                            if flipped {
                                band.x + offset + x * unit
                            } else {
                                band.end_x() - offset - band_width + x * unit
                            },
                            band.y + y * unit,
                        )
                    })
                }
                offset += band_width
            }
            if flag(item, "scene_shown") {
                let top = if SCENE_FROM_TOP.list().iter().any(|d| d.s() == look) {
                    band.y
                } else {
                    band.end_y() - SCENE_HEIGHT.f() as f32 * unit
                };
                for v in scene_frame(look, ms).unwrap_or_default() {
                    piece(canvas, p, v, unit, |x, y| {
                        let dx = (SCENE_WIDTH.f() as f32 - x) * unit;
                        Point::new(
                            if flipped {
                                band.x + dx
                            } else {
                                band.end_x() - dx
                            },
                            top + y * unit,
                        )
                    })
                }
            }
            let [solid, clear, _, _] = rect(item, "fade");
            let [solid, clear] = [solid, clear].map(|x| {
                if flipped {
                    width - x as f32 / s
                } else {
                    x as f32 / s
                }
            });
            let inner = if flipped { band.end_x() } else { band.x };
            p.fill(
                Rect::new(inner.min(solid), band.y, (solid - inner).abs(), band.h),
                paint.ground,
            );
            let steps = ((clear - solid).abs() * s).round() as i32;
            for i in 0..steps {
                let alpha = (f64::from(i) + 0.5) / f64::from(steps);
                p.fill(
                    Rect::new(clear.min(solid) + i as f32 / s, band.y, 1. / s, band.h),
                    paint.ground.at(if flipped { alpha } else { 1. - alpha }),
                );
            }
        })
    })
}
#[test]
fn all_days_have_the_drawn_kinds_and_coordinates() {
    for look in looks() {
        assert!(DAY_LOOKS.at(look).list()[2].s().starts_with('#'));
        for v in scene_frame(look, 0.)
            .unwrap()
            .into_iter()
            .chain(speck_frame(look, 0., None).unwrap())
        {
            let len = v.numbers.len();
            assert!(
                match v.kind.as_str() {
                    "glow" | "ellipse" | "ring" => len == 4,
                    "circle" => len == 3,
                    "round" => len == 5,
                    "stroke" => len >= 5 && len % 2 == 1,
                    "poly" => len >= 6 && len % 2 == 0,
                    _ => false,
                },
                "{look} {} {len}",
                v.kind
            )
        }
    }
}
