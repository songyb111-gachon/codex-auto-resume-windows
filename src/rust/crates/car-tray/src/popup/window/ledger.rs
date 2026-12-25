use super::*;
use crate::stage;
use car_platform::ui::access::Role;
fn field() -> Value {
    decode(
        r#"{"read":true,"attention":false,"view":{"title":"Example","state":"waiting","light":"waiting","state_text":"Waiting","counts":[["Waiting","1"],["Recovering","0"],["Next check","0:42"]],"tasks":[{"name":"Example","interruption_id":"a","thread_id":"t","checked":true,"check_label":"Recover","status":"0:42","reason":"Network problem"}],"paused":false,"toggle_text":"Pause","dashboard_text":"Dashboard"},"menus":[]}"#,
    )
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
    win.snapshot(&full);
    win.layout(&clock, &icon).unwrap();
    assert_eq!(win.display.surface.as_ref().unwrap().fit, Some(fit));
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
