//! A private cell of the note beside the heartbeat. Never copy a conversation
//! or turn id to the note. The window already knows which conversations are off.
use car_control::disabled::stop_key;
use car_engine::detect::DisabledStop;
use car_machine::json::{Options, Value, to_string};
use car_store::value::Row;

const KEY: &str = "disabled_stops";

pub(super) fn write<'a>(
    note: &mut Row,
    homes: impl Iterator<Item = (&'a str, &'a [DisabledStop])>,
) {
    let mut newest: Vec<_> = homes
        .flat_map(|(home, stops)| stops.iter().map(move |stop| (home, stop)))
        .collect();
    newest.sort_by(|a, b| b.1.completed_at.total_cmp(&a.1.completed_at));
    let mut cells = Row::new();
    for (home, stop) in newest.into_iter().take(16) {
        cells.insert(
            stop_key(home, &stop.thread).into(),
            vec![stop.category.as_str().into(), stop.completed_at.into()].into(),
        );
    }
    if !cells.is_empty() {
        note.insert(KEY.into(), cells.into());
        fit(note);
    }
}

/// Older readers ignore unknown keys, but discard the whole note above 4 KiB.
pub(super) fn fit(note: &mut Row) {
    while note.contains_key(KEY) {
        if to_string(&note.clone().into(), &Options::wire().separators(",", ":"))
            .is_ok_and(|s| s.len() < 4096)
        {
            break;
        }
        if let Some(Value::Object(cells)) = note.get_mut(KEY)
            && cells.len() > 1
        {
            let last = cells.keys().last().unwrap().clone();
            cells.shift_remove(&last);
        } else {
            note.shift_remove(KEY);
        }
    }
}

#[test]
fn private_stops_keep_homes_separate_and_yield_space_to_health() {
    let one = [DisabledStop {
        thread: "example-thread".into(),
        turn: "example-turn".into(),
        category: "usage_limit".into(),
        completed_at: 41.,
    }];
    let mut note = Row::new();
    write(
        &mut note,
        [("", &one[..]), ("another", &one[..])].into_iter(),
    );
    assert!(matches!(note.get("disabled_stops"),Some(Value::Object(m)) if m.len()==2));
    assert!(!format!("{note:?}").contains("example"));
    note.insert("health".into(), "x".repeat(4060).into());
    fit(&mut note);
    assert_eq!(note.len(), 1);
    assert!(note.contains_key("health"));
}
