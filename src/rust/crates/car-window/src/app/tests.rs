use crate::{
    data::Data,
    header::Layout,
    hero::{Hero, word},
    plug::NoPlug,
    reopen::PAGES,
};
use car_platform::ui::{
    Drawing,
    text::{Reading, Typesetter},
};
use car_ui::{
    clock::{Clock, Motion},
    layout::{Flow, Measuring},
    light::State,
    paint::Skin,
    theme::{Appearance, Design, TextSize, Theme},
    tree::Room,
};
use car_words::l10n;

#[test]
fn all_catalogs_both_scales() {
    let drawing = Drawing::new().unwrap();
    let clock = Clock::new(Motion::Nothing);
    let mut data = Data::new();
    let mut failures = vec![];
    for &locale in l10n::LOCALES {
        for key in crate::pages::STANDARD.map(|s| s.tab).into_iter().chain([
            "action.save",
            "action.restore",
            "note.reopen_pending",
            "status.watching",
            "status.recovery_on",
            "status.pending_none",
        ]) {
            assert!(!word(locale, key).is_empty(), "{locale} {key}");
        }
        let flow = Flow::of(locale);
        let reading = if flow == Flow::RightToLeft {
            Reading::RightToLeft
        } else {
            Reading::LeftToRight
        };
        let setter = Typesetter::new(&drawing, locale, reading);
        let hero = Hero {
            headline: word(locale, "status.watching"),
            detail: format!(
                "{}   ?   {}",
                word(locale, "status.recovery_on"),
                word(locale, "status.pending_none")
            ),
            light: State::Monitoring,
            version: "0.6.29".into(),
            edition: None,
        };
        for design in Design::ALL {
            for appearance in [Appearance::Light, Appearance::Dark] {
                let skin = Skin::new(&drawing, Theme::new(appearance, design, None));
                for scale in [1., 2.] {
                    let measure = Measuring {
                        measure: &setter,
                        text: TextSize::default(),
                        scale,
                    };
                    for (width, height) in [(1000., 618.), (800., 420.)] {
                        let room = Room {
                            width: (width * scale) as i32,
                            height: (height * scale) as i32,
                            scale,
                            flow,
                        };
                        for page in PAGES {
                            data.page = page.into();
                            let layout = Layout {
                                locale,
                                room,
                                measure,
                                theme: skin.theme(),
                                clock: &clock,
                                commands: ["min", "max", "close"].map(String::from),
                                dirty: false,
                                note: page == "settings",
                            };
                            let shell = layout.build(&data, &hero, &NoPlug);
                            assert_eq!(shell.footer.is_some(), page == "settings");
                            assert!(shell.pill.is_some());
                            assert_eq!(shell.names, PAGES);
                            for line in shell.audit(&skin, measure) {
                                failures.push(format!(
                                "{design:?} {appearance:?} {locale} {scale} {width} {page} {line}"
                            ))
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} findings: {:#?}",
        failures.len(),
        &failures[..failures.len().min(25)]
    );
}

#[test]
fn unknown_switch_never_reaches_a_window() {
    assert_eq!(
        super::run(&["--settings".into(), "--unknown".into()], &NoPlug),
        2
    );
}

#[test]
fn keys_pointer_and_caption_are_routed_on_the_same_tree() {
    use super::input::{Action, Router};
    use car_platform::ui::{
        frame::Button,
        window::{Event, Held, Key, Pointer, Press},
    };
    use car_ui::{
        access::{self, Chosen, Role},
        controls::By,
    };
    let drawing = Drawing::new().unwrap();
    let clock = Clock::new(Motion::Nothing);
    let data = Data::new();
    let theme = Theme::new(Appearance::Dark, Design::Soft, None);
    let setter = Typesetter::new(&drawing, "ar", Reading::RightToLeft);
    let layout = Layout {
        locale: "ar",
        room: Room {
            width: 1000,
            height: 618,
            scale: 1.,
            flow: Flow::RightToLeft,
        },
        measure: Measuring {
            measure: &setter,
            text: TextSize::default(),
            scale: 1.,
        },
        theme: &theme,
        clock: &clock,
        commands: ["min", "max", "close"].map(String::from),
        dirty: false,
        note: false,
    };
    let mut shell = layout.build(&data, &Hero::read("ar", &data, 0.), &NoPlug);
    let mut input = Router::default();
    let tab = shell.tabs[0];
    input.focus(&mut shell, &clock, tab, By::Keyboard);
    let (nodes, focus) = access::read(&shell.tree, &clock, super::TITLE, input.focus);
    assert_eq!(focus, Some(tab.key()));
    assert_eq!(nodes.iter().filter(|n| n.said.role == Role::Tab).count(), 6);
    assert!(
        nodes
            .iter()
            .any(|n| n.key == tab.key() && n.said.chosen == Some(Chosen::Yes))
    );
    let key = |code, control, shift| {
        Event::Key(Key {
            code,
            down: true,
            again: false,
            held: Held {
                control,
                shift,
                alt: false,
            },
        })
    };
    assert_eq!(
        input.route(&mut shell, &clock, key(37, false, false), "overview"),
        Some(Action::Page("pending"))
    );
    assert_eq!(
        input.route(&mut shell, &clock, key(9, true, true), "overview"),
        Some(Action::Page("settings"))
    );
    assert_eq!(
        input.route(&mut shell, &clock, key(116, false, false), "overview"),
        Some(Action::Refresh)
    );
    for (id, want) in [
        (shell.tabs[3], Action::Page("statistics")),
        (shell.captions[2], Action::Caption(Button::Close)),
    ] {
        let at = shell.tree.rect(id).centre();
        let large = car_platform::ui::Point::new(at.x * 2., at.y * 2.);
        assert_eq!(
            super::input::to_tree(Event::Pointer(Pointer::Moved(large)), 2.),
            Event::Pointer(Pointer::Moved(at))
        );
        let press = Press::Left;
        let down = Event::Pointer(Pointer::Down {
            at,
            press,
            twice: false,
            held: Held::default(),
        });
        assert_eq!(input.route(&mut shell, &clock, down, "overview"), None);
        assert_eq!(input.capture, Some(id));
        assert_eq!(
            input.route(
                &mut shell,
                &clock,
                Event::Pointer(Pointer::Up { at, press }),
                "overview"
            ),
            Some(want)
        );
        assert!(input.capture.is_none());
    }
    use car_ui::{
        chrome::Spoken,
        controls::{Ability, Control, button},
    };
    use std::time::Duration;
    let mut data = data;
    data.page = "settings".into();
    let mut shell = layout.build(&data, &Hero::read("ar", &data, 0.), &NoPlug);
    let mut hold = super::input::BusyHold::default();
    let ms = Duration::from_millis;
    clock.set_motion(Motion::All);
    assert_eq!(hold.follow(&mut shell, &clock, true), Some(ms(150)));
    for id in shell.footer.unwrap() {
        assert_eq!(
            shell
                .tree
                .get::<Spoken<button::Button>>(id)
                .unwrap()
                .0
                .touch()
                .ability(),
            Ability::Busy
        );
    }
    clock.tick(ms(149));
    assert_eq!(hold.follow(&mut shell, &clock, true), Some(ms(1)));
    clock.tick(ms(150));
    assert_eq!(hold.follow(&mut shell, &clock, true), Some(ms(0)));
    assert_eq!(hold.follow(&mut shell, &clock, false), None);
    clock.set_motion(Motion::Nothing);
    assert_eq!(hold.follow(&mut shell, &clock, true), Some(ms(0)));
}

#[test]
fn pill_moves_below_caption_and_returns() {
    let drawing = Drawing::new().unwrap();
    let setter = Typesetter::new(&drawing, "en", Reading::LeftToRight);
    let clock = Clock::new(Motion::Nothing);
    let data = Data::new();
    let skin = Skin::new(
        &drawing,
        Theme::new(Appearance::Dark, Design::Classic, None),
    );
    let hero = Hero {
        version: "1234567890.1234567890.1234567890.1234567890".into(),
        ..Hero::read("en", &data, 0.)
    };
    for width in [1200, 800, 1200] {
        let measure = Measuring {
            measure: &setter,
            text: TextSize::default(),
            scale: 1.,
        };
        let shell = Layout {
            locale: "en",
            room: Room {
                width,
                height: 618,
                scale: 1.,
                flow: Flow::LeftToRight,
            },
            measure,
            theme: skin.theme(),
            clock: &clock,
            commands: ["min", "max", "close"].map(String::from),
            dirty: false,
            note: false,
        }
        .build(&data, &hero, &NoPlug);
        let pill = shell.tree.pixels(shell.pill.unwrap());
        assert_eq!(pill.y < shell.hero.y + shell.hero.h, width == 800);
        assert_eq!(shell.audit(&skin, measure), Vec::<String>::new());
    }
}

#[test]
#[ignore = "hidden main frame and provider, run only through gui_lock.sh"]
fn hidden_main_installs_the_provider_and_names_caption_commands() {
    use super::*;
    let mail = Rc::new(RefCell::new(Mail::default()));
    let theme = Theme::new(Appearance::Light, Design::Soft, None);
    let window = Window::new(
        Plan {
            kind: Kind::Main,
            title: TITLE,
            at: Pixels::new(0, 0, 1000, 618),
            sizes: Sizes::new((1000., 618.), (800., 420.)),
            framed: Some(chrome::framed(&theme)),
        },
        &mail,
    )
    .unwrap();
    let _access = desktop::listen(&window, "en", |_, _, _| None).unwrap();
    assert!(!window.seen());
    let hold = window.hold_input();
    assert!(!window.enabled());
    drop(hold);
    assert!(window.enabled());
    assert!(COMMANDS.iter().all(|&b| window.word(b).is_some()));
}
