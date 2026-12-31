//! The other PCs stand as the folder has them until a heading is pressed, and again at its third press.
use super::*;
use car_platform::ui::{
    Drawing,
    text::{Reading, Typesetter},
};
use car_ui::{
    access::Act,
    layout::Flow,
    list::{
        fit,
        providers::{Part, Providers},
    },
    theme::{Role, Token},
};
use car_window::page::measure;

const LIST: Key = "other.pcs";
const TODAY: &str = "Fresh Clock Quiet Old Stopped Paused Observing";

/// As the page lays it out: the whole width is the card's.
fn laid(p: &mut dyn Page, v: &mut View<'_>) {
    v.tree.set_style(v.host, crate::frame::column(0.));
    super::laid(p, v);
    let at = v.tree.rect(v.nodes.id(LIST).unwrap());
    assert!(at.w > 800. && at.h > 60., "{} {}", at.w, at.h);
}
fn stands(card: &str, d: &Data, run: impl FnOnce(&mut dyn Page, &mut View<'_>)) {
    super::stands(card, d, |p, v| {
        laid_again(p, v);
        run(p, v)
    })
}
fn laid_again(p: &mut dyn Page, v: &mut View<'_>) {
    v.tree.set_style(v.host, crate::frame::column(0.));
    v.tree.arrange(v.room, v.measure);
    p.update(v);
    v.tree.arrange(v.room, v.measure);
}
fn keys(v: &View<'_>) -> String {
    let rows = list(v).rows().iter();
    rows.map(|r| r.key.as_str()).collect::<Vec<_>>().join(" ")
}
fn list<'a>(v: &'a View<'_>) -> &'a List {
    v.tree.get(v.nodes.id(LIST).unwrap()).unwrap()
}
fn act(p: &mut dyn Page, v: &mut View<'_>, act: Act, part: Option<Part>) {
    let mut out = vec![];
    let m = match part {
        Some(part) => Message::Virtual(LIST, act, part),
        None => Message::Access(LIST, act),
    };
    p.perform(m, v, &mut out);
    p.update(v);
    assert!(out.is_empty(), "nothing is asked for");
}
fn press(p: &mut dyn Page, v: &mut View<'_>, i: usize) {
    act(p, v, Act::Press, Some(Part::Heading(i)))
}

#[test]
fn each_column_orders_by_what_it_stands_for_and_comes_back() {
    let c = catalog();
    assert!(!c.w("fleet.state.stopped").is_empty());
    stands(PCS, &at(ON, 1.8e9, 2), |p, v| {
        assert_eq!(keys(v), TODAY);
        assert!(list(v).columns.iter().all(|c| c.descending.is_none()));
        for (i, up, down) in [
            (
                0,
                "Clock Fresh Observing Old Paused Quiet Stopped",
                "Stopped Quiet Paused Old Observing Fresh Clock",
            ),
            (
                1,
                "Old Quiet Stopped Paused Observing Fresh Clock",
                "Fresh Clock Observing Paused Stopped Quiet Old",
            ),
            // What is not known of a PC stands last both ways.
            (
                2,
                "Stopped Paused Observing Clock Quiet Fresh Old",
                "Fresh Quiet Clock Stopped Paused Observing Old",
            ),
            (3, TODAY, TODAY),
            (
                4,
                "Old Quiet Fresh Stopped Paused Observing Clock",
                "Fresh Stopped Paused Observing Quiet Old Clock",
            ),
        ] {
            for (order, arrow) in [(up, Some(false)), (down, Some(true)), (TODAY, None)] {
                press(p, v, i);
                assert_eq!(keys(v), order, "column {i}");
                for (j, col) in list(v).columns.iter().enumerate() {
                    assert_eq!(col.descending, arrow.filter(|_| i == j));
                }
                assert!(list(v).selected().is_none());
            }
        }
    });
    // A look today and one tomorrow: by the time, not by the hour that is shown.
    let card = r#"{"done":true,"peers":[
        {"alias":"None","seen":"fresh","written_at":1799999000},
        {"alias":"Late","seen":"fresh","written_at":1799999000,"next_check_at":1800090000},
        {"alias":"Soon","seen":"fresh","written_at":1799999000,"next_check_at":1800003600}]}"#;
    stands(card, &at(ON, 1.8e9, 2), |p, v| {
        for order in ["Soon Late None", "Late Soon None", "None Late Soon"] {
            press(p, v, 3);
            assert_eq!(keys(v), order);
        }
    });
}

