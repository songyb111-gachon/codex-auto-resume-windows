//! The explanation of a row does not keep quiet about words that cannot be read now.
use super::*;

#[test]
fn words_that_cannot_be_read_are_said_to_be() {
    matrix(false, |layout, _, _| {
        for (held, said) in [("null", true), ("false", false)] {
            let mut d = data("pending");
            let row = map(&format!(
                r#"{{"interruption_id":"r","thread_id":"t","hold":"account_changed","gates":{{"engine_compatible":["WAIT","held"]}},"once_words":{held},"code":"scheduled"}}"#
            ));
            let row = PendingRow::read(Value::Object(row)).unwrap();
            d.snapshot.as_mut().unwrap().pending = Part::Got(vec![row]);
            let s = mount(layout, &d, &mut Book::default());
            let gates = s.nodes.id("pending.gates").unwrap();
            let body = &s.tree.get::<Gates>(gates).unwrap().checks.body;
            let line = "\nWords for this time · This cannot be read right now";
            assert_eq!(body.ends_with(line), said, "{body}");
        }
    });
}
