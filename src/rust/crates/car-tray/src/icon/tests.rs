use super::*;
use std::time::Duration;

#[test]
fn a_restarting_shell_gets_one_add_per_second_until_it_answers() {
    use Change::*;
    let mut icon = crate::stage::icon();
    icon.tray.calls.take();
    icon.tray.refused.borrow_mut().extend([Add, Add]);
    icon.add();
    icon.message(Message::Timer(FRAME), false);
    icon.refresh(false);
    icon.message(Message::Timer(SECOND), false);
    icon.message(Message::Timer(SECOND), false);
    assert_eq!(icon.tray.calls.take(), [Add, Add, Add, Version, Modify]);
}

#[test]
fn a_refused_still_frame_and_its_tip_are_retried() {
    let mut icon = crate::stage::icon();
    icon.motion.frames = Some(IconFrames::new(16, ICON_MOTION.at("tray_fine").i(), day()).unwrap());
    icon.placement.hidden = true;
    icon.tray.calls.take();
    icon.tray.refused.borrow_mut().push_back(Change::Modify);
    icon.refresh(false);
    assert!(icon.motion.key.is_none());
    icon.refresh(false);
    assert!(icon.motion.key.is_some());
    icon.refresh(false);
    assert_eq!(icon.tray.calls.take(), [Change::Modify, Change::Modify]);
}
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

#[test]
fn ledger_flyout_gates_frames() {
    let mut icon = crate::stage::icon();
    icon.motion.frames = Some(IconFrames::new(16, ICON_MOTION.at("tray_fine").i(), day()).unwrap());
    for (hidden, reduced, pace) in [
        (true, false, false),
        (false, false, true),
        (false, true, false),
        (true, false, false),
    ] {
        icon.placement.hidden = hidden;
        crate::plan::set(&mut icon.content.settings, "reduce_motion", reduced);
        icon.refresh(false);
        assert_eq!(icon.motion.moving, pace);
        assert_eq!(icon.motion.pace.is_some(), pace);
    }
}
#[test]
fn ledger_icon_bgra_matches_reference() {
    // FNV-1a of each 16px BGRA frame from ui.tray.motion.IconFrames.compose,
    // tray_fine, no day motif. Intercept only the final HICON allocation.
    let mut motion = Motion {
        frames: Some(IconFrames::new(16, ICON_MOTION.at("tray_fine").i(), None).unwrap()),
        ..Default::default()
    };
    for (state, age, moving, expected) in [
        ("watching", 0., true, 0xc34333fb1a4f2280),
        ("recovering", 521., true, 0xe48c7745b488589b),
        ("failed", 711., true, 0xf49d25c838637145),
        ("waiting", 700., false, 0xe05aaf3b591dc0c9),
    ] {
        motion.state = state;
        motion.moving = moving;
        let bytes = motion.pixels(age).unwrap().unwrap().0;
        let fingerprint = bytes.iter().fold(0xcbf29ce484222325u64, |h, &v| {
            (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(fingerprint, expected, "{state}");
        assert!(motion.pixels(age).unwrap().is_none());
    }
}

#[test]
fn retry_after_a_shell_refusal() {
    let mut icon = crate::stage::icon();
    let tick = |icon: &mut Icon| {
        icon.message(Message::Timer(SECOND), false);
    };
    icon.tray.calls.take();
    icon.tray.refuse.set(true);
    icon.add();
    tick(&mut icon);
    assert_eq!(
        icon.tray
            .calls
            .take()
            .iter()
            .filter(|c| **c == Change::Add)
            .count(),
        2
    );
    icon.tray.refuse.set(true);
    icon.modify();
    tick(&mut icon);
    assert!(icon.tray.calls.take().len() >= 2);
    tick(&mut icon);
    assert!(icon.tray.calls.take().is_empty());
}
