use super::*;
use crate::page::{Page, View};

/// Words in a field, or a number that waits for its pause.
struct Typed(bool);
impl Page for Typed {
    fn build(&mut self, _: &mut View<'_>) {}
    fn unsent(&self) -> bool {
        self.0
    }
    fn owes(&self) -> bool {
        !self.0
    }
}
/// Whether the window goes, and what its installer finds.
fn asked(name: &str, words: bool, raised: bool, close: bool) -> (bool, Option<String>) {
    let root = std::env::temp_dir().join(format!("car-{name}-{}", std::process::id()));
    std::fs::create_dir_all(root.join("config")).unwrap();
    let mut book = Book::default();
    let create: fn() -> Box<dyn Page> = if words {
        || Box::new(Typed(true))
    } else {
        || Box::new(Typed(false))
    };
    book.page(crate::pages::PageSpec {
        name: "typed",
        tab: "",
        create,
    });
    book.close = close;
    let mut watch = Watch {
        event: None,
        signal: Signal::default(),
        leaving: Rc::default(),
    };
    let goes = watch.answer(raised, &root, &mut book, false, String::new, || panic!());
    let there = [true, false].into_iter().find_map(|unsaved| {
        let path = root.join("config").join(file(unsaved, std::process::id()));
        std::fs::read_to_string(path).ok()
    });
    std::fs::remove_dir_all(root).unwrap();
    (goes, there)
}
#[test]
fn unsent_words_hold_back_a_replacement_and_no_close() {
    let unsaved = Some("unsaved".to_owned());
    assert_eq!(asked("words", true, true, false), (false, unsaved));
    assert_eq!(asked("words-close", true, false, true), (true, None));
    assert_eq!(asked("words-both", true, true, true), (true, None));
}

/// A number that waits for its pause is written first. Nothing is said until then.
#[test]
fn a_number_not_written_yet_is_waited_for() {
    for (raised, close) in [(true, false), (false, true)] {
        assert_eq!(asked("number", false, raised, close), (false, None));
    }
}
