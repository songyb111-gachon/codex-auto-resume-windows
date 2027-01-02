//! The found conversations stand as they came until their heading is pressed, and again at its third press.
use super::*;
use car_platform::ui::window::Key as Stroke;
use car_ui::list::providers::Providers;

fn names(names: &[(&str, &str)], locale: &str) -> Sheet {
    let rows: Vec<_> = names
        .iter()
        .map(|(id, name)| format!(r#"{{"thread_id":"{id}","name":"{name}"}}"#))
        .collect();
    let mut c = catalog();
    c.locale = locale.into();
    Sheet::find(
        &c,
        &map(&format!(
            r#"{{"done":true,"conversations":[{}]}}"#,
            rows.join(",")
        )),
    )
}
/// Newest first: two of one name, one of them older, and names whose letters differ in case only.
fn sample() -> Sheet {
    names(
        &[
            ("z1", "Zulu"),
            ("b2", "beta"),
            ("a1", "apple"),
            ("b1", "beta"),
            ("a0", "Apple"),
        ],
        "en",
    )
}
fn id(sheet: &Sheet) -> NodeId {
    sheet.nodes.borrow().list.unwrap()
}
fn list<'a>(sheet: &Sheet, d: &'a Dialog) -> &'a List {
    d.tree.get(id(sheet)).unwrap()
}
fn keys(sheet: &Sheet, d: &Dialog) -> String {
    let keys: Vec<_> = list(sheet, d)
        .rows()
        .iter()
        .map(|r| r.key.as_str())
        .collect();
    keys.join(" ")
}
fn stroke(code: u16) -> Event {
    Event::Key(Stroke {
        code,
        down: true,
        again: false,
        held: Default::default(),
    })
}
/// As the session does it: the page has a key first where the dialog says so.
fn key(sheet: &mut Sheet, d: &mut Dialog, code: u16) -> Option<car_ui::dialog::Outcome> {
    let e = stroke(code);
    let Event::Key(k) = &e else { unreachable!() };
    if !matches!(code, 9 | 13 | 27 | 32) || d.page_key(*k) {
        sheet.pass(d, Some(&e));
        return None;
    }
    let done = d.key(&Clock::new(Motion::Nothing), *k);
    sheet.pass(d, None);
    done
}
fn heading(sheet: &mut Sheet, d: &mut Dialog) {
    let at = d.tree.rect(id(sheet));
    let at = Point::new(at.x + at.w / 2., at.y + 5.);
    let up = Event::Pointer(Pointer::Up {
        at,
        press: Press::Left,
    });
    assert_eq!(sheet.pass(d, Some(&down(at, false, Press::Left))), None);
    assert_eq!(sheet.pass(d, Some(&up)), None);
}
fn status(sheet: &Sheet, d: &Dialog) -> String {
    let mut p = Providers::default();
    let clock = Clock::new(Motion::Nothing);
    let (nodes, _) = p.read(&d.tree, &clock, "", d.focus, d.room.flow);
    let owner = id(sheet).key();
    let n = nodes
        .iter()
        .find(|n| p.target(n.key) == Some((owner, &Part::Heading(0))))
        .unwrap();
    assert!(n.said.press.is_some());
    n.said.item_status.to_string()
}

const TODAY: &str = "z1 b2 a1 b1 a0";
const UP: &str = "a1 a0 b2 b1 z1";
const DOWN: &str = "z1 b2 b1 a1 a0";

#[test]
fn the_heading_goes_up_down_and_back_and_a_row_keeps_its_mark() {
    for mirrored in [false, true] {
        let mut sheet = sample();
        let (mut d, _) = built(&sheet, &catalog(), 1., mirrored);
        sheet.pass(&mut d, None);
        assert_eq!(keys(&sheet, &d), TODAY);
        assert_eq!(list(&sheet, &d).columns[0].descending, None);
        assert!(sheet.chosen.is_none());
        heading(&mut sheet, &mut d);
        assert_eq!(keys(&sheet, &d), UP);
        assert!(sheet.chosen.is_none(), "an order chooses no row");
        let clock = Clock::new(Motion::Nothing);
        let pos = Where {
            clock: &clock,
            flow: d.room.flow,
            scale: 1.,
            rect: d.tree.rect(id(&sheet)),
        };
        d.tree.change::<List>(id(&sheet), |l| {
            l.perform(pos, Some(&Part::Row("b1".into())), Act::Choose);
            None
        });
        for (order, down) in [(DOWN, Some(true)), (TODAY, None), (UP, Some(false))] {
            heading(&mut sheet, &mut d);
            assert_eq!(keys(&sheet, &d), order);
            assert_eq!(list(&sheet, &d).columns[0].descending, down);
            assert_eq!(sheet.chosen.as_deref(), Some("b1"));
        }
        assert_eq!(sheet.picked(), Some(("b1".into(), "beta".into())));
    }
}

