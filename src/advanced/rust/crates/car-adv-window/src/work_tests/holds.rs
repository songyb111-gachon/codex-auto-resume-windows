//! A message on its way holds the Chat's own Send and nothing else, and words not sent yet hold the window's replacement.
use super::{behavior::view, *};
use car_window::{data::Read, page::Book, pages::PageSpec};

fn mounted() -> (Advanced, Book, Data) {
    let (plug, mut book, mut d) = (Advanced::default(), Book::default(), Data::default());
    let list = chat().warm.c;
    plug.lists.shared.borrow_mut().c = list;
    d.now = 100.;
    d.page = "chat".into();
    let spec = PageSpec {
        name: "chat",
        tab: "",
        create: || Box::new(chat()),
    };
    view(&d, &plug, |v| book.mount(spec, v));
    book.flush(&mut d, 0);
    d.drain();
    (plug, book, d)
}
fn asked(book: &mut Book, d: &mut Data) -> Vec<(u64, String)> {
    d.now += 3.;
    book.send(Message::Tick, d);
    book.flush(d, 0);
    let calls = d.drain().into_iter();
    calls
        .filter_map(|(read, call)| match read {
            Read::Page(id) if call.command == "advanced-chat-read" => Some((id, call.command)),
            _ => None,
        })
        .collect()
}
#[test]
fn a_message_on_its_way_is_read_again_and_leaves_the_other_buttons_free() {
    for hidden in [false, true] {
        let (plug, mut book, mut d) = mounted();
        if hidden {
            d.page = "overview".into();
            view(&d, &plug, |v| book.mount(car_window::pages::STANDARD[0], v));
        }
        for state in ["waiting", "in_flight"] {
            let read = asked(&mut book, &mut d);
            assert_eq!(read.len(), 1, "{state}, hidden: {hidden}");
            assert!(!d.busy.waiting(), "{state}, hidden: {hidden}");
            let raw = format!(
                r#"{{"done":true,"words_limit":200,"messages":[{{"state":"{state}","chat_id":41}}]}}"#
            );
            let Message::Reply(_, answer) = ok("advanced-chat-read", &raw) else {
                panic!()
            };
            book.reply(read[0].0, answer, &mut d);
        }
        let read = asked(&mut book, &mut d);
        let Message::Reply(_, answer) = ok(
            "advanced-chat-read",
            r#"{"done":true,"words_limit":200,"messages":[]}"#,
        ) else {
            panic!()
        };
        book.reply(read[0].0, answer, &mut d);
        assert!(asked(&mut book, &mut d).is_empty(), "it is over");
    }
}
#[test]
fn a_second_message_waits_for_the_first() {
    let mut p = chat();
    assert!(!p.ready());
    p.view.as_mut().unwrap().shift_remove("messages");
    assert!(p.ready());
    p.owed = true;
    assert!(!p.ready());
}
#[test]
fn words_not_sent_yet_are_unsent_and_no_open_question() {
    let mut p = chat();
    assert!(p.unsent() && !p.dirty());
    p.warm.fields.edits.clear();
    assert!(!p.unsent());
    let mut f = feature("usage_wrap_up", "unused", "{}");
    let set = |f: &mut Features, key, words: &str| {
        let kind = car_ui::edit::Kind::Multi;
        let mut e = f.fields.field(key, "", kind, 200, "");
        e.load(words);
        f.fields.changed(key, e);
        f.unsent()
    };
    assert!(!set(&mut f, "report.login", "ExampleUser"));
    assert!(set(&mut f, "message.words", "words") && !f.dirty());
    assert!(!set(&mut f, "message.words", " "));
    f.c.cards.insert(
        "advanced-wordings".into(),
        map(r#"{"wordings":{"wrap_custom_weekly":"a\nb"}}"#),
    );
    assert!(!set(&mut f, "wrap_custom_weekly", "a\r\nb"), "as saved");
    assert!(set(&mut f, "wrap_custom_weekly", ""), "to be the usual one");
}
