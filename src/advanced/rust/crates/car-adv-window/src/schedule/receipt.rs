use super::*;
use crate::tests::{english, map as map_of};

/// The rows are chosen anew while the core works.
#[test]
fn a_receipt_belongs_to_the_message_it_was_asked_for() {
    let mut bar = Bar::new(true);
    let d = Data::default();
    {
        let mut s = bar.shared.borrow_mut();
        s.c.words = english();
        s.c.adopt(map_of(
            r#"{"done":true,"generation":3,"capabilities":[{"id":"prompt_queue","state":"armed"}]}"#,
        ));
        s.prompts = map_of(
            r#"{"generation":4,"prompts":[{"state":"waiting","prompt_id":6},{"state":"waiting","prompt_id":2}]}"#,
        );
        s.rebuild(&d);
    }
    bar.selection = "prompt 2".into();
    let mut out = vec![];
    bar.receive(Message::Press("schedule.cancel"), &d, &mut out);
    assert!(matches!(
        out.as_slice(),
        [Effect::Call("advanced-prompt-cancel", ..)]
    ));
    bar.selection = "prompt 6".into();
    let said = map_of(r#"{"ok":true,"result":{"done":true,"cancelled":"cancelled"}}"#);
    let answer = Message::Reply("advanced-prompt-cancel", Ok(Reply::Ok(said)));
    bar.receive(answer, &d, &mut out);
    let word = bar.shared.borrow().c.w("done.reset_cancelled");
    assert_eq!(bar.note, Some(("prompt 2".into(), word)));
}
