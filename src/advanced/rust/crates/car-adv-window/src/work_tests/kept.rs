//! What a person chose is kept: a conversation that is away for a while, a number whose pause was cut short, the choice that
//! stands.
use super::*;

fn combo(v: &car_window::page::View<'_>, key: &str) -> Option<usize> {
    let id = v.nodes.id(key).unwrap();
    let field = v.tree.get::<crate::dropdown::Field>(id).unwrap();
    field.combo.borrow().selected()
}
#[test]
fn a_draft_keeps_its_conversation_while_that_is_not_offered() {
    let d = Data::default();
    let mut f = feature("keep_going", "advanced-keep-going", "{}");
    let shared: crate::lists::Shared = Default::default();
    f.shared = Some(shared.clone());
    f.c.open = "keep_going".into();
    f.draft.select("keep.count", ("3".into(), "3".into()));
    let offer = |ids: &[&str]| {
        let names = ids.iter().map(|id| ((*id).into(), format!("Task {id}")));
        shared.borrow_mut().names = names.collect()
    };
    let drawn = |f: &mut Features| {
        let mut chosen = None;
        view(&d, &Advanced::default(), |v| {
            f.special_cards(v, v.host, &map(r#"{"state":"armed"}"#));
            chosen = combo(v, "keep.conversation");
        });
        (chosen, f.draft.get("keep.conversation"))
    };
    offer(&["a", "b"]);
    assert_eq!(drawn(&mut f), (Some(0), "a".into()), "the first at first");
    f.draft.pick("keep.conversation", 1);
    for ids in [&["a"][..], &[], &["a"]] {
        offer(ids);
        assert_eq!(drawn(&mut f), (None, String::new()));
        assert!(send(&mut f, &d, Message::Press("keep.add")).is_empty());
    }
    offer(&["c", "b", "a"]);
    assert_eq!(drawn(&mut f), (Some(1), "b".into()));
    offer(&["a"]);
    drawn(&mut f);
    f.draft.pick("keep.conversation", 0);
    offer(&["a", "b"]);
    assert_eq!(drawn(&mut f), (Some(0), "a".into()), "another was chosen");
}
