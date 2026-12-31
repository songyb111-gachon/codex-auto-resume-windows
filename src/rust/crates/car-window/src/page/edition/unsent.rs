//! Words typed and not sent hold back the window that would replace this one, and nothing else.
use super::*;

struct Typed(bool);
impl Page for Typed {
    fn build(&mut self, _: &mut View<'_>) {}
    fn unsent(&self) -> bool {
        self.0
    }
    fn receive(&mut self, m: Message, _: &Data, out: &mut Vec<Effect>) {
        if matches!(m, Message::Press("close")) {
            out.push(Effect::Close)
        }
    }
}
#[test]
fn unsent_words_are_no_question_at_a_close() {
    let mut b = Book::default();
    let mut d = Data::default();
    b.pages.insert("typed", Box::new(Typed(true)));
    assert!(b.unsent() && !b.dirty());
    b.deliver("typed", Message::Press("close"), &d);
    b.flush(&mut d, 0);
    assert!(b.closes());
}
#[test]
fn a_page_that_follows_something_is_ticked_hidden_and_holds_nothing() {
    struct Follows;
    impl Page for Follows {
        fn build(&mut self, _: &mut View<'_>) {}
        fn follows(&self) -> bool {
            true
        }
        fn receive(&mut self, m: Message, _: &Data, out: &mut Vec<Effect>) {
            if matches!(m, Message::Tick) {
                out.push(Effect::Status)
            }
        }
    }
    let mut b = Book::default();
    let mut d = Data::default();
    b.pages.insert("followed", Box::new(Follows));
    b.current = Some("overview");
    b.send(Message::Tick, &d);
    b.flush(&mut d, 0);
    assert!(!d.busy.waiting());
    assert_eq!(d.drain().len(), 1);
}
/// It holds one value back for its pause.
struct Paused(Option<u8>);
impl Page for Paused {
    fn build(&mut self, _: &mut View<'_>) {}
    fn owes(&self) -> bool {
        self.0.is_some()
    }
    fn hurry(&mut self, d: &Data, out: &mut Vec<Effect>) {
        if !d.busy.waiting()
            && let Some(n) = self.0.take()
        {
            let mut call = Call::read("write");
            call.mode = Mode::Edition { action: true };
            call.argument = n.to_string();
            out.push(Effect::Call("write", call, Work::Action))
        }
    }
}
#[test]
fn a_close_writes_what_waited_for_its_pause_once_and_waits_for_it() {
    let (mut b, mut d) = (Book::default(), Data::default());
    b.pages.insert("paused", Box::new(Paused(Some(7))));
    assert!(b.owes());
    b.close = true;
    b.flush(&mut d, 0);
    assert!(!b.owes() && b.stopping() && !b.close);
    let written: Vec<_> = d.drain().into_iter().map(|(_, c)| c.argument).collect();
    assert_eq!(written, ["7"]);
    let done = crate::data::tests::good(r#"{"ok":true,"result":{"done":true}}"#);
    b.reply(b.next, done, &mut d);
    b.flush(&mut d, 1);
    assert!(b.close);
    assert!(d.drain().is_empty());
}
