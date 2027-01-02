use super::*;
use crate::tools::tests::{Harness, build};

#[test]
fn the_button_asks_about_the_private_target_and_copy_remains_anonymous() {
    let mut p = Report::check("en");
    let mut h = Harness::default();
    let mut d = build(&mut p);
    h.step(&mut p, &mut d, 0, None, None);
    let _ = h.one("detection-check");
    let reply=Reply::read(json::from_str(r#"{"ok":true,"result":{"lines":["thread-1: off"],"off_conversation":{"thread_id":"sample","name":"Example"}}}"#).unwrap()).unwrap();
    h.step(
        &mut p,
        &mut d,
        1,
        None,
        Some(("detection-check", Ok(reply))),
    );
    assert_eq!(d.stops().len(), 3);
    let ids = p.parts.as_ref().unwrap();
    let enable = d
        .stops()
        .into_iter()
        .find(|k| *k != ids.copy && *k != ids.well)
        .unwrap();
    let copy = ids.copy;
    h.step(&mut p, &mut d, 2, Some(copy), None);
    assert_eq!(h.clip, "thread-1: off");
    h.step(&mut p, &mut d, 3, Some(enable), None);
    assert!(matches!(h.out.as_slice(), [Effect::Ask("question", _)]));
    let mut tools = Tools {
        conversation: p.actions.clone(),
        ..Default::default()
    };
    h.out.clear();
    tools.receive(
        Message::Answered(
            "question",
            ResultOf::Dialog(car_ui::dialog::Outcome::Accept, None),
        ),
        &h.data,
        &mut h.out,
    );
    let call = h.one("record");
    assert_eq!(call.command, "thread-enabled");
    assert_eq!(
        crate::tools::tests::args(&call)["thread_id"],
        Value::from("sample")
    );
}

#[test]
fn the_visible_conversation_button_fits_in_every_language() {
    use crate::tools::tests::{checks, matrix};
    matrix(|locale, setter, room, skin| {
        let mut p = Report::check(locale);
        let mut dialog = p
            .build(setter, crate::page::measure(setter, room), room, skin)
            .unwrap();
        let mut h = Harness::default();
        let reply=Reply::read(json::from_str(r#"{"ok":true,"result":{"lines":["thread-1"],"off_conversation":{"thread_id":"sample"}}}"#).unwrap()).unwrap();
        h.step(&mut p, &mut dialog, 0, None, None);
        h.step(
            &mut p,
            &mut dialog,
            1,
            None,
            Some(("detection-check", Ok(reply))),
        );
        assert!(
            dialog
                .stops()
                .contains(&p.parts.as_ref().unwrap().enable.unwrap())
        );
        checks(&dialog, setter, skin)
    })
}
