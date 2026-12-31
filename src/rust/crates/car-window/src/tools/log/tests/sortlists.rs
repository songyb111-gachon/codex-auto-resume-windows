use super::*;
use car_platform::ui::{
    Point,
    window::{Key as Stroke, Pointer, Press},
};
use car_ui::tree::{Label, Widget};

fn key(code: u16) -> Stroke {
    Stroke {
        code,
        down: true,
        again: false,
        held: Default::default(),
    }
}
fn loaded() -> (Log, Dialog, Harness) {
    let mut log = Log::new("en", "thread");
    let mut d = build(&mut log);
    let mut h = Harness::default();
    h.step(&mut log, &mut d, 0, None, None);
    h.one("logs");
    h.step(&mut log, &mut d, 1, None, Some(("logs", answer(1, 201))));
    (log, d, h)
}
#[test]
fn losing_the_oldest_line_keeps_the_reader_at_the_start() {
    let (mut log, mut d, mut h) = loaded();
    let table = &log.parts.as_ref().unwrap().table;
    let id = table.id;
    table.get(&d).show(place(&d, id, &h.input.clock), 0);
    for (now, first) in [(5000, 1), (10000, 2)] {
        h.step(&mut log, &mut d, now, None, None);
        h.one("logs-refresh");
        h.step(
            &mut log,
            &mut d,
            now + 1,
            None,
            Some(("logs-refresh", answer(first, first + 200))),
        );
        let table = &log.parts.as_ref().unwrap().table;
        let list = table.get(&d);
        assert!(list.rows()[0].key.contains(&format!("thread {first} ")));
        assert!(
            !table.following(&d, &h.input.clock, list.rows()),
            "jumped to end"
        );
    }
}

#[test]
fn time_follows_at_the_newest_edge_only() {
    let (mut log, mut d, mut h) = loaded();
    let p = log.parts.as_ref().unwrap();
    let id = p.table.id;
    let count = p.count;
    let search = p.search;
    let list = p.table.get(&d);
    assert!(list.rows()[0].key.contains("thread 1 "));
    assert!(
        d.tree
            .get::<Label>(count)
            .unwrap()
            .name()
            .contains("newest last")
    );
    let rect = d.tree.rect(id);
    let at = Point::new(rect.x + 10., rect.y + 5.);
    for event in [
        Pointer::Down {
            at,
            press: Press::Left,
            twice: false,
            held: Default::default(),
        },
        Pointer::Up {
            at,
            press: Press::Left,
        },
    ] {
        h.event = Some(Event::Pointer(event));
        h.step(&mut log, &mut d, 2, None, None);
    }
    assert!(h.out.is_empty());
    let list = d.tree.get::<List>(id).unwrap();
    assert_eq!(list.columns[0].descending, Some(true));
    assert!(list.rows()[0].key.contains("thread 200 "));
    let label = d.tree.get::<Label>(count).unwrap().name();
    assert!(label.contains("200") && label.contains("201") && !label.contains("last"));
    let plain: String = label.chars().filter(|c| c.is_ascii()).collect();
    assert_eq!(plain, "200 of 201 matching lines, newest first");
    let top = |d: &Dialog, h: &Harness| {
        let mut providers = Providers::default();
        let (nodes, _) = providers.read(&d.tree, &h.input.clock, d.name(), d.focus, d.room.flow);
        nodes
            .iter()
            .find_map(|n| match providers.target(n.key) {
                Some((_, Part::Row(k))) if n.shown.h > 0 => Some(k.clone()),
                _ => None,
            })
            .unwrap()
    };
    for (time, start) in [(5000, 2), (10000, 3)] {
        let before = top(&d, &h);
        h.step(&mut log, &mut d, time, None, None);
        h.one("logs-refresh");
        h.step(
            &mut log,
            &mut d,
            time + 1,
            None,
            Some(("logs-refresh", answer(start, start + 200))),
        );
        let list = d.tree.get::<List>(id).unwrap();
        if start == 2 {
            assert_eq!(top(&d, &h), list.rows()[0].key);
            list.show(place(&d, id, &h.input.clock), 90);
        } else {
            assert_eq!(top(&d, &h), before)
        }
    }
    h.step(&mut log, &mut d, 11000, Some(search), None);
    h.one("logs");
    h.step(
        &mut log,
        &mut d,
        11001,
        None,
        Some(("logs", answer(0, 100))),
    );
    assert!(top(&d, &h).contains("thread 99 "));
}
#[test]
fn clock_rollback_sorts_by_displayed_time_on_click_and_refresh() {
    let mut log = Log::new("en", "");
    let mut d = build(&mut log);
    let mut h = Harness::default();
    let reply = || {
        let lines = ["12:00", "11:00", "12:00", "10:00"]
            .into_iter()
            .enumerate()
            .map(|(i, time)| {
                Value::from(Map::from([
                    ("at".into(), format!("2026-12-31 {time}:00").into()),
                    ("text".into(), i.to_string().into()),
                ]))
            })
            .collect();
        Ok(Reply::Ok(Map::from([(
            "result".into(),
            Map::from([
                ("lines".into(), Value::Array(lines)),
                ("matched".into(), 4.into()),
            ])
            .into(),
        )])))
    };
    h.step(&mut log, &mut d, 0, None, None);
    h.one("logs");
    h.step(&mut log, &mut d, 1, None, Some(("logs", reply())));
    let id = log.parts.as_ref().unwrap().table.id;
    let order = |d: &Dialog| {
        d.tree
            .get::<List>(id)
            .unwrap()
            .rows()
            .iter()
            .map(|r| r.cells[1].as_str())
            .collect::<String>()
    };
    assert_eq!(order(&d), "0123");
    for (time, expected) in [(5000, "2013"), (10000, "3102")] {
        log.parts.as_ref().unwrap().reverse(&mut d, &h.input);
        assert_eq!(order(&d), expected, "clock rollback");
        h.step(&mut log, &mut d, time, None, None);
        h.one("logs-refresh");
        h.step(
            &mut log,
            &mut d,
            time + 1,
            None,
            Some(("logs-refresh", reply())),
        );
        assert_eq!(order(&d), expected);
    }
}