#[test]
fn typing_keeps_the_order_and_the_next_opening_has_it() {
    let shared = crate::lists::Shared::default();
    let mut sheet = sample().ordered(Some(&shared));
    let (mut d, _) = built(&sheet, &catalog(), 1., false);
    heading(&mut sheet, &mut d);
    let search = sheet.nodes.borrow().search.unwrap();
    for (typed, order) in [("B", "b2 b1"), ("p", "a1 a0"), ("", UP)] {
        d.tree.change::<Editor>(search, |e| {
            e.load(typed);
            None
        });
        sheet.pass(&mut d, None);
        assert_eq!(keys(&sheet, &d), order);
    }
    let mut again = sample().ordered(Some(&shared));
    let (mut d, _) = built(&again, &catalog(), 1., false);
    again.pass(&mut d, None);
    assert_eq!(keys(&again, &d), UP);
    assert_eq!(list(&again, &d).columns[0].descending, Some(false));
    assert!(again.chosen.is_none());
    let (d, _) = built(
        &sample().ordered(Some(&Default::default())),
        &catalog(),
        1.,
        false,
    );
    assert!(d.accept.is_some());
}

#[test]
fn the_keyboard_reaches_the_heading_and_enter_takes_the_marked_row() {
    let mut sheet = sample();
    let (mut d, _) = built(&sheet, &catalog(), 1., false);
    let word = |k: &str| car_words::l10n::text(k, "en", &[]).unwrap();
    assert_eq!(key(&mut sheet, &mut d, 9), None);
    assert_eq!(d.focus, Some(id(&sheet)));
    assert_eq!(list(&sheet, &d).heading_focus, Some(0));
    assert_eq!(status(&sheet, &d), word("sort.default"));
    for (code, order, says) in [
        (13, UP, "sort.ascending"),
        (32, DOWN, "sort.descending"),
        (13, TODAY, "sort.default"),
        (32, UP, "sort.ascending"),
    ] {
        assert_eq!(key(&mut sheet, &mut d, code), None);
        assert_eq!(keys(&sheet, &d), order);
        assert_eq!(status(&sheet, &d), word(says));
    }
    // Tab leaves the heading for the rows; the arrows walk them as they stand.
    key(&mut sheet, &mut d, 9);
    assert_eq!(list(&sheet, &d).heading_focus, None);
    assert_eq!(d.focus, Some(id(&sheet)));
    key(&mut sheet, &mut d, 40);
    key(&mut sheet, &mut d, 40);
    assert_eq!(sheet.chosen.as_deref(), Some("a0"));
    assert_eq!(
        key(&mut sheet, &mut d, 13),
        Some(car_ui::dialog::Outcome::Accept)
    );
    // Another control takes the ring with it.
    let clock = Clock::new(Motion::Nothing);
    let pos = Where {
        clock: &clock,
        flow: d.room.flow,
        scale: 1.,
        rect: d.tree.rect(id(&sheet)),
    };
    d.tree.change::<List>(id(&sheet), |l| {
        l.focus_heading(pos, 0);
        None
    });
    let search = sheet.nodes.borrow().search.unwrap();
    d.focus(&clock, search, By::Pointer);
    sheet.pass(&mut d, None);
    assert_eq!(list(&sheet, &d).heading_focus, None);
}

#[test]
fn a_reader_presses_the_heading_and_only_that() {
    let mut sheet = sample();
    let (mut d, _) = built(&sheet, &catalog(), 1., false);
    let list = id(&sheet);
    let ask = |id, act, part| DialogAction { id, act, part };
    for (id, act, part) in [
        (list, Act::Focus, Some(Part::Heading(0))),
        (list, Act::Choose, Some(Part::Row("a1".into()))),
        (list, Act::Press, None),
        (d.card, Act::Press, Some(Part::Heading(0))),
    ] {
        assert!(!sheet.access_on(&mut d, &ask(id, act, part)));
        assert_eq!(keys(&sheet, &d), TODAY);
    }
    assert!(sheet.access_on(&mut d, &ask(list, Act::Press, Some(Part::Heading(0)))));
    assert_eq!(keys(&sheet, &d), UP);
    // What Follow through lists is only read, and has no order to choose.
    let c = catalog();
    let mut sheet = c.follow(&Default::default(), &map(r#"{"done":true}"#), "A");
    let (mut d, _) = built(&sheet, &c, 1., false);
    assert!(!self::list(&sheet, &d).sortable);
    let ask = ask(id(&sheet), Act::Press, Some(Part::Heading(0)));
    assert!(!sheet.access_on(&mut d, &ask));
}

#[test]
fn two_hundred_are_ordered_in_the_persons_language_around_the_row_that_was_read() {
    let letters = ["라", "가", "다", "나"];
    let many: Vec<_> = (0..200)
        .map(|i| (format!("t{i:03}"), format!("{} {i:03}", letters[i % 4])))
        .collect();
    let many: Vec<_> = many.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let mut sheet = names(&many, "ko");
    let (mut d, _) = built(&sheet, &catalog(), 1., false);
    heading(&mut sheet, &mut d);
    assert_eq!(list(&sheet, &d).first_row(), 0, "the start stays the start");
    let first: Vec<_> = (0..4)
        .map(|i| list(&sheet, &d).rows()[i * 50].cells[0].clone())
        .collect();
    assert_eq!(first, ["가 001", "나 003", "다 002", "라 000"]);
    let clock = Clock::new(Motion::Nothing);
    let pos = Where {
        clock: &clock,
        flow: d.room.flow,
        scale: 1.,
        rect: d.tree.rect(id(&sheet)),
    };
    d.tree.change::<List>(id(&sheet), |l| {
        l.set_first_row(pos, 60);
        None
    });
    let read = list(&sheet, &d).rows()[60].key.clone();
    for _ in 0..2 {
        heading(&mut sheet, &mut d);
        let l = list(&sheet, &d);
        assert_eq!(l.rows()[l.first_row() as usize].key, read);
    }
}
