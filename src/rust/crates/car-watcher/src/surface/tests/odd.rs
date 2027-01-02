//! The popup's rows and status over cells nobody writes: what the icon's snapshot counts of them and what is drawn
//! beside them. Written down before the cells got types (tests/data/odd_popup.txt).
use super::*;

#[path = "../../../tests/support/odd_cells.rs"]
mod cells;
#[path = "../../../tests/support/written.rs"]
mod written;

fn wire(value: &Value) -> String {
    let options = car_machine::json::Options::new().separators(",", ":");
    car_machine::json::to_string(value, &options).unwrap()
}

const GIVEN: &str = r#"{"status":{"enabled":true,"settings":{}},"rows":[
{"interruption_id":"a","thread_id":"t-a","state":"waiting_retry","eligible_at":110.0,"thread_enabled":true,"overlays":["app_server_unmatched"],"hold":null},
{"interruption_id":"b","thread_id":"t-b","state":"waiting_retry","eligible_at":120},
{"interruption_id":"c","thread_id":"t-c","state":"turn_started"}]}"#;

fn shared(given: &Value) -> Shared {
    let mut shared = Shared::default();
    shared.adopt(&catalog_for(&Map::from([(
        "interface_language".into(),
        "en".into(),
    )])));
    if let Value::Object(given) = given {
        shared.model.status = given.get("status").cloned();
        shared.model.rows = match given.get("rows") {
            Some(Value::Array(rows)) => Some(rows.clone()),
            _ => None,
        };
    }
    shared
}

fn counts(given: &Value) -> String {
    let mut snapshot = Map::from([("unavailable".into(), true.into())]);
    read::sync_counts(&shared(given).model, &mut snapshot);
    wire(&Value::Object(snapshot))
}

fn drawn(given: &Value) -> String {
    let field = shared(given).field(100.0).map;
    let Some(Value::Object(view)) = field.get("view") else {
        return format!("no view, menus {}", wire(field.get("menus").unwrap()));
    };
    let mut said: Vec<String> = ["next_at", "zero_text", "notice_until", "error"]
        .iter()
        .filter_map(|key| Some(format!("{key}={}", wire(view.get(*key)?))))
        .collect();
    if let Some(Value::Array(tasks)) = view.get("tasks") {
        for task in tasks {
            let Value::Object(task) = task else {
                said.push(wire(task));
                continue;
            };
            let cell = |key: &str| task.get(key).map_or("-".to_owned(), wire);
            said.push(format!(
                "[{} {} {}]",
                cell("interruption_id"),
                cell("due"),
                cell("pattern")
            ));
        }
    }
    let menus = match field.get("menus") {
        Some(Value::Array(menus)) => menus
            .iter()
            .map(|menu| match menu {
                Value::Array(pair) => wire(&pair[0]),
                _ => "?".into(),
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "?".into(),
    };
    format!("{} menus {menus}", said.join(" "))
}

#[test]
fn every_odd_row_is_counted_and_drawn_as_it_was() {
    let mut said = vec![
        format!("counts => {}", counts(&cells::json(GIVEN))),
        format!("drawn => {}", drawn(&cells::json(GIVEN))),
    ];
    for path in [
        "status",
        "status/enabled",
        "rows",
        "rows/0",
        "rows/0/interruption_id",
        "rows/0/state",
        "rows/0/eligible_at",
        "rows/0/thread_enabled",
        "rows/0/overlays",
        "rows/0/hold",
        "rows/1/eligible_at",
        "rows/2/state",
    ] {
        for (what, answer) in [("counts", counts as fn(&Value) -> String), ("drawn", drawn)] {
            said.extend(
                cells::each(GIVEN, path, answer)
                    .into_iter()
                    .map(|line| format!("{what} {line}")),
            );
        }
    }
    written::hold(
        "odd-popup",
        &said,
        include_str!("../../../tests/data/odd_popup.txt"),
    );
}
