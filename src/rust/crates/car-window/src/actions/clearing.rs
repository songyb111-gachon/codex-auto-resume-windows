//! Clear history hides no more than its question counted.
use super::*;

/// The question is about what had ended when it was put.
#[test]
fn clear_history_says_how_far_its_question_went() {
    let raw = r#"{"ok":true,"status":{},"pending":[],"history":[{"outcome_at":170.5}],"week":{}}"#;
    let mut d = Data::default();
    d.snapshot = Some(
        car_surface::wire::Dashboard::read(car_machine::json::from_str(raw).unwrap()).unwrap(),
    );
    for (now, through) in [(200.25, "200.25"), (100., "170.5")] {
        d.now = now;
        let w = Words {
            data: &d,
            locale: "en",
        };
        let (mut actions, mut out) = (Actions::default(), vec![]);
        actions.start(Clear, None, true, &w, &mut out);
        let accept = crate::page::ResultOf::Dialog(car_ui::dialog::Outcome::Accept, None);
        let Some(Effect::Ask(key, _)) = out.pop() else {
            panic!("no question")
        };
        actions.receive(crate::page::Message::Answered(key, accept), &w, &mut out);
        let Some(Effect::Call(_, call, _)) = out.pop() else {
            panic!("no call")
        };
        assert_eq!(call.argument, format!(r#"{{"through":{through}}}"#));
    }
}
