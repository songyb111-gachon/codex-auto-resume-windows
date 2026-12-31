use super::*;

fn waiting_stack() -> (Stack, Icon) {
    let (actions, _) = crate::stage::actions();
    let mut stack = Stack::new(actions);
    let icon = crate::stage::icon();
    for id in 1..=3 {
        let mut n = notice(id, &id.to_string(), true);
        crate::plan::set(
            &mut n,
            "view",
            decode(r#"{"title":"Example","locale":"en","line":"Waiting","actions":[]}"#),
        );
        assert!(stack.add(&n, &icon).unwrap());
    }
    (stack, icon)
}

#[test]
fn cancel_before_overflow_is_answered() {
    let (mut stack, icon) = waiting_stack();
    stack.slots[2].motion.reduced = true;
    stack.slots[2].body.queue_cancel();
    let fourth = decode(
        r#"{"id":4,"view":{"title":"Example","locale":"en","line":"Waiting","actions":[]}}"#,
    );
    stack.show(&fourth, &icon);
    stack.step(&Clock::new(car_ui::clock::Motion::Nothing), &icon);
    let old = stack
        .slots
        .iter_mut()
        .find(|s| s.key == "1")
        .expect("lost cancel");
    let limit = Instant::now() + Duration::from_secs(10);
    while old.body.awaiting_reply() {
        old.messages(&stack.actions, 500.);
        assert!(Instant::now() < limit);
    }
    assert!(old.living() && old.body.failed_for_test());
}

#[test]
fn cancel_before_resize_is_answered() {
    let (mut stack, _) = waiting_stack();
    let old = &mut stack.slots[2];
    old.body.queue_cancel();
    old.messages(&stack.actions, 100.);
    assert!(old.body.awaiting_reply());
    let mut small = screen();
    small.work[3] = 200;
    restack(&mut stack.slots, small, 110., 0.);
    assert!(
        stack.slots.iter().any(|s| s.key == "1" && s.living()),
        "lost cancel"
    );
}

#[test]
fn disabled_before_paint_returns_only_unseen_cards() {
    let (actions, completed) = crate::stage::actions();
    let mut stack = Stack::new(actions);
    let mut icon = crate::stage::icon();
    let clock = Clock::new(car_ui::clock::Motion::All);
    let mut n = decode(
        r#"{"id":1,"stays":true,"view":{"title":"Example","locale":"en","line":"Waiting","actions":[]}}"#,
    );
    stack.add(&n, &icon).unwrap();
    stack.epoch -= Duration::from_secs(1);
    stack.step(&clock, &icon);
    let next = || completed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        next(),
        Action::NoticeComplete {
            id: 1.into(),
            shown: true
        }
    );
    crate::plan::set(&mut n, "id", 2);
    stack.add(&n, &icon).unwrap();
    icon.set_settings(&decode(r#"{"show_tray":false}"#));
    stack.epoch -= Duration::from_secs(1);
    stack.step(&clock, &icon);
    assert_eq!(
        next(),
        Action::NoticeComplete {
            id: 2.into(),
            shown: false
        },
        "lost fallback"
    );
    stack.step(&clock, &icon);
    assert_eq!(stack.slots.len(), 1);
    assert!(completed.try_recv().is_err());
}

#[test]
fn tall_answer_uses_its_own_size_on_shrink() {
    let mut cards = vec![slot(2, "b", true), slot(1, "a", true)];
    cards[0].size = (336, 110);
    cards[1].size = (336, 230);
    cards[1].answering = true;
    let mut small = screen();
    small.work[3] = 300;
    restack(&mut cards, small, 100., 0.);
    let y = cards[1].motion.position.as_ref().unwrap()[1];
    assert!(y >= 0 && y + 230 <= 300, "misplaced answer");
    assert!(!cards[0].living());
}
