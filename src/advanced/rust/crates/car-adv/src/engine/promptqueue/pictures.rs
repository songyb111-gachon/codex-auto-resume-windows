//! The pictures of a message that is offered or on its way.

use std::cell::RefCell;

use super::*;

/// The message of each occurrence handed to core. One whose row cannot be read for a moment keeps its pictures: without
/// them it would go as words alone, or be looked for under another proof and be over while Codex still holds it.
#[derive(Default)]
pub(super) struct Handed(RefCell<Vec<Known>>);

struct Known {
    record: String,
    prompt: String,
}

impl Handed {
    pub(super) fn add<'a>(&self, rows: impl IntoIterator<Item = &'a Row>) {
        self.0
            .borrow_mut()
            .extend(rows.into_iter().map(|row| Known {
                record: thread_key(sql::get(row, "record_id")),
                prompt: thread_key(sql::get(row, "prompt_id")),
            }));
    }

    /// The message of `record`, as it was last handed over.
    fn prompt_of(&self, record: &str) -> Option<String> {
        let known = self.0.borrow();
        let found = known.iter().rev().find(|known| known.record == record)?;
        Some(found.prompt.clone())
    }

    /// No others are asked about.
    pub(super) fn replace(&self, rows: &[Row]) {
        self.0.borrow_mut().clear();
        self.add(rows);
    }
}

impl PromptQueue {
    /// `images_of(record)`: the copies' paths of the message whose occurrence is `record`, in order.
    pub(super) fn images(&self, record: &Value) -> Vec<String> {
        let Value::Object(map) = record else {
            return Vec::new();
        };
        let (key @ Value::Str(id), false) = (
            sql::get(map, "record_id"),
            map.contains_key("interruption_id"),
        ) else {
            return Vec::new();
        };
        let Some(binding) = &self.binding else {
            return Vec::new();
        };
        let prompt =
            binding.with(
                |scoped| match scoped.state.prompts(&Value::Null, &Value::Bool(true)) {
                    Ok(rows) => rows
                        .iter()
                        .find(|row| sql::py_eq(sql::get(row, "record_id"), key))
                        .map(|row| thread_key(sql::get(row, "prompt_id"))),
                    Err(_) => self.handed.prompt_of(id.as_str()?),
                },
            );
        let Some(prompt) = prompt.flatten() else {
            return Vec::new();
        };
        let kept = crate::images::of(&self.folder(), &prompt);
        kept.into_iter().map(|(_, path)| path).collect()
    }
}
