//! A row's words for this time in the popup: whether there are any, and what its menu offers.
use super::model::{entry, tuple};
use super::words::say;
use car_machine::json::{Map, Value};
use car_machine::pyval::{self, Py};

/// True or false, or nothing where they cannot be read now, which is not to have none.
pub(super) fn held(row: &Value) -> Py<Value> {
    if matches!(row, Value::Object(row) if matches!(row.get("once_words"), Some(Value::Null))) {
        return Ok(Value::Null);
    }
    let found = pyval::get(row, "once_words")?;
    Ok(Value::Bool(matches!(found, Value::Bool(true))))
}

/// Adding or changing them, and taking them off; neither while they cannot be read.
pub(super) fn entries(
    task: &Value,
    strings: &Map,
    key: &Value,
    thread: &Value,
    waiting: bool,
) -> Py<Vec<Value>> {
    let held = held(task)?;
    let unread = matches!(held, Value::Null);
    let worded = matches!(held, Value::Bool(true));
    let label = if unread {
        format!(
            "{} · {}",
            say(strings, "once.title", &[]),
            say(strings, "pending.unavailable", &[])
        )
    } else if worded {
        say(strings, "menu.once_words_change", &[])
    } else {
        say(strings, "menu.once_words_add", &[])
    };
    let write = ["dashboard_row", "once_words"].map(Value::from);
    let write = write.into_iter().chain([key.clone(), thread.clone()]);
    let mut found = vec![entry(
        label,
        tuple(write.collect()),
        waiting && !unread,
        false,
        Value::Null,
    )];
    if worded {
        found.push(entry(
            say(strings, "menu.once_words_remove", &[]),
            tuple(vec![Value::from("unsay"), key.clone(), thread.clone()]),
            true,
            false,
            Value::Null,
        ));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_machine::json::from_str;

    #[test]
    fn words_that_cannot_be_read_are_neither_changed_nor_taken_off() {
        let ids = Value::from("a");
        let menu = |held: &str| {
            let row = from_str(&format!("{{{held}}}")).unwrap();
            entries(&row, &Map::new(), &ids, &ids, true)
                .unwrap()
                .iter()
                .map(|item| {
                    let Value::Object(item) = item else { panic!() };
                    (item["text"].clone(), item["enabled"].clone())
                })
                .collect::<Vec<_>>()
        };
        let said = |text: &str, on: bool| (Value::from(text), Value::Bool(on));
        let add = said("Add words for this time...", true);
        assert_eq!(menu(""), std::slice::from_ref(&add));
        assert_eq!(menu(r#""once_words":false"#), [add]);
        assert_eq!(
            menu(r#""once_words":true"#),
            [
                said("Change words for this time...", true),
                said("Remove words for this time", true)
            ]
        );
        assert_eq!(
            menu(r#""once_words":null"#),
            [said(
                "Words for this time · This cannot be read right now",
                false
            )]
        );
    }
}
