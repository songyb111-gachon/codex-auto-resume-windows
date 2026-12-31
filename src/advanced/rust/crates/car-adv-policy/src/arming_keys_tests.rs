use super::*;
use car_machine::json::{Options, to_string};

fn encoded(value: Value) -> String {
    to_string(&value, &Options::new().ensure_ascii(false)).unwrap()
}

#[test]
fn the_registry_and_preview_keep_their_order_and_words() {
    let states = States(vec![
        (
            "extra_key_longer_than_inline_storage".into(),
            ArmingState::Off,
        ),
        ("second".into(), ArmingState::Armed),
    ]);
    assert_eq!(
        encoded(states.to_json()),
        r#"{"extra_key_longer_than_inline_storage": "off", "second": "armed"}"#
    );
    let keys = [WordingKey::WrapCustomWeekly, WordingKey::WrapCustomFiveHour];
    let found = BTreeMap::from([(keys[1], Some("first".to_string()))]);
    let shown = [
        (60, None),
        (5, Some("five".into())),
        (60, Some("hour".into())),
    ];
    let (words, previews) = fields(&keys, &found, &shown);
    assert_eq!(
        encoded(words),
        r#"{"wrap_custom_weekly": null, "wrap_custom_five_hour": "first"}"#
    );
    assert_eq!(encoded(previews), r#"{"60": "hour", "5": "five"}"#);
}

#[test]
fn registry_order_keeps_the_relative_order_of_extra_ids() {
    use crate::registry::{SHOWN_ORDER, definitions, shown};
    let mut registry = Registry::new(Vec::new()).unwrap();
    let mut sample = definitions().remove(0);
    for id in ["extra_z", SHOWN_ORDER[1], "extra_a", SHOWN_ORDER[0]] {
        sample.id = id.to_owned();
        registry.definitions.push(sample.clone());
    }
    let ids: Vec<_> = shown(&registry).iter().map(|def| def.id.as_str()).collect();
    assert_eq!(ids, [SHOWN_ORDER[0], SHOWN_ORDER[1], "extra_z", "extra_a"]);
}

#[cfg(feature = "soak-probe")]
#[test]
fn discarded_views_leave_no_keys_behind() {
    let states = States(
        crate::registry::SHOWN_ORDER
            .iter()
            .map(|id| ((*id).to_owned(), ArmingState::Off))
            .collect(),
    );
    let keys = WordingKey::ALL;
    let found = BTreeMap::new();
    let before = Memo::probe_leaked_ids();
    for minute in 10000..11000 {
        drop(states.to_json());
        drop(fields(keys, &found, &[(minute, None)]));
    }
    let after = Memo::probe_leaked_ids();
    let uses = 1000 * (states.0.len() + keys.len() + 1);
    eprintln!("{uses} keys rendered, {before} retained before, {after} after");
    assert_eq!(after, 0);
}
