use super::*;
use std::rc::Rc;
fn notice(id: i32, key: &str, sticky: bool) -> Value {
    object([
        ("id", id.into()),
        ("key", key.into()),
        ("stays", sticky.into()),
    ])
}
fn screen() -> Screen {
    Screen {
        dpi: 96.,
        work: [0, 0, 1920, 1040],
        whole: [0, 0, 1920, 1080],
        anchor: Some([1800, 1045, 1824, 1069]),
    }
}
fn slot(id: i32, key: &str, sticky: bool) -> Slot<()> {
    Slot::new((), (336, 180), &notice(id, key, sticky), 0., false, 6000.)
}
#[test]
fn a_failed_replacement_leaves_the_previous_card_live() {
    let mut slots = vec![slot(1, "a", true), slot(2, "b", false)];
    restack(&mut slots, screen(), 0., 0.);
    let original = slots[1].motion.clone();
    let result = try_admit(&mut slots, slot(3, "b", true), 5., |slots, delay| {
        restack(slots, screen(), 5., delay);
        panic!("failed after placement")
    });
    assert!(result.is_err());
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[1].id, Some(2.into()));
    assert_eq!(slots[1].motion, original);
    assert!(!slots[1].replaced);
}
#[test]
fn failed_frames_leave_no_slot_or_second_completion() {
    for panic in [false, true] {
        let mut slots = vec![slot(1, "a", false), slot(2, "b", false)];
        let mut events = vec![];
        visit(
            &mut slots,
            |s| {
                if s.key == "a" {
                    assert!(!panic);
                    Err(())
                } else {
                    s.seen = true;
                    Ok(())
                }
            },
            |a| events.push(a),
        );
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].key, "b");
        visit(&mut slots, |_| Err(()), |a| events.push(a));
        assert!(slots.is_empty());
        assert_eq!(
            events,
            [
                Action::NoticeComplete {
                    id: 1.into(),
                    shown: false
                },
                Action::NoticeComplete {
                    id: 2.into(),
                    shown: true
                }
            ]
        )
    }
}
#[test]
fn closed_window_drops_in_the_same_pass_even_if_the_next_tick_is_never_due() {
    let owned = Rc::new(());
    let weak = Rc::downgrade(&owned);
    let mut slots = vec![Slot::new(
        owned,
        (336, 180),
        &notice(1, "a", false),
        0.,
        true,
        6000.,
    )];
    visit(
        &mut slots,
        |s| {
            s.motion.frame(6000.).unwrap();
            Ok(())
        },
        |_| {},
    );
    assert!(slots.is_empty());
    assert!(weak.upgrade().is_none())
}
#[test]
fn sticky_survives_and_hover_holds_every_card_then_gives_grace() {
    let mut cards = vec![slot(1, "a", true), slot(2, "b", false)];
    cards[0].hover = true;
    hover(&mut cards, 6200.);
    for c in &mut cards {
        assert_eq!(c.motion.frame(20000.).unwrap().alpha, 1.);
        assert!(c.motion.paused)
    }
    cards[0].hover = false;
    hover(&mut cards, 20000.);
    assert_eq!(cards[1].motion.wait_ms(20000.), Some(model::HOVER_GRACE_MS));
    assert_eq!(cards[0].motion.wait_ms(20000.), None);
    assert_eq!(cards[0].motion.frame(1e9).unwrap().alpha, 1.);
}
#[test]
fn replacement_is_delayed_and_counts_as_shown_even_when_superseded_early() {
    let mut cards = vec![slot(1, "a", false)];
    let (_, delay) = admit(&mut cards, slot(2, "a", true), 0.);
    assert_eq!(delay, model::SWAP_MS);
    assert_eq!(cards[0].motion.frame(100.).unwrap().alpha, 0.);
    let mut events = vec![];
    visit(
        &mut cards,
        |s| {
            s.motion.frame(131.).unwrap();
            Ok(())
        },
        |a| events.push(a),
    );
    assert_eq!(cards.len(), 1);
    assert_eq!(
        events,
        [Action::NoticeComplete {
            id: 1.into(),
            shown: true
        }]
    );
}
#[test]
fn three_live_cards_retarget_the_slide_on_a_smaller_monitor() {
    let mut cards = vec![];
    for id in 1..=4 {
        admit(&mut cards, slot(id, "", false), 0.);
        restack(&mut cards, screen(), 0., 0.)
    }
    assert_eq!(cards.iter().filter(|s| s.living()).count(), 3);
    assert!(cards[1].motion.slide().is_some());
    let second = Screen {
        dpi: 144.,
        work: [-1200, 0, 0, 340],
        whole: [-1200, 0, 0, 380],
        anchor: Some([-100, 341, -80, 366]),
    };
    restack(&mut cards, second, 500., 0.);
    assert_eq!(cards.iter().filter(|s| s.living()).count(), 1);
    assert!(cards[0].motion.place(1000.).unwrap()[0] < 0);
    assert_eq!(second.scale(2.), 1.5);
    assert_eq!(screen().scale(2.), 2.);
}
