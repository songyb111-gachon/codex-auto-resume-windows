//! What a person chose is kept: a conversation that is away for a while, a number whose pause was cut short, the choice that
//! stands.
use super::*;
use car_ui::access::Act;
use car_window::{page::Book, pages::PageSpec};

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
#[test]
fn a_number_is_written_when_its_page_is_left() {
    let plug = Advanced::default();
    let (mut book, mut d) = (Book::default(), Data::default());
    d.now = 100.;
    d.page = "advanced".into();
    let spec = PageSpec {
        name: "advanced",
        tab: "",
        create: || {
            let mut f = crate::tests::loaded();
            f.c.list.insert("global_hourly_default".into(), 10.into());
            Box::new(f)
        },
    };
    view(&d, &plug, |v| book.mount(spec, v));
    book.flush(&mut d, 0);
    d.drain();
    book.deliver("advanced", Message::Access("hourly", Act::Set(7.)), &d);
    let written = |book: &mut Book, d: &mut Data| {
        book.flush(d, 0);
        let calls = d.drain().into_iter().map(|(_, call)| call);
        let ceilings = calls.filter(|call| call.command == "advanced-ceiling");
        ceilings.map(|call| call.argument).collect::<Vec<_>>()
    };
    assert!(written(&mut book, &mut d).is_empty(), "its pause runs");
    d.page = "overview".into();
    view(&d, &plug, |v| book.mount(car_window::pages::STANDARD[0], v));
    let ceilings = written(&mut book, &mut d);
    assert_eq!(ceilings.len(), 1);
    assert!(ceilings[0].contains(r#""global_hourly":7"#), "{ceilings:?}");
    d.now += 5.;
    book.send(Message::Tick, &d);
    assert!(written(&mut book, &mut d).is_empty(), "once");
}
#[test]
fn a_refused_choice_goes_back_and_can_be_made_again() {
    let mut p = chat();
    let d = Data::default();
    for _ in 0..2 {
        let mut out = vec![];
        p.pick("chat.click", 2, &d, &mut out);
        assert_eq!(calls(out).len(), 1);
        let lost = Message::Reply("update", Err(car_window::bridge::Error::Lost));
        let out = send(&mut p, &d, lost);
        assert!(matches!(
            out.as_slice(),
            [Effect::Ask("report", _), Effect::Refresh, Effect::Rebuild]
        ));
    }
    let taken = Message::Reply("update", Ok(Reply::Ok(Map::new())));
    assert!(matches!(
        send(&mut p, &d, taken).as_slice(),
        [Effect::Refresh]
    ));
}
