use super::*;
use crate::stage;
use car_platform::ui::access::Role;
fn field() -> Value {
    decode(
        r#"{"read":true,"attention":false,"view":{"title":"Example","state":"waiting","light":"waiting","state_text":"Waiting","counts":[["Waiting","1"],["Recovering","0"],["Next check","0:42"]],"tasks":[{"name":"Example","interruption_id":"a","thread_id":"t","checked":true,"check_label":"Recover","status":"0:42","reason":"Network problem"}],"paused":false,"toggle_text":"Pause","dashboard_text":"Dashboard"},"menus":[]}"#,
    )
}
#[test]
fn a_plain_popup_waits_for_a_complete_copy() {
    let icon = stage::icon();
    let (actions, _) = stage::actions();
    let mut win = Window::new(&icon.content, actions.clone());
    let clock = Clock::new(Motion::Nothing);
    win.open(Open::Show, icon.rect()).unwrap();
    win.snapshot(&field());
    assert!(
        win.gate
            .present(win.model.field.as_ref(), win.epoch.elapsed())
    );
    win.start(&clock).unwrap();
    win.display.surface.as_mut().unwrap().plain = true;
    for rows in [None, Some(0), Some(1)] {
        win.display
            .surface
            .as_ref()
            .unwrap()
            .layer
            .plain_rows
            .set(rows);
        assert!(!win.tick(&clock, &icon).unwrap().1, "copied {rows:?}");
    }
    let s = win.display.surface.as_ref().unwrap();
    s.layer
        .plain_rows
        .set(Some(s.picture.as_ref().unwrap().0.size().1));
    assert!(win.tick(&clock, &icon).unwrap().1);
    win.hide();
    actions.log.flush(Duration::from_secs(1));
}

