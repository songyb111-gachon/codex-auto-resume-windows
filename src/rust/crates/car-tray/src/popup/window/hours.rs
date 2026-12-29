use super::*;
use crate::{icon::time::WALL, stage};

fn open(field: &Value) -> (Window, Icon, Clock) {
    LAYOUTS.set(0);
    WALL.set(Some(100.));
    let icon = stage::icon();
    let mut win = Window::new(&icon.content, stage::actions().0);
    let clock = Clock::new(Motion::OnceOnly);
    let mut field = field.clone();
    set(&mut field, "attention", false);
    win.snapshot(&field);
    win.open(Open::Select { keyboard: true }, icon.rect())
        .unwrap();
    assert!(win.tick(&clock, &icon).unwrap().1);
    (win, icon, clock)
}

#[test]
fn unchanged_popup_keeps_layout_and_focus() {
    let field = decode(
        r#"{"read":true,"attention":false,"view":{"title":"Example","paused":false,"toggle_text":"Pause","dashboard_text":"Open"},"menus":[]}"#,
    );
    let (mut win, icon, clock) = open(&field);
    let focus = win.display.focus.clone().unwrap();
    for second in 1..3600 {
        clock.tick(Duration::from_secs(second));
        WALL.set(Some(100. + second as f64));
        if second % 60 == 0 {
            win.snapshot(&field);
        }
        let (wait, shown) = win.tick(&clock, &icon).unwrap();
        assert!(shown);
        assert_eq!(LAYOUTS.get(), 1, "second {second}");
        assert!(wait.is_none_or(|d| d > Duration::from_secs(1)));
        assert_eq!(win.display.focus.as_ref(), Some(&focus));
    }
}

#[test]
fn summary_clock_stops_at_zero() {
    compare(r#"{"next_at":103.5,"counts":[[],[],["Next",""]]}"#, 3);
}

#[test]
fn notice_expires_on_the_old_sample() {
    compare(r#"{"notice":"Read","notice_until":104.25}"#, 1);
}

#[test]
fn task_clock_includes_the_change_to_ready() {
    compare(
        r#"{"tasks":[{"due":103.5,"pattern":"In {time}"}],"zero_text":"Ready"}"#,
        4,
    );
    compare(
        r#"{"tasks":[{"due":103.5,"pattern":"Soon"}],"zero_text":"Ready"}"#,
        1,
    );
}

fn compare(source: &str, changes: usize) {
    let field = object([
        ("read", true.into()),
        ("view", decode(source)),
        ("menus", Value::Array(vec![])),
    ]);
    let (mut win, icon, clock) = open(&field);
    let mut layouts = LAYOUTS.get();
    let (mut reference, _, _) = open(&field);
    for second in 0..10 {
        let at = 100. + second as f64;
        clock.tick(Duration::from_secs(second));
        WALL.set(Some(at));
        LAYOUTS.set(0);
        win.tick(&clock, &icon).unwrap();
        layouts += LAYOUTS.get();
        reference.refresh = true;
        reference.tick(&clock, &icon).unwrap();
        let actual = win.display.surface.as_mut().unwrap();
        let fresh = reference.display.surface.as_mut().unwrap();
        assert_eq!(*actual.layer.nodes.borrow(), *fresh.layer.nodes.borrow());
        assert_eq!(actual.layer.focus.get(), fresh.layer.focus.get());
        assert!(
            actual.picture.as_mut().unwrap().0.bytes() == fresh.picture.as_mut().unwrap().0.bytes()
        );
        let expected = win.model.overlay_at(icon::day(), None, at).unwrap();
        assert_eq!(
            win.painted().unwrap().view.as_map(),
            expected.as_map(),
            "{source} at {second}"
        );
    }
    assert_eq!(layouts, 1 + changes, "{source}");
}

#[test]
fn a_late_frame_never_spins_between_samples() {
    let field = decode(r#"{"read":true,"view":{"notice":"Ready","notice_until":105},"menus":[]}"#);
    let (mut win, icon, clock) = open(&field);
    for ms in [4200, 5000] {
        clock.tick(Duration::from_millis(ms));
        WALL.set(Some(100. + ms as f64 / 1000.));
        let (wait, _) = win.tick(&clock, &icon).unwrap();
        assert!(wait.unwrap() >= Duration::from_millis(200));
    }
    clock.tick(Duration::from_millis(5200));
    WALL.set(Some(105.2));
    win.tick(&clock, &icon).unwrap();
    assert_eq!(LAYOUTS.get(), 2);
}

#[test]
fn an_hour_of_countdown_samples_has_no_skipped_view() {
    let mut model = Model::default();
    assert!(model.snapshot(&decode(r#"{"read":true,"attention":false,"view":{"tasks":[{"due":3700,"pattern":"In {time}"}]},"menus":[]}"#)));
    let mut next = 0.;
    let mut layouts = 0;
    let mut shown = None;
    for second in 0..3600 {
        let at = 100. + second as f64;
        let view = model.overlay_at(None, None, at).unwrap();
        if at >= next {
            next = schedule::next_change(&view, at);
            if shown.as_ref() != Some(view.as_map()) {
                layouts += 1;
                shown = Some(view.as_map().clone());
            }
        }
        assert_eq!(shown.as_ref(), Some(view.as_map()));
    }
    assert_eq!(layouts, 3600);
}

thread_local! {pub(super) static LAYOUTS:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};}

#[test]
fn review_late_samples_follow_fractional_expiry() {
    for source in [
        r#"{"notice":"Ready","notice_until":105.1}"#,
        r#"{"tasks":[{"due":105.1,"pattern":"Soon"}],"zero_text":"Ready"}"#,
    ] {
        let field = object([
            ("read", true.into()),
            ("view", decode(source)),
            ("menus", Value::Array(vec![])),
        ]);
        let (mut win, icon, clock) = open(&field);
        for (ms, wall) in [
            (4200, 104.2),
            (5200, 105.2),
            (6200, 106.2),
            (7200, 105.05),
            (8200, 106.05),
        ] {
            clock.tick(Duration::from_millis(ms));
            WALL.set(Some(wall));
            let (wait, _) = win.tick(&clock, &icon).unwrap();
            if ms == 4200 {
                assert_eq!(wait, Some(Duration::from_secs(1)));
            }
            let expected = win.model.overlay_at(icon::day(), None, wall).unwrap();
            assert_eq!(
                win.painted().unwrap().view.as_map(),
                expected.as_map(),
                "{wall}"
            );
        }
    }
}
