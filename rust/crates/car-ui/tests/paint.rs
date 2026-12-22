//! Bodies, rings, wells and bars as pixels, and a window's surface drawn part by part against the same drawn whole.

mod common;

use std::time::Duration;

use car_platform::ui::device::{Canvas, Driver, Host};
use car_platform::ui::painter::{Bitmap, Ground, Painter};
use car_platform::ui::{Colour, Drawing, Rect};
use car_ui::clock::{Clock, Motion, Pace};
use car_ui::layout::{Flow, Measuring};
use car_ui::paint::{Body, Skin};
use car_ui::scroll::Wheel;
use car_ui::theme::{Appearance, Corner, Design, TextSize, Theme, Token};
use car_ui::tree::{Paint, Room};
use common::SYSTEM;

fn skin(appearance: Appearance, design: Design) -> (Drawing, Skin) {
    let drawing = Drawing::new().unwrap();
    let skin = Skin::new(&drawing, Theme::new(appearance, design, None));
    (drawing, skin)
}

/// What `draw` draws on 200 by 100 pixels of nothing, as the colour at a place.
fn drawn(
    drawing: &Drawing,
    scale: f32,
    draw: impl Fn(&Painter<'_>),
) -> impl Fn(usize, usize) -> Colour {
    let mut picture = Bitmap::new(drawing, 200, 100, scale, Ground::Clear).unwrap();
    picture
        .draw(|painter| {
            painter.clear(Colour::default());
            draw(painter);
        })
        .unwrap();
    let pixels = picture.pixels().unwrap();
    move |x, y| {
        let at = (y * 200 + x) * 4;
        let [b, g, r, a] = pixels[at..at + 4] else {
            panic!("four bytes a pixel");
        };
        Colour { r, g, b, a }
    }
}

const BOX: Rect = Rect::new(20.0, 20.0, 100.0, 40.0);

#[test]
fn a_body_is_its_fill_with_one_line_round_it() {
    let (drawing, skin) = skin(Appearance::Light, Design::Plain);
    let (fill, edge) = (skin.colour(Token::Raised), skin.colour(Token::Danger));
    for scale in [1.0, 1.25, 1.5] {
        let at = drawn(&drawing, scale, |painter| {
            let body = Body {
                corner: Corner::Control,
                fill,
                edge,
                depth: None,
            };
            skin.body(painter, BOX, body);
        });
        let px = |dips: f32| (dips * scale).round() as usize;
        let (left, right, middle) = (px(20.0), px(120.0), px(40.0));
        assert_eq!(at(left - 1, middle), Colour::default());
        assert_eq!(at(left, middle), edge, "{scale}");
        assert_eq!(at(left + 1, middle), fill, "{scale}: a line of one pixel");
        assert_eq!(at(right - 1, middle), edge, "{scale}");
        assert_eq!(at(right, middle), Colour::default());
        assert_eq!(at(left, px(20.0)).a, 0, "its corner is round");
    }
}

#[test]
fn the_ring_stands_two_away_and_is_two_wide() {
    let (drawing, skin) = skin(Appearance::Dark, Design::Soft);
    let focus = skin.colour(Token::Focus);
    let at = drawn(&drawing, 1.0, |painter| {
        skin.ring(painter, BOX, Corner::Control)
    });
    let column: Vec<bool> = (14..22).map(|x| at(x, 40) == focus).collect();
    assert_eq!(
        column,
        [false, false, true, true, false, false, false, false]
    );
}

#[test]
fn the_accent_stands_at_the_start_inside_the_edge() {
    let (drawing, classic) = skin(Appearance::Light, Design::Classic);
    let accent = classic.colour(Token::Accent);
    for (flow, columns) in [
        (Flow::LeftToRight, [21, 22, 23]),
        (Flow::RightToLeft, [116, 117, 118]),
    ] {
        let at = drawn(&drawing, 1.0, |painter| {
            classic.accent_bar(painter, BOX, Corner::Card, accent, flow);
        });
        for x in 0..200 {
            let wanted = if columns.contains(&x) {
                accent
            } else {
                Colour::default()
            };
            assert_eq!(at(x, 40), wanted, "{flow:?} {x}");
        }
    }
    let (drawing, soft) = skin(Appearance::Light, Design::Soft);
    let at = drawn(&drawing, 1.0, |painter| {
        soft.accent_bar(painter, BOX, Corner::Card, accent, Flow::LeftToRight);
    });
    assert_eq!(at(22, 40), Colour::default(), "Soft has none");
}

#[test]
fn a_card_in_high_contrast_is_two_system_colours() {
    let (drawing, skin) = skin(Appearance::Contrast(SYSTEM), Design::Soft);
    let at = drawn(&drawing, 1.0, |painter| skin.card(painter, BOX));
    for x in 0..200 {
        let wanted = match x {
            20 | 119 => SYSTEM.window_frame,
            21..=118 => SYSTEM.window,
            _ => Colour::default(),
        };
        assert_eq!(at(x, 40), wanted, "{x}");
    }
}

#[test]
fn a_page_goes_softly_under_its_top() {
    let (drawing, skin) = skin(Appearance::Light, Design::Soft);
    let ground = skin.colour(Token::Canvas);
    let at = drawn(&drawing, 1.0, |painter| {
        skin.fade_top(painter, Rect::new(0.0, 0.0, 200.0, 20.0), ground);
    });
    let alphas: Vec<u8> = (0..22).map(|y| at(9, y).a).collect();
    assert!(alphas[0] > 240 && alphas[19] < 15 && alphas[20] == 0);
    assert!(alphas.windows(2).all(|pair| pair[0] >= pair[1]));
}

#[test]
fn a_new_theme_drops_what_was_kept_of_the_last() {
    let (drawing, mut skin) = skin(Appearance::Light, Design::Soft);
    let _ = drawn(&drawing, 1.0, |painter| skin.card(painter, BOX));
    assert!(skin.kept() > 0);
    let same = skin.theme().clone();
    skin.set_theme(same);
    assert!(skin.kept() > 0);
    skin.set_theme(Theme::new(Appearance::Dark, Design::Soft, None));
    assert_eq!(skin.kept(), 0);
}

/// A page that scrolls, with lights that breathe, on a swap chain: every frame drawn from what the tree says changed
/// is the frame drawn whole.
#[test]
fn a_window_drawn_part_by_part_is_the_window_drawn_whole() {
    let (drawing, skin) = skin(Appearance::Dark, Design::Soft);
    let setter = common::setter(&drawing, "ko");
    let text = TextSize::default();
    let words = ["세션을 다시 시작합니다", "Retry now", "알림", "5시간 한도"].repeat(5);
    let (mut tree, scroll) = common::page(&words);
    let room = Room {
        width: 700,
        height: 460,
        scale: 1.25,
        flow: Flow::LeftToRight,
    };
    let measuring = Measuring {
        measure: &setter,
        text,
        scale: room.scale,
    };
    let clock = Clock::new(Motion::All);
    let new = || Canvas::new(&drawing, Host::Composition, Driver::Warp, 700, 460, 1.25);
    let mut window = new();
    let mut parts = 0;
    for frame in 0..12u64 {
        let now = Duration::from_millis(40 * frame);
        clock.tick(now);
        if frame == 4 {
            tree.scroll(scroll, |page| page.wheel(&clock, -120, Wheel::Lines(3)));
        }
        tree.arrange(room, measuring);
        tree.settle(&clock);
        let dirty = tree.take_dirty();
        parts += usize::from(!dirty.is_empty() && !dirty.contains(&tree.rect(tree.root())));
        let mut paint = |painter: &Painter<'_>, area: Rect, clock: &Clock| {
            let with = Paint {
                painter,
                skin: &skin,
                setter: &setter,
                clock,
                flow: room.flow,
                text,
                ground: skin.colour(Token::Canvas),
            };
            tree.paint(&with, area);
        };
        window.wait(1000);
        window
            .draw(now, &dirty, &mut |painter, area| {
                paint(painter, area, &clock)
            })
            .unwrap();
        assert!(clock.take_pace() >= Pace::Breath, "the lights breathe");
        // Drawn whole at the same moment, by a clock that notes nothing.
        let mut whole = new();
        let before = tree.take_dirty();
        let still = Clock::new(Motion::All);
        still.tick(now);
        let mut paint = |painter: &Painter<'_>, area: Rect| {
            let with = Paint {
                painter,
                skin: &skin,
                setter: &setter,
                clock: &still,
                flow: room.flow,
                text,
                ground: skin.colour(Token::Canvas),
            };
            tree.paint(&with, area);
        };
        whole.draw(now, &[], &mut paint).unwrap();
        tree.take_dirty();
        for area in before {
            tree.mark_area(area);
        }
        let (parts, whole) = (window.pixels().unwrap(), whole.pixels().unwrap());
        let other = parts.iter().zip(&whole).filter(|(a, b)| a != b).count();
        assert_eq!(other, 0, "frame {frame}: bytes that differ");
    }
    assert!(parts > 8, "{parts}: hardly a frame was drawn in parts");
}
