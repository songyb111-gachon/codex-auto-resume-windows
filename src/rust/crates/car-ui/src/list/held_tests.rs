//! What a person sees of a list and of its closed drop-down: ledger LED6.
use super::*;
use crate::{
    clock::{Motion, Pace, TRANSITION},
    combo::{Combo, Event as Pick},
    controls::touch::BUSY_HOLD,
    paint::Skin,
    theme::{Appearance, Design, TextSize, Theme},
};
use car_platform::ui::{
    Drawing,
    painter::{Bitmap, Ground},
    text::{Reading, Typesetter},
};
use std::time::Duration;

const WIDE: usize = 300;
fn place(clock: &Clock, flow: Flow, width: f32) -> Where<'_> {
    Where {
        clock,
        rect: Rect::new(0., 0., width, 90.),
        flow,
        scale: 1.,
    }
}
fn list(at: Where<'_>, columns: usize) -> List {
    let mut all: Vec<_> = (0..columns)
        .map(|i| Column::new(format!("Column {i}"), 1, 60., 60.))
        .collect();
    all[1].switch = true;
    let mut l = List::new("Pending", all, 20., 16.);
    let mut row = Row::new("0", vec!["Item".into(); columns]);
    row.switch = Some(true);
    l.replace(at, vec![row]);
    l
}
/// The list as it is drawn at the clock's moment, BGRA.
fn drawn(l: &List, at: Where<'_>) -> Vec<u8> {
    let drawing = Drawing::new().unwrap();
    let skin = Skin::new(&drawing, Theme::new(Appearance::Light, Design::Soft, None));
    let setter = Typesetter::new(&drawing, "en", Reading::LeftToRight);
    let mut bitmap = Bitmap::new(&drawing, WIDE as u32, 90, 1., Ground::Opaque).unwrap();
    bitmap
        .draw(|painter| {
            let ground = skin.colour(Token::Card);
            painter.clear(ground);
            let with = Paint {
                painter,
                skin: &skin,
                setter: &setter,
                clock: at.clock,
                flow: at.flow,
                text: TextSize::default(),
                ground,
            };
            l.paint(&with, at.rect)
        })
        .unwrap();
    bitmap.pixels().unwrap()
}

// SoftCombo.OnKeyDown with Mirror.Of: the arrow that points the way the window reads takes the next choice.
#[test]
fn a_closed_drop_down_takes_the_next_choice_the_way_it_reads() {
    let clock = Clock::new(Motion::Nothing);
    for (flow, next, before) in [
        (Flow::LeftToRight, Key::Right, Key::Left),
        (Flow::RightToLeft, Key::Left, Key::Right),
    ] {
        let at = place(&clock, flow, 200.);
        let mut c = Combo::new("Theme", ["a", "b", "c"].map(String::from).into(), Some(1));
        let mut press = |key| c.handle(at, Input::KeyDown(key)).event;
        assert_eq!(press(next), Some(Pick::Changed(2)));
        assert_eq!(press(next), None, "the last");
        assert_eq!(press(before), Some(Pick::Changed(1)));
        assert_eq!(press(before), Some(Pick::Changed(0)));
        assert_eq!(press(before), None, "the first");
    }
}

// tests/test_gui_mirrored_window.py: a list wider than it is starts at its first column, at the side it reads from.
#[test]
fn a_list_wider_than_it_is_starts_at_its_first_column() {
    let clock = Clock::new(Motion::Nothing);
    for flow in [Flow::LeftToRight, Flow::RightToLeft] {
        let at = place(&clock, flow, 170.);
        let mut l = list(at, 5);
        let v = l.view(at);
        assert!(!v.tracks[1].is_empty(), "it scrolls sideways");
        let first = v.heads[0];
        let last = v.heads[4];
        if flow == Flow::LeftToRight {
            assert_eq!(first.x, at.rect.x);
            assert!(last.end_x() > at.rect.end_x());
        } else {
            assert_eq!(first.end_x(), at.rect.end_x());
            assert!(last.x < at.rect.x);
        }
        // Held to its width, as Install another version's is, it has no bar across.
        l.within = true;
        let v = l.view(at);
        assert!(v.tracks[1].is_empty());
        assert_eq!(v.heads.iter().map(|h| h.w).sum::<f32>(), v.body.w);
    }
}

// Dashboard.PendingSwitch and BusyHold: past the moment the switch says it waits, and the answer gives it back.
#[test]
fn a_switch_dims_only_when_its_answer_is_awaited_past_the_moment() {
    let clock = Clock::new(Motion::All);
    let at = place(&clock, Flow::LeftToRight, WIDE as f32);
    let mut l = list(at, 2);
    clock.tick(Duration::from_secs(1));
    let rest = drawn(&l, at);
    // In time: nothing shows, and nothing is left moving.
    l.awaiting(&clock, "0", true);
    clock.tick(Duration::from_millis(1100));
    assert!(drawn(&l, at) == rest);
    l.awaiting(&clock, "0", false);
    clock.take_pace();
    assert!(drawn(&l, at) == rest);
    assert_eq!(clock.take_pace(), Pace::Still);
    // Late: it fades, the switch and nothing else, and comes back with the answer.
    let since = Duration::from_secs(2);
    clock.tick(since);
    l.awaiting(&clock, "0", true);
    clock.tick(since + BUSY_HOLD + TRANSITION / 2);
    let half = drawn(&l, at);
    clock.tick(since + BUSY_HOLD + TRANSITION);
    let dim = drawn(&l, at);
    assert!(half != rest && half != dim && dim != rest);
    let switch = l.view(at).heads[1];
    for (i, (a, b)) in rest.chunks(4).zip(dim.chunks(4)).enumerate() {
        let (x, y) = ((i % WIDE) as f32, i / WIDE);
        assert!(a == b || x >= switch.x && x < switch.end_x() && (20..55).contains(&y));
    }
    l.awaiting(&clock, "0", false);
    clock.tick(since * 2);
    assert!(drawn(&l, at) == rest);
}

// SoftSkeleton in a mirrored list: each bar at the side its column reads from.
#[test]
fn mirrored_the_waiting_bars_stand_at_each_columns_right() {
    for flow in [Flow::LeftToRight, Flow::RightToLeft] {
        // Nothing moves, so that the bars are one colour.
        let clock = Clock::new(Motion::Nothing);
        let at = place(&clock, flow, WIDE as f32);
        let mut l = list(at, 3);
        l.wait.owner(&clock, true);
        l.wait.begin(&clock);
        clock.tick(Duration::from_secs(1));
        let picture = drawn(&l, at);
        let v = l.view(at);
        let y = v.placeholder(0, v.body).centre().y as usize;
        let row = &picture[y * WIDE * 4..(y + 1) * WIDE * 4];
        let card = &row[..4];
        for (j, head) in v.heads.iter().enumerate() {
            let bar: Vec<_> = (head.x as usize..head.end_x() as usize)
                .filter(|x| &row[x * 4..x * 4 + 4] != card)
                .collect();
            let (first, last) = (bar[0] as f32, bar[bar.len() - 1] as f32 + 1.);
            let share = crate::skeleton::share(0, j);
            assert!((last - first - (head.w - 14.) * share).abs() <= 2.);
            let (near, far) = (first - head.x, head.end_x() - last);
            assert!(
                if flow == Flow::LeftToRight {
                    (near - 10.).abs() <= 1. && far > near
                } else {
                    (far - 10.).abs() <= 1. && near > far
                },
                "{flow:?} {j}: {near} {far}"
            );
        }
    }
}