#[test]
fn ledger_popup_fit_and_held_scene() {
    stage::TEXT.set(1.75);
    stage::DAY.set((2026, 12, 25));
    let icon = stage::icon();
    let (actions, _) = stage::actions();
    let mut win = Window::new(&icon.content, actions.clone());
    let clock = Clock::new(Motion::OnceOnly);
    win.open(Open::Select { keyboard: true }, icon.rect())
        .unwrap();
    assert!(!win.tick(&clock, &icon).unwrap().1);
    assert_eq!(win.openings(), 0);
    win.snapshot(&field());
    let (next, shown) = win.tick(&clock, &icon).unwrap();
    assert!(shown);
    assert_eq!(win.openings(), 1);
    let layer = win.display.surface.as_ref().unwrap();
    assert!(layer.layer.focus.get().is_some());
    assert_eq!(layer.layer.frames.borrow()[0].1, 255);
    assert!(
        layer
            .shown
            .as_ref()
            .unwrap()
            .layout
            .plan
            .items
            .iter()
            .any(|v| text(v, "kind") == "scene")
    );
    assert!(!layer.animated && next.unwrap() > BREATH);
    let fit = layer.fit.unwrap();
    assert!(fit > 1.);
    let mut full = field();
    let mut view = get(&full, "view").clone();
    let tasks = (0..18)
        .map(|i| {
            let mut task = list(get(&view, "tasks"))[0].clone();
            set(&mut task, "interruption_id", i.to_string());
            task
        })
        .collect::<Vec<_>>();
    set(&mut view, "tasks", Value::Array(tasks));
    set(&mut full, "view", view);
    win.snapshot(&field());
    win.layout(&clock, &icon).unwrap();
    assert_eq!(win.display.surface.as_ref().unwrap().fit, Some(fit));
    win.snapshot(&full);
    win.layout(&clock, &icon).unwrap();
    let reduced = win.display.surface.as_ref().unwrap().fit.unwrap();
    assert!(reduced < fit);
    assert!(win.painted().unwrap().layout.plan.size[1] <= 940);
    win.hide();
    assert!(win.display.surface.is_none() && !win.visible());
    win.open(Open::Show, icon.rect()).unwrap();
    assert!(win.tick(&clock, &icon).unwrap().1);
    assert_eq!(win.openings(), 2);
    assert!(win.display.surface.as_ref().unwrap().fit.unwrap() < fit);
    win.hide();
    actions.log.flush(Duration::from_secs(1));
}
#[test]
fn ledger_names_every_locale() {
    let mut tree = Tree::default();
    for &locale in car_words::l10n::LOCALES {
        let catalog = stage::catalog(locale);
        let mut value = get(&field(), "view").clone();
        let word = |key| text(&catalog, key).to_owned();
        set(&mut value, "title", word("tray.title"));
        set(&mut value, "toggle_text", word("menu.pause"));
        set(&mut value, "dashboard_text", word("menu.open"));
        let mut row = list(get(&value, "tasks"))[0].clone();
        set(&mut row, "check_label", word("popup.a11y_off"));
        set(&mut value, "tasks", Value::Array(vec![row.clone()]));
        let build = |tree: &mut Tree, v: Value| {
            let view = PopupView::read(v).unwrap();
            let l = layout::layout(&view, 1., locale, &super::super::tests::Measure);
            tree.build(&view, &l, &catalog, (0, 0), l.keys.first())
        };
        let (before, focus) = build(&mut tree, value.clone());
        assert_eq!(before[0].said.name, word("tray.title"));
        let switch = before.iter().find(|n| n.said.role == Role::Switch).unwrap();
        assert_eq!(
            switch.said.name,
            format!("{}: Example", word("popup.a11y_off"))
        );
        assert_eq!(switch.said.help, word("popup.a11y_off"));
        assert_eq!(Some(switch.key), focus);
        let labels = before
            .iter()
            .filter(|n| n.said.role == Role::Button)
            .map(|n| n.said.name.as_ref())
            .collect::<Vec<_>>();
        assert_eq!(labels, [word("menu.pause"), word("menu.open")]);
        assert!(before.iter().all(|n| !n.said.name.is_empty()), "{locale}");
        set(&mut row, "status", "0:41");
        set(&mut value, "tasks", Value::Array(vec![row]));
        let (after, now) = build(&mut tree, value);
        assert_eq!(focus, now);
        assert!(
            after
                .iter()
                .zip(&before)
                .any(|(a, b)| a.said.value != b.said.value)
        );
        for (a, b) in after.iter().zip(&before) {
            if a.said.value != b.said.value {
                assert!(a.said.quiet_value)
            }
            assert_eq!(
                (a.key, &a.said.name, a.said.live),
                (b.key, &b.said.name, b.said.live)
            );
        }
    }
}

