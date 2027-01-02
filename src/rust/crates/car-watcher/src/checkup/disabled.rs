use super::*;
use car_machine::vocab_gen::domain_skips::CONVERSATION_OFF;

impl Turn {
    /// Keep the recorded state in the report even when the switch can restore the wait.
    pub(super) fn include_records(
        &mut self,
        store: &car_store::Store,
        records: &[car_machine::domain::record::Record],
        source: &LocalSource,
    ) {
        if !self.brought {
            return;
        }
        let field = |name: &str| self.cells.get(name).unwrap_or(&NULL);
        for record in records {
            let of = |name: &str| record.field(name);
            if of("thread_id") != field("thread_id") || of("turn_id") != field("turn_id") {
                continue;
            }
            self.taken.push(of("state").clone());
            if car_store::value::text(of("state")) == Some("cancelled")
                && self
                    .remaining
                    .iter()
                    .any(|reason| reason == CONVERSATION_OFF)
                && number(field("completed_at")) == number(of("completed_at"))
                && field("category") == of("category")
                && let Ok(folder) = car_policy::settings::homes::key(
                    &car_control::host::PlatformOs,
                    &source.home.as_str().into(),
                )
            {
                let home = if self.home.is_some() {
                    folder.as_str()
                } else {
                    ""
                };
                self.switched = store
                    .switch_cancel(record.to_row(), home, &folder)
                    .is_ok_and(|event| event.is_some());
            }
        }
    }
}

/// The summary is about the last failed turn. Otherwise the first
/// unrecorded turn whose reasons include this switch owns the button.
fn first<'a>(turns: &'a [Turn], summary: &str) -> Option<&'a Turn> {
    let visible = |turn: &&Turn| {
        turn.brought
            && (turn.taken.is_empty() || turn.switched)
            && turn
                .remaining
                .iter()
                .any(|reason| reason == CONVERSATION_OFF)
    };
    if summary == "taken"
        && let Some(latest) = turns.iter().rfind(|turn| turn.brought)
        && latest.switched
        && visible(&latest)
    {
        Some(latest)
    } else if summary == CONVERSATION_OFF {
        turns.iter().rfind(visible)
    } else {
        turns.iter().find(visible)
    }
}

pub(super) fn target(
    turns: &[Turn],
    sources: &[(Option<i64>, LocalSource)],
    summary: &str,
) -> Option<Value> {
    let turn = first(turns, summary)?;
    let id = car_store::value::get(&turn.cells, "thread_id");
    let thread = car_control::error::thread_id(id).ok()?;
    let mut labels = sources
        .iter()
        .find(|(home, _)| *home == turn.home)
        .and_then(|(_, source)| source.identity(&thread).ok())
        .unwrap_or_default();
    labels.insert("thread_id".into(), id.clone());
    Some(labels.into())
}

#[test]
fn the_first_explanation_owns_the_button_and_lines_keep_only_aliases() {
    let turn = |id: &str| Turn {
        cells: obj(vec![("thread_id", id.into()), ("status", "failed".into())]),
        thread: "thread-1".into(),
        home: None,
        under: None,
        brought: true,
        remaining: vec![CONVERSATION_OFF.into()],
        taken: vec![],
        switched: false,
    };
    let mut turns = [turn("private-A"), turn("private-B")];
    assert_eq!(
        first(&turns, CONVERSATION_OFF).unwrap().cells["thread_id"],
        Value::from("private-B")
    );
    assert_eq!(
        first(&turns, "watcher_stopped").unwrap().cells["thread_id"],
        Value::from("private-A")
    );
    let result = Value::Object(obj(vec![(
        "conversations",
        Value::Array(turns.iter().map(Turn::to_value).collect()),
    )]));
    let said = lines(&result, 0., "en").join(" ");
    assert!(
        said.contains("thread-1") && !said.contains("private-A") && !said.contains("private-B")
    );
    for turn in &mut turns {
        turn.taken.push("cancelled".into());
    }
    assert!(first(&turns, "taken").is_none());
    turns[1].switched = true;
    assert_eq!(
        first(&turns, "taken").unwrap().cells["thread_id"],
        Value::from("private-B")
    );
}