#[test]
fn a_refresh_keeps_the_order_and_the_place() {
    use car_window::plug::WindowPlug;
    let peers = |extra: &str| {
        let many: Vec<_> = (0..30)
            .map(|i| {
                format!(
                    r#"{{"alias":"PC {:02}","seen":"fresh","written_at":1799999000,"pending":{i}}}"#,
                    29 - i
                )
            })
            .collect();
        format!(r#"{{"done":true,"peers":[{}{extra}]}}"#, many.join(","))
    };
    let plug = Advanced::default();
    plug.adopt_catalog("en", &english());
    let d = at(ON, 1.8e9, 1);
    let mut p = overview();
    send(p.as_mut(), &d, Message::Shown);
    send(p.as_mut(), &d, reply("overview.fleet", &peers("")));
    view(&d, &plug, |v| {
        laid(p.as_mut(), v);
        press(p.as_mut(), v, 0);
        assert_eq!(list(v).rows()[0].key, "PC 00");
        assert_eq!(list(v).first_row(), 0, "the start stays the start");
        act(p.as_mut(), v, Act::ScrollTo(0.5), None);
        assert_eq!(list(v).rows()[list(v).first_row() as usize].key, "PC 12");
    });
    let more = r#",{"alias":"Another","seen":"fresh","written_at":1799999000}"#;
    send(p.as_mut(), &d, reply("overview.fleet", &peers(more)));
    view(&d, &plug, |v| {
        laid(p.as_mut(), v);
        assert_eq!(list(v).columns[0].descending, Some(false));
        assert_eq!(list(v).rows()[0].key, "Another");
        assert_eq!(list(v).rows()[list(v).first_row() as usize].key, "PC 12");
        press(p.as_mut(), v, 0);
        assert_eq!(list(v).rows()[list(v).first_row() as usize].key, "PC 12");
    });
}

fn key(p: &mut dyn Page, v: &mut View<'_>, code: u16, shift: bool) -> bool {
    let mut k = crate::work_tests::key(code);
    k.held.shift = shift;
    let mut out = vec![];
    let used = p.input(&Event::Key(k), Some(LIST), v, &mut out);
    assert!(out.is_empty());
    p.update(v);
    used
}

#[test]
fn the_keyboard_walks_the_headings_and_goes_on_from_them() {
    stands(PCS, &at(ON, 1.8e9, 2), |p, v| {
        v.nodes.focused = v.nodes.id(LIST);
        p.update(v);
        assert_eq!(list(v).heading_focus, Some(0));
        assert!(key(p, v, 39, false));
        for (code, order, says) in [
            (
                13,
                "Old Quiet Stopped Paused Observing Fresh Clock",
                "sort.ascending",
            ),
            (
                32,
                "Fresh Clock Observing Paused Stopped Quiet Old",
                "sort.descending",
            ),
            (13, TODAY, "sort.default"),
        ] {
            assert!(key(p, v, code, false));
            assert_eq!(keys(v), order);
            let mut r = Providers::default();
            let (nodes, focus) = r.read(v.tree, v.clock, "", v.nodes.focused, v.room.flow);
            let n = nodes.iter().find(|n| Some(n.key) == focus).unwrap();
            assert_eq!(r.target(n.key).unwrap().1, &Part::Heading(1));
            assert_eq!(
                n.said.item_status,
                car_words::l10n::text(says, "en", &[]).unwrap()
            );
        }
        assert!(p.input(&Event::Text(' '), Some(LIST), v, &mut vec![]));
        assert!(!key(p, v, 40, false) && !key(p, v, 27, false));
        assert_eq!(list(v).heading_focus, Some(1), "there is no row to go to");
        for shift in [true, false] {
            let id = v.nodes.focused;
            assert!(!key(p, v, 9, shift), "Tab is the window's");
            v.nodes.focused = None;
            p.update(v);
            assert_eq!(list(v).heading_focus, None);
            v.nodes.focused = id;
            p.update(v);
        }
        assert!(list(v).selected().is_none());
    });
}

#[test]
fn the_pointer_presses_a_heading_and_no_row() {
    stands(PCS, &at(ON, 1.8e9, 2), |p, v| {
        let mut r = Providers::default();
        let (nodes, _) = r.read(v.tree, v.clock, "", None, v.room.flow);
        let find = |part: Part| {
            let n = nodes
                .iter()
                .find(|n| r.target(n.key).is_some_and(|t| *t.1 == part))
                .unwrap();
            Point::new(
                (n.shown.x + n.shown.w / 2) as f32,
                (n.shown.y + n.shown.h / 2) as f32,
            )
        };
        let (heading, row) = (find(Part::Heading(1)), find(Part::Row("Quiet".into())));
        let mut tap = |down: Point, up: Point| {
            let mut out = vec![];
            let used = [
                Pointer::Down {
                    at: down,
                    press: Press::Left,
                    twice: false,
                    held: Default::default(),
                },
                Pointer::Up {
                    at: up,
                    press: Press::Left,
                },
            ]
            .map(|e| p.input(&Event::Pointer(e), Some(LIST), v, &mut out));
            (used, out.len(), keys(v))
        };
        let sorted = "Old Quiet Stopped Paused Observing Fresh Clock";
        assert_eq!(tap(row, row), ([false; 2], 0, TODAY.into()));
        assert_eq!(tap(heading, row), ([true; 2], 3, TODAY.into()));
        assert_eq!(tap(heading, heading), ([true; 2], 3, sorted.into()));
        assert!(list(v).selected().is_none());
    });
}

/// Every heading holds its words and the arrow, and no column moved that had the room.
#[test]
fn no_heading_is_cut_off_in_any_language() {
    use car_window::plug::WindowPlug;
    // A view's measure outlives the view.
    let drawing: &Drawing = Box::leak(Box::new(Drawing::new().unwrap()));
    for &locale in car_words::l10n::LOCALES {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../../src/codex_auto_resume_advanced/locales/{locale}.json"
        ));
        let words = map(&std::fs::read_to_string(path).unwrap());
        let plug = Advanced::default();
        plug.adopt_catalog(locale, &words);
        let flow = Flow::of(locale);
        let reading = match flow {
            Flow::RightToLeft => Reading::RightToLeft,
            Flow::LeftToRight => Reading::LeftToRight,
        };
        let setter: &Typesetter = Box::leak(Box::new(Typesetter::new(drawing, locale, reading)));
        let d = at(ON, 1.8e9, 1);
        for scale in [1., 1.5, 2., 3.] {
            setter.set_scale(scale);
            let mut p = overview();
            send(p.as_mut(), &d, Message::Shown);
            send(p.as_mut(), &d, reply("overview.fleet", PCS));
            view(&d, &plug, |v| {
                v.locale = locale;
                v.room = car_ui::tree::Room {
                    width: (928. * scale) as i32,
                    height: (600. * scale) as i32,
                    scale,
                    flow,
                };
                v.measure = measure(setter, v.room);
                laid(p.as_mut(), v);
                press(p.as_mut(), v, 0);
                let id = v.nodes.id(LIST).unwrap();
                let room = (v.tree.rect(id).w * scale) as i32;
                let columns = &list(v).columns;
                let mut plain = columns.clone();
                for c in &mut plain {
                    c.heading = 48.;
                }
                let (now, was) = (fit(columns, room, scale), fit(&plain, room, scale));
                let mut need = vec![];
                for (i, c) in columns.iter().enumerate() {
                    let l = Label::new(&c.title, Role::Body, Token::Ink).one_line();
                    need.push((l.widths(&v.measure).ideal + 27.) * scale);
                    assert!(
                        now[i] as f32 >= need[i],
                        "{locale} {scale} {}: {} of {}",
                        c.title,
                        now[i],
                        need[i]
                    );
                }
                // The gutter of a list that scrolls is counted in, so a hair's breadth may already widen one.
                let roomy = |w: &i32, n: &f32| *w as f32 >= *n + 20. * scale;
                if was.iter().zip(&need).all(|(w, n)| roomy(w, n)) {
                    assert_eq!(now, was, "{locale} {scale}");
                }
            });
        }
    }
}
