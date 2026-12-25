use super::*;
use std::time::Duration;
#[test]
fn shell_negotiation_repeats_after_explorer_restarts() {
    let mut calls = vec![];
    let mut add = |change, system| {
        calls.push((change, system));
        true
    };
    let hover = Hover::default();
    let v4 = register(&mut add, &hover, false);
    assert!(register(&mut add, &hover, v4));
    use Change::*;
    assert_eq!(
        calls,
        [
            (Add, true),
            (Version, false),
            (Modify, false),
            (Add, false),
            (Version, false),
            (Modify, false)
        ]
    );
    assert!(!register(|change, _| change != Version, &hover, false));
}
#[test]
fn the_two_protocols_do_not_double_dispatch_a_click() {
    use Input::*;
    let point = (-10, 40);
    for (note, old, new) in [
        (0x202, Some(Select(false)), None),
        (0x400, None, Some(Select(false))),
        (0x401, None, Some(Select(true))),
        (0x203, Some(Double), Some(Double)),
        (0x205, Some(Menu), None),
        (0x7b, Some(Menu), Some(Menu)),
        (0x406, None, Some(Tip(point))),
        (0x407, None, Some(Hide(false))),
        (0x200, None, Some(Move)),
        (0x201, None, Some(Hide(true))),
        (0x204, None, Some(Hide(true))),
    ] {
        assert_eq!(callback(false, note, point), old);
        assert_eq!(callback(true, note, point), new);
    }
}
#[test]
fn two_silent_visits_enable_the_system_tip_until_the_shell_speaks() {
    let mut h = Hover::default();
    let t = Instant::now();
    assert!(h.moved(true, t));
    assert!(!h.probe(t + Duration::from_secs(2), false));
    for i in 0..2 {
        assert!(h.moved(true, t));
        assert_eq!(h.probe(t + Duration::from_secs(2), true), i == 1);
    }
    assert!(!h.custom(true));
    assert!(h.opened() && h.custom(true));
    assert!(!h.moved(true, t));
}
#[test]
fn lock_and_disconnect_are_independent() {
    let mut s = Session::default();
    for (msg, held) in [
        (7, true),
        (2, true),
        (8, true),
        (1, false),
        (4, true),
        (3, false),
    ] {
        assert!(s.update(msg));
        assert_eq!(s.held(), held)
    }
}
#[test]
fn the_brand_clock_has_ninety_six_steps_and_the_three_cadences() {
    let fine = ICON_MOTION.at("tray_fine").i();
    let frames = IconFrames::new(16, fine, None).unwrap();
    assert_eq!(frames.heads.len(), 96);
    for (state, at, due) in [
        ("watching", 0., Some(156)),
        ("watching", 14000., Some(31)),
        ("recovering", 0., Some(62)),
        ("failed", 0., Some(62)),
        ("idle", 0., None),
    ] {
        assert_eq!(icon_frame_ms(Some(state), at, false, fine), Ok(due));
        assert_eq!(icon_frame_ms(Some(state), at, true, fine), Ok(None));
        let (pos, level) = icon_frame(Some(state), at, false, fine).unwrap();
        let head = icon_level_colour(icon_head_colour(Some(state)).unwrap(), level as f64).unwrap();
        assert_eq!(frames.compose(pos, head).unwrap().len(), 16 * 16 * 4);
    }
}
