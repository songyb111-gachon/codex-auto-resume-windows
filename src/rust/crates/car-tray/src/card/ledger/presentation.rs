use super::*;

impl Card {
    pub(crate) fn queue_cancel(&mut self) {
        set(
            &mut self.vm,
            "click",
            format!("codex-auto-resume:cancel?i={}", "a".repeat(64)).as_str(),
        );
        self.layer
            .events
            .borrow_mut()
            .extend([true, false].map(|down| Input::Button {
                right: false,
                point: (100, 70),
                down,
            }));
    }
}

#[test]
fn scaled_action_tracks_the_presented_frame() {
    let mut slot = standing_card();
    let c = &mut slot.body;
    c.redraw(&Clock::new(Motion::All)).unwrap();
    let pad = c.picture.as_ref().unwrap().layers.pad;
    c.plan.size = [672, 434];
    c.plan.targets = vec![(0, [32, 334, 328, 402])];
    for (scale, edge) in [(10000, 32), (9890, 35), (9800, 38), (10000, 32)] {
        c.last = Some((0, 0, 128, 0, scale));
        assert_eq!(c.hit((pad + edge - 1, pad + 365)), None, "background hit");
        assert_eq!(c.hit((pad + edge, pad + 365)), Some(0));
    }
}

#[test]
fn single_button_grows_only_when_the_label_needs_it() {
    let vm = decode(
        r#"{"locale":"ja","title":"Example","line":"Example","actions":[{"label":"Open","primary":true,"target":["action",0]}]}"#,
    );
    for factor in [1, 2] {
        for width in [100, 124, 130] {
            struct Measured(i32);
            impl Measure for Measured {
                fn size(&self, role: &str, _: &str, _: i32, _: bool) -> (i32, i32) {
                    (if role == "button" { self.0 } else { 20 }, 16)
                }
                fn metrics(&self, _: &str) -> (f64, f64) {
                    (10., 8.)
                }
                fn ink(&self, _: &str, _: &str) -> (i32, i32) {
                    (0, 0)
                }
            }
            let raw = layout(&vm, factor as f64, &Measured(width * factor)).unwrap();
            let p = plan(&raw).unwrap();
            let [left, _, right, _] = rect(p.items.last().unwrap(), "rect");
            assert_eq!(right, 308 * factor);
            assert_eq!(right - left, width.max(124) * factor, "clipped label");
        }
    }
}

#[test]
fn measured_card_fits_the_work_area_after_wrapping() {
    let row = include_str!("../../../tests/popup.jsonl")
        .lines()
        .map(decode)
        .find(|r| {
            text(r, "surface") == "card"
                && text(get(r, "vm"), "locale") == "ja"
                && get(get(get(r, "expected"), "plan"), "size") == &decode("[672,536]")
        })
        .unwrap();
    let icon = stage::icon();
    let mut sample = get(&row, "vm").clone();
    // Font metrics vary by system. Exercise wrapping even with narrow fallback fonts.
    set(
        &mut sample,
        "line",
        "Example project waiting for a scheduled action. ".repeat(4),
    );
    let vm = &sample;
    stage::TEXT.set(2.);
    let mut screen = Screen {
        work: [0, 0, 1920, 1600],
        whole: [0, 0, 1920, 1600],
        anchor: None,
        dpi: 96.,
    };
    let (_, full, _) = Card::prepare(vm, screen, &icon, "").unwrap();
    assert_eq!(full.scale, 2.);
    screen.work[3] = 960;
    // Also start with the exact recorded Japanese plan, independent of local fonts.
    let (canvas, _, _) = Card::prepare(get(&row, "vm"), screen, &icon, "").unwrap();
    let recorded = screen
        .fit(2., |scale| {
            if scale == 2. {
                return plan(get(get(&row, "expected"), "plan")).ok_or(());
            }
            canvas.set_scale(scale);
            plan(&layout(get(&row, "vm"), scale, &canvas).unwrap()).ok_or(())
        })
        .unwrap();
    assert!(recorded.scale < 2. && recorded.size[0] <= 960 && recorded.size[1] <= 480);
    let (_, fit, _) = Card::prepare(vm, screen, &icon, "").unwrap();
    assert!(
        fit.size[0] <= 960 && fit.size[1] <= 480,
        "too tall {:?}",
        fit.size
    );
    assert!(fit.scale > 1. && fit.scale < 2.);
}

#[test]
fn reduce_mid_slide_finishes_at_destination() {
    let mut slot = standing_card();
    slot.present(&Clock::new(Motion::All), 1000.).unwrap();
    slot.motion.move_to(1000., vec![100, 200], 0.);
    assert!(slot.motion.moving(1040.));
    slot.present(&Clock::new(Motion::Nothing), 1050.).unwrap();
    assert_eq!(
        slot.motion.place(1050.),
        Some(vec![100, 200]),
        "slide survived"
    );
    assert!(!slot.motion.moving(1050.));
    assert!(slot.motion.slide().is_none());
}

#[test]
fn lost_card_reports_a_refusal_even_if_the_worker_finishes_later() {
    for wait in [false, true] {
        let (actions, rx) = stage::actions();
        let mut slot = standing_card();
        slot.body.queue_cancel();
        slot.messages(&actions, 100.);
        let limit = std::time::Instant::now() + Duration::from_secs(10);
        while wait && slot.body.awaiting_reply() {
            slot.messages(&actions, 110.);
            assert!(std::time::Instant::now() < limit);
        }
        drop(slot);
        let next = || rx.recv_timeout(Duration::from_secs(5));
        assert!(matches!(next(), Ok(Action::NoticeAction(_))));
        assert!(matches!(next(), Ok(Action::Log(_))), "lost refusal");
        assert!(actions.missed_card.load(Ordering::Acquire));
        assert!(rx.try_recv().is_err());
    }
}