/// A popup that stands, its layer and its icon.
fn standing() -> (Window, Icon, Clock, std::sync::mpsc::Receiver<Action>) {
    let icon = stage::icon();
    let (actions, asked) = stage::actions();
    let mut win = Window::new(&icon.content, actions);
    let clock = Clock::new(Motion::OnceOnly);
    let mut f = field();
    set(
        &mut f,
        "menus",
        decode(r#"[["a",[{"text":"a","enabled":true,"action":["postpone","a",1]}]]]"#),
    );
    win.snapshot(&f);
    win.open(Open::Show, icon.rect()).unwrap();
    assert!(win.tick(&clock, &icon).unwrap().1);
    (win, icon, clock, asked)
}
fn asked(rx: &std::sync::mpsc::Receiver<Action>) -> String {
    format!("{:?}", rx.recv_timeout(Duration::from_secs(5)).unwrap())
}

#[test]
fn a_press_that_waits_is_done_before_the_icon_closes_the_popup() {
    // The popup's own switch.
    let (mut win, icon, clock, rx) = standing();
    let s = win.display.surface.as_ref().unwrap();
    let plan = &s.shown.as_ref().unwrap().layout.plan;
    let (key, r) = plan
        .targets
        .iter()
        .enumerate()
        .map(|(i, t)| (s.shown.as_ref().unwrap().layout.keys[i].clone(), t.1))
        .find(|(k, _)| k == &decode(r#"["check","a"]"#))
        .unwrap();
    let point = ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
    let press = |down| Input::Button {
        point,
        right: false,
        down,
    };
    s.layer
        .events
        .borrow_mut()
        .extend([press(true), press(false)]);
    win.settle(&clock, &icon);
    win.hide();
    let told = asked(&rx);
    assert!(told.contains("SetInterruptionRecovery"), "{key:?} {told}");
    // A row's menu.
    let (mut win, icon, clock, rx) = standing();
    win.display.focus = Some(key);
    win.context(None, &icon, &clock);
    let menu = win.display.menu.as_ref().unwrap();
    menu.window
        .press_for_tests([Input::Key(0x28), Input::Key(13)]);
    win.settle(&clock, &icon);
    win.hide();
    assert!(asked(&rx).contains("Postpone"));
}

#[test]
fn a_native_menu_closed_from_another_program_takes_the_popup_with_it() {
    for left in [false, true] {
        let (mut win, _, clock, _) = standing();
        let (tell, over) = std::sync::mpsc::channel();
        let native = menu_window::Native::start(
            move |owner| {
                owner.leave(left);
                None
            },
            move || tell.send(()).unwrap(),
        )
        .unwrap();
        win.display.native = Some((native, vec![]));
        over.recv_timeout(Duration::from_secs(5)).unwrap();
        win.row_tick(&clock);
        assert!(win.display.native.is_none());
        assert_eq!(win.visible(), !left);
    }
}

#[test]
fn a_held_switch_cannot_reverse_its_order() {
    for key in [decode(r#"["toggle"]"#), decode(r#"["check","a"]"#)] {
        let (mut win, icon, clock, _rx) = standing();
        let layout = &win.painted().unwrap().layout;
        let r = layout.plan.targets[layout.keys.iter().position(|k| k == &key).unwrap()].1;
        let press = |down| Input::Button {
            point: ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2),
            right: false,
            down,
        };
        win.input(press(true), &icon, &clock);
        let mut next = field();
        let mut view = get(&next, "view").clone();
        let mut task = list(get(&view, "tasks"))[0].clone();
        set(&mut task, "checked", false);
        set(&mut view, "tasks", Value::Array(vec![task]));
        set(&mut view, "paused", true);
        set(&mut next, "view", view);
        win.snapshot(&next);
        win.layout(&clock, &icon).unwrap();
        win.input(press(false), &icon, &clock);
        assert!(win.waiting.is_empty(), "{key:?}");
    }
}

#[test]
fn a_missing_shell_rect_does_not_chase_the_pointer() {
    let (mut win, icon, clock, _) = standing();
    icon.tray.missing.set(true);
    win.hide();
    win.open(Open::Show, None).unwrap();
    win.tick(&clock, &icon).unwrap();
    let origin = win.painted().unwrap().origin;
    stage::POINTER.set(Pixels::new(120, 120, 1, 1));
    win.layout(&clock, &icon).unwrap();
    assert_eq!(win.painted().unwrap().origin, origin);
}
#[test]
fn growing_rows_keep_all_buttons_inside_the_work_area() {
    stage::TEXT.set(2.);
    let (mut win, icon, clock, _) = standing();
    let mut f = field();
    let mut v = get(&f, "view").clone();
    let task = list(get(&v, "tasks"))[0].clone();
    set(&mut v, "tasks", Value::Array(vec![]));
    set(&mut f, "view", v.clone());
    win.snapshot(&f);
    win.open(Open::Show, icon.rect()).unwrap();
    win.tick(&clock, &icon).unwrap();
    let tasks = (0..3)
        .map(|n| {
            let mut row = task.clone();
            set(&mut row, "interruption_id", n.to_string());
            row
        })
        .collect();
    set(&mut v, "tasks", Value::Array(tasks));
    set(&mut f, "view", v);
    win.snapshot(&f);
    win.layout(&clock, &icon).unwrap();
    let p = win.painted().unwrap();
    for (_, r) in &p.layout.plan.targets {
        assert!(
            p.origin.1 + r[1] >= 0 && p.origin.1 + r[3] <= 940,
            "{:?} {:?}",
            p.origin,
            r
        );
    }
}
