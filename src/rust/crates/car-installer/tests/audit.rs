use car_installer::{
    native::typesetter,
    view::Layout,
    window::{Action, Window},
    *,
};
use car_platform::ui::{Colour, Drawing};
use car_ui::{
    audit::audit,
    clock::Clock,
    layout::{Flow as Direction, Measuring},
    paint::Skin,
    theme::{Appearance, Design, SystemColours, TextSize, Theme},
};
use std::time::Duration;

fn cases(locale: &str) -> Vec<Window> {
    let base = Facts {
        home: r"C:\Users\ExampleUser\.codex-auto-resume".into(),
        version: "0.6.29-beta.3".into(),
        from: "0.6.28".into(),
        accounts: true,
        shortcut: true,
        ..Default::default()
    };
    let fresh = Flow::setup(base.clone(), &[]);
    let advanced = Flow::setup(
        Facts {
            edition: Edition::Advanced,
            choices_left: true,
            ..base.clone()
        },
        &[],
    );
    let switch = Flow::setup(
        Facts {
            installed: Some(Edition::Advanced),
            inside: Some("Codex".into()),
            ..base.clone()
        },
        &[],
    );
    let upgrade = Flow {
        notes: Some("## v0.6.29".into()),
        ..Flow::setup(
            Facts {
                installed: Some(Edition::Standard),
                ..base.clone()
            },
            &[],
        )
    };
    let repair = Flow::setup(
        Facts {
            installed: Some(Edition::Standard),
            from: base.version.clone(),
            ..base.clone()
        },
        &[],
    );
    let remove = Flow::setup(base.clone(), &["-Uninstall"]);
    let update = Flow::update(base.clone(), false);
    let pick = Flow::update(base, true);
    let mut cases = Vec::new();
    let clock = Clock::at_moment(Duration::ZERO);
    for f in [
        fresh, advanced, switch, upgrade, repair, remove, update, pick,
    ] {
        for &page in f.pages() {
            let mut w = Window::new(f.clone(), Words::new(locale));
            if page == Page::Confirm && f.maintaining {
                w.flow.choose(true)
            }
            w.page = page;
            if page == Page::Progress {
                w.warning = f.another;
                w.log_shown = !f.repair();
            }
            if page == Page::Finish {
                w.ended(&clock, if f.edition_change() { 42 } else { 0 }, true);
                assert_eq!(w.page, page)
            }
            w.focus = w.tabs().first().copied();
            cases.push(w)
        }
    }
    cases
}

#[test]
fn all_sheets_fit_and_their_controls_have_names() {
    let drawing = Drawing::new().unwrap();
    let white = Colour::rgb(255, 255, 255);
    let black = Colour::rgb(0, 0, 0);
    let contrast = Appearance::Contrast(SystemColours {
        window: black,
        window_text: white,
        window_frame: white,
        control: black,
        grey_text: white,
        highlight: white,
        highlight_text: black,
    });
    let mut skins = Vec::new();
    for design in Design::ALL {
        for appearance in [Appearance::Light, Appearance::Dark, contrast] {
            skins.push(Skin::new(&drawing, Theme::new(appearance, design, None)));
        }
    }
    let clock = Clock::at_moment(Duration::ZERO);
    let mut count = 0;
    for &locale in car_words::l10n::OFFERED {
        let flow = Direction::of(locale);
        let setter = typesetter(&drawing, locale, flow);
        let windows = cases(locale);
        for display in [1., 1.25, 1.5, 1.75, 2.] {
            for factor in [1., 1.5] {
                // As in the shell the room scale already includes fitted text.
                let measure = Measuring {
                    measure: &setter,
                    text: TextSize::default(),
                    scale: display * factor,
                };
                for w in &windows {
                    let place = format!(
                        "{locale} {display} x {factor} {:?} {:?}",
                        w.flow.mode, w.page
                    );
                    // Sheet geometry is independent of colour and depth.
                    let mut v = Layout {
                        measure,
                        flow,
                        theme: skins[0].theme(),
                        work_height: 0,
                        commands: ["Minimise", "Maximise", "Close"].map(str::to_owned),
                    }
                    .build(w);
                    v.tree.settle(&clock);
                    for skin in &skins {
                        let errors = audit(&place, &v.tree, skin, measure, flow);
                        assert!(errors.is_empty(), "{}", errors.join("\n"));
                        count += 1;
                    }
                    assert!(measure.measure.take_failed().is_none(), "{place}");
                    let (nodes, focused) = v.read(w, &clock);
                    assert!(focused.is_some(), "{place}");
                    for action in w.tabs() {
                        let id = v
                            .node(action)
                            .unwrap_or_else(|| panic!("{place} {action:?}"));
                        assert!(
                            nodes.iter().any(|n| car_ui::tree::NodeId::of(n.key) == id
                                && !n.said.name.trim().is_empty()),
                            "{place} {action:?}"
                        );
                    }
                    assert_eq!(v.bar.is_some(), w.page == Page::Progress);
                    assert_eq!(v.node(Action::Log).is_some(), w.enabled(Action::Log));
                }
            }
        }
    }
    assert_eq!(count, 1980 * cases("en").len())
}
