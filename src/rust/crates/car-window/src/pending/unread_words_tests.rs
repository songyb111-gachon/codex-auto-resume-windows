//! Words for this time that cannot be read now are told as that, not as none.
use super::*;
use car_machine::json::Value;

#[test]
fn they_are_neither_changed_nor_taken_off_until_they_can_be_read() {
    let d = Data::new();
    let w = Words {
        locale: "en",
        data: &d,
    };
    let mut row = crate::tools::tests::row();
    let mut end = |held: Value| {
        row.insert("once_words".into(), held);
        entries(&w, &row, &mut vec![])[8..]
            .iter()
            .map(|i| (i.label.clone(), i.enabled))
            .collect::<Vec<_>>()
    };
    let said = |text: &str, on| (text.to_owned(), on);
    assert_eq!(
        end(Value::Null),
        [said(
            "Words for this time · This cannot be read right now",
            false
        )]
    );
    assert_eq!(
        end(false.into()),
        [said("Add words for this time...", true)]
    );
    assert_eq!(end(true.into()).len(), 2);
    row.insert("once_words".into(), Value::Null);
    assert!(!Action::Once.offered(Some(&row), true, 0.));
    assert!(!Action::Remove.offered(Some(&row), true, 0.));
}
