//! The usage analysis stands as it is answered until an order by name is chosen, and again once that is chosen away.
use super::*;
use crate::analytics::ORDER;

const CARD: &str = r#"{"done":true,"days":7,"route":"per_day","projects":[
    {"key":"b","label":"beta","input":90,"conversations":[
        {"thread_id":"1","label":"Pear","input":9},
        {"thread_id":"2","label":"apple","input":8},
        {"thread_id":"33333333333","input":7},
        {"thread_id":"4","label":"Item 10","input":6},
        {"thread_id":"5","label":"Item 9","input":5}]},
    {"key":"none","input":80},
    {"key":"a2","label":"Alpha","input":70,"turns":2},
    {"key":"a1","label":"Alpha","input":60}],"total":{"input":300}}"#;

fn analysis(card: &str) -> Features {
    feature("usage_analytics", "armed", &[("advanced-analytics", card)])
}
/// The names of the lines that count tokens, as they stand.
fn stands(f: &mut Features) -> Vec<String> {
    let said = look(f, &Data::default()).said;
    let mut rows: Vec<_> = said
        .iter()
        .filter_map(|s| s.split_once(" · ").map(|(name, _)| name.to_owned()))
        .collect();
    rows.pop();
    rows
}
fn pick(f: &mut Features, value: &str) {
    let mut out = vec![];
    f.picked_from(ORDER, 0, value, &mut out);
    assert!(
        matches!(out.as_slice(), [Effect::Rebuild]),
        "nothing is read or kept for it"
    );
}

#[test]
fn projects_and_their_conversations_go_by_name_and_back() {
    let c = catalog();
    let mut f = analysis(CARD);
    let other = c.w("analytics.other");
    assert_eq!(stands(&mut f), ["beta", &other, "Alpha", "Alpha"]);
    press(&mut f, "project.0");
    let today = [
        "beta", "Pear", "apple", "33333333", "Item 10", "Item 9", &other, "Alpha", "Alpha",
    ];
    assert_eq!(stands(&mut f), today);
    pick(&mut f, "name");
    // What has no name of its own stands last, and what was unfolded still is.
    let named = [
        "Alpha", "Alpha", "beta", "apple", "Item 9", "Item 10", "Pear", "33333333", &other,
    ];
    assert_eq!(stands(&mut f), named);
    let counts = look(&mut f, &Data::default()).said;
    let of = |n: &str| {
        counts
            .iter()
            .position(|s| s.starts_with("Alpha") && s.contains(n))
    };
    assert!(of("70") < of("60"), "the same name keeps today's order");
    f.c.cards.insert("advanced-analytics", map(CARD));
    assert_eq!(stands(&mut f), named, "it is read again");
    pick(&mut f, "");
    assert_eq!(stands(&mut f), today);
}

#[test]
fn the_order_is_chosen_where_there_is_something_to_order() {
    let said = |v: &View<'_>| {
        let id = v.nodes.id(ORDER)?;
        let field = v.tree.get::<crate::dropdown::Field>(id)?;
        assert!(v.nodes.stops.contains(&id) && field.ready());
        let combo = field.combo.borrow();
        Some((combo.selected(), field.value_at(1).map(String::from)))
    };
    let one = r#"{"done":true,"days":7,"projects":[{"key":"a","label":"A","input":3,"conversations":[{"thread_id":"1","input":3}]}]}"#;
    let two = r#"{"done":true,"days":7,"projects":[{"key":"a","label":"A","input":3,"conversations":[{"thread_id":"1","input":3},{"thread_id":"2","input":1}]}]}"#;
    let none = r#"{"done":true,"days":7,"projects":[]}"#;
    let d = Data::default();
    for (card, there) in [(CARD, true), (one, false), (two, true), (none, false)] {
        view(&d, &Advanced::default(), |v| {
            laid(&mut analysis(card), v);
            let first = there.then(|| (Some(0), Some("name".to_owned())));
            assert_eq!(said(v), first, "{card}");
        });
    }
}

#[test]
fn the_line_that_is_read_stays_where_it_is() {
    let many = |count: usize| {
        let rows: Vec<_> = (0..count)
            .map(|i| {
                let label = (i * 7) % count;
                format!(
                    r#"{{"key":"k{label}","label":"P{label:02}","input":{}}}"#,
                    900 - i
                )
            })
            .collect();
        map(&format!(
            r#"{{"done":true,"days":7,"projects":[{}],"total":{{"input":9}}}}"#,
            rows.join(",")
        ))
    };
    let mut f = analysis("{}");
    f.c.cards.insert("advanced-analytics", many(40));
    let d = Data::default();
    // Where a project's line stands under the top of what is seen.
    let under = |v: &View<'_>, name: &str| {
        let scroll = v.nodes.scroll.unwrap();
        let mut line = None;
        v.tree.walk(|n| {
            if n.widget.is_some_and(|w| w.name().starts_with(name)) {
                line = line.or(Some(n.id));
            }
        });
        v.tree.pixels(line.unwrap()).y - v.tree.pixels(scroll).y
    };
    let show = |f: &mut Features, to: Option<&str>, name: &str| {
        let mut at = 0;
        view(&d, &Advanced::default(), |v| {
            laid(f, v);
            v.tree.settle(v.clock);
            if let Some(to) = to {
                let y = under(v, to) + v.tree.page(v.nodes.scroll.unwrap()).unwrap().target();
                v.tree.scroll(v.nodes.scroll.unwrap(), |p| p.jump(y + 3));
                v.tree.settle(v.clock);
                v.tree.arrange(v.room, v.measure);
                f.update_frame(v);
            }
            at = under(v, name);
        });
        at
    };
    let at = show(&mut f, Some("P20"), "P20");
    assert!((-4..=-2).contains(&at), "{at}");
    pick(&mut f, "name");
    assert_eq!(show(&mut f, None, "P20"), at);
    // Another project came before it.
    let Some(Value::Array(mut rows)) = many(40).swap_remove("projects") else {
        panic!()
    };
    rows.push(map(r#"{"key":"new","label":"A new one","input":1}"#).into());
    let mut card = many(40);
    card.insert("projects".into(), Value::Array(rows));
    f.c.cards.insert("advanced-analytics", card);
    assert_eq!(show(&mut f, None, "P20"), at);
    pick(&mut f, "");
    assert_eq!(show(&mut f, None, "P20"), at);
}