#[test]
fn keyboard_time_and_copy_keep_the_same_line() {
    let (mut log, mut d, mut h) = loaded();
    let id = log.parts.as_ref().unwrap().table.id;
    d.focus = Some(id);
    let at = place(&d, id, &h.input.clock);
    let picked = d.tree.get::<List>(id).unwrap().rows()[50].key.clone();
    d.tree.change::<List>(id, |l| {
        l.perform(at, Some(&Part::Row(picked.clone())), Act::Choose);
        l.focus_heading(at, 0);
        Some(Change::Look)
    });
    assert!(d.page_key(key(13)));
    for code in [13, 32, 9, 67] {
        let mut stroke = key(code);
        stroke.held.control = code == 67;
        h.event = Some(Event::Key(stroke));
        h.step(&mut log, &mut d, 2, None, None);
        let l = d.tree.get::<List>(id).unwrap();
        assert_eq!(l.selected().unwrap().key, picked);
        assert_eq!(l.columns[0].descending, Some(code == 13));
    }
    assert!(h.clip.contains("thread 51 "));
}

#[test]
fn only_time_offers_sorting_to_the_reader() {
    let (mut log, mut d, h) = loaded();
    let id = log.parts.as_ref().unwrap().table.id;
    let mut provider = Providers::default();
    for status in ["sort.default", "sort.descending", "sort.ascending"] {
        let (nodes, _) = provider.read(&d.tree, &h.input.clock, d.name(), Some(id), d.room.flow);
        let heading = |i| {
            nodes
                .iter()
                .find(|n| matches!(provider.target(n.key),Some((_,Part::Heading(j))) if *j==i))
                .unwrap()
        };
        assert_eq!(
            heading(0).said.item_status,
            car_words::l10n::text(status, "en", &[]).unwrap()
        );
        assert!(heading(0).said.press.is_some());
        assert!(heading(1).said.press.is_none());
        assert!(log.access(
            &mut d,
            &h.input,
            &crate::page::DialogAction {
                id,
                part: Some(Part::Heading(0)),
                act: Act::Press
            }
        ));
    }
}
