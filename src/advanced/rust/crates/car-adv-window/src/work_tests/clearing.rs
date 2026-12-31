//! Clear history deletes what History shows, and hides what its question counted.
use super::{behavior::view, *};
use car_ui::{
    chrome::Spoken,
    controls::{Ability, Control, button::Button},
};
use car_window::page::{Book, View};

fn clear(v: &View<'_>) -> Ability {
    let id = v.nodes.id("history.clear").unwrap();
    let button = v.tree.get::<Spoken<Button>>(id).unwrap();
    button.0.touch().ability()
}
#[test]
fn an_unread_history_has_nothing_to_clear() {
    let plug = Advanced::default();
    plug.lists.shared.replace(ready());
    let page = |history: &str| {
        let mut d = data(&format!(
            r#"{{"ok":true,"status":{{}},"pending":[],{history},"week":{{}}}}"#
        ));
        d.page = "history".into();
        plug.snapshot(d.snapshot.as_ref());
        d
    };
    for (history, ability) in [
        (r#""history":[]"#, Ability::Ready),
        (r#""history_error":"unreadable""#, Ability::Off),
    ] {
        let mut d = page(history);
        let mut book = Book::default();
        view(&d, &plug, |v| {
            book.mount(car_window::pages::STANDARD[2], v);
            book.update(v);
            assert_eq!(clear(v), ability, "{history}");
        });
        // Pressed while it could still be read.
        plug.lists.shared.borrow_mut().clear = true;
        book.send(Message::Tick, &d);
        book.flush(&mut d, 0);
        assert_eq!(book.dialogs.len(), usize::from(ability == Ability::Ready));
        plug.lists.shared.borrow_mut().clear = false;
    }
}
