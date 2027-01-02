//! The code build.rs makes says no place in the folder of the build: that folder's path would go into the setup program and
//! the Dashboard, and two builds of one source would differ.

mod plain {
    include!("made_code/plain.rs");
}
mod brought {
    include!("made_code/brought.rs");
    brought!();
}

#[test]
fn code_that_a_macro_brings_stands_where_the_macro_is_called() {
    assert!(plain::plain().ends_with("plain.rs"), "{}", plain::plain());
    let said = brought::brought();
    assert!(said.ends_with("made_code.rs"), "{said}");
}

#[test]
fn every_function_this_crate_makes_is_brought_by_a_macro() {
    let mut made = 0;
    for entry in std::fs::read_dir(env!("OUT_DIR")).expect("the build's folder") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|kind| kind != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("made code");
        made += 1;
        assert!(
            text.starts_with("macro_rules! ") || !text.contains("fn "),
            "{}",
            path.display()
        );
    }
    assert_eq!(made, 3);
}
