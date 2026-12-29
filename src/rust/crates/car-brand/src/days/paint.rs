//! Hit testing for already-built mark geometry.

use super::{MarkShape, marks_checked};
use crate::{
    colour::rgb_checked,
    data::Num,
    error::{Checked, boundary},
    number,
};

fn inside_polygon(points: &[(Num, Num)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let count = points.len();
    for index in 0..count {
        let (x1, y1) = (points[index].0.f(), points[index].1.f());
        let previous = points[(index + count - 1) % count];
        let (x2, y2) = (previous.0.f(), previous.1.f());
        if (y1 > y) != (y2 > y) && x < x1 + (y - y1) * (x2 - x1) / (y2 - y1) {
            inside = !inside;
        }
    }
    inside
}

fn on_line(x: f64, y: f64, line: (f64, f64, f64, f64), width: f64) -> bool {
    let (x1, y1, x2, y2) = line;
    let (dx, dy) = (x2 - x1, y2 - y1);
    let t = number::max(
        0.0,
        number::min(1.0, ((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy)),
    );
    (x - x1 - t * dx).powf(2.0) + (y - y1 - t * dy).powf(2.0) <= width * width / 4.0
}

/// `mark_colour(look, x, y)`: the (red, green, blue) of `look`'s mark at (x, y) in the icon's 32 by 32, or None.
fn mark_colour_checked(look: &str, x: f64, y: f64) -> Checked<Option<[i64; 3]>> {
    mark_colour_of_checked(&marks_checked(look)?, x, y)
}

/// `mark_colour` over a look's shapes already made.
pub(crate) fn mark_colour_of_checked(
    shapes: &[MarkShape],
    x: f64,
    y: f64,
) -> Checked<Option<[i64; 3]>> {
    hit_colour(shapes, x, y).map(rgb_checked).transpose()
}

fn hit_colour(shapes: &[MarkShape], x: f64, y: f64) -> Option<&str> {
    let mut found = None;
    for shape in shapes {
        let (hit, colour) = match shape {
            MarkShape::Poly(points, colour) => (inside_polygon(points, x, y), colour),
            MarkShape::Circle(cx, cy, radius, colour) => (
                (x - cx).powf(2.0) + (y - cy).powf(2.0) <= radius.powf(2.0),
                colour,
            ),
            MarkShape::Line(x1, y1, x2, y2, width, colour) => {
                (on_line(x, y, (*x1, *y1, *x2, *y2), *width), colour)
            }
        };
        if hit {
            found = Some(*colour);
        }
    }
    found
}

boundary!(mark_colour(look: &str, x: f64, y: f64) -> Option<[i64; 3]> = mark_colour_checked);
boundary!(mark_colour_of(shapes: &[MarkShape], x: f64, y: f64) -> Option<[i64; 3]> = mark_colour_of_checked);
