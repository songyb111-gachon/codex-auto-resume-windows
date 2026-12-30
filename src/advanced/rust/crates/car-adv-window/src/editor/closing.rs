use super::*;

#[test]
fn dashboard_regression_discard_is_explicit_and_preserves_the_draft() {
    let mut c = Catalog {
        words: crate::tests::english(),
        locale: "en".into(),
        ..Default::default()
    };
    c.adopt(crate::tests::map(
        r#"{"done":true,"generation":3,"capabilities":[{"id":"prompt_queue","state":"armed"}]}"#,
    ));
    let prompts = crate::tests::map(r#"{"generation":3}"#);
    let d = Data::default();
    let mut out = vec![];
    let mut editor = Editor::open(&c, &prompts, vec![], None, &mut out).unwrap();
    assert!(!editor.dirty());
    editor.draft.borrow_mut().words = "draft".into();
    assert!(editor.dirty());
    for answer in [Outcome::Cancel, Outcome::Accept] {
        editor.closing = true;
        editor.receive(
            Message::Answered("compose", ResultOf::Called),
            &c,
            None,
            &d,
            &mut out,
        );
        let Effect::Over("compose.discard", ask) = out.pop().unwrap() else {
            panic!()
        };
        let dialog = crate::work_tests::build_dialog(Effect::Ask("compose.discard", ask));
        assert!(dialog.cancel.is_some());
        assert_eq!(dialog.focus, dialog.cancel);
        assert_eq!(dialog.default, dialog.cancel);
        editor.receive(
            Message::Answered("compose.discard", ResultOf::Dialog(answer, None)),
            &c,
            None,
            &d,
            &mut out,
        );
        assert_eq!(editor.discard, answer == Outcome::Accept);
        assert_eq!(editor.draft.borrow().words, "draft");
    }
}
