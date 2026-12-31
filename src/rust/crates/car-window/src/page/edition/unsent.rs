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
