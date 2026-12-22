//! What the server reads whole: the panel's snapshot, and the recoveries a model asks for with the finished ones.

use car_policy::classify::reasons::RECOVERABLE;

use super::*;

/// How many rows `Control::history` answers at most, which the Dashboard's History page shows too.
const HISTORY_ROWS: usize = 200;

impl Server<'_> {
    /// `_snapshot()`: everything the settings panel needs, in one read. v0.6.29: a list of what waits that is refused -
    /// an older watcher still owning the state, a store that is busy - leaves the rest of the panel, as the
    /// Dashboard's own read does (`commands::dashboard`): no rows, and `pending_error` says why, `pending_error_code` in the closed words. v0.6.26 refused the
    /// whole panel then, so the page that explains a pending upgrade was the one thing nobody could see.
    pub(super) fn snapshot(&self) -> Out<Value> {
        let settings = self.control.get_settings()?;
        self.set_language(&settings);
        let status = self.status()?;
        let schema = Value::Array(self.control.describe_settings());
        let (pending, unread) = match self.control.list_pending(false, None) {
            Ok(rows) => (rows, None),
            Err(Failure::Control(error)) => (Vec::new(), Some((error.message, error.code))),
            Err(Failure::Other(_)) => (
                Vec::new(),
                Some((GENERIC_ERROR.into(), FALLBACK_CODE.into())),
            ),
        };
        let host = std::sync::Arc::clone(&self.control.host);
        let environ = |name: &str| host.environ(name);
        let windows = || host.windows_languages();
        let mut endonyms = Map::new();
        for (locale, name) in car_words::l10n::offered_endonyms() {
            endonyms.insert(Str::from(locale), Value::from(name));
        }
        let mut snapshot = object([
            ("status", status),
            ("schema", schema),
            ("settings", Value::Object(settings)),
            ("pending", Value::Array(pending)),
            (
                "reasons",
                Value::Array(RECOVERABLE.iter().map(|each| Value::from(*each)).collect()),
            ),
            ("endonyms", Value::Object(endonyms)),
            (
                "system_language",
                Value::from(car_words::l10n::from_system(&environ, &windows)),
            ),
        ]);
        if let (Value::Object(map), Some((why, code))) = (&mut snapshot, unread) {
            map.insert(Str::from("pending_error"), Value::Str(why));
            map.insert(Str::from("pending_error_code"), Value::from(code));
        }
        Ok(snapshot)
    }

    /// `list_pending` with `include_finished` (v0.6.29): every recovery that waits, and with them the rows the history
    /// shows - none it was cleared of, and the latest [`HISTORY_ROWS`] - oldest first, with whether older ones may have
    /// been left out. v0.6.26 listed every row ever stored, the cleared ones too.
    pub(super) fn with_finished(&self) -> Out<(Vec<Value>, bool)> {
        let mut rows = self.control.history(None)?;
        let full = rows.len() >= HISTORY_ROWS;
        for row in self.control.list_pending(false, None)? {
            let id = field(&row, "interruption_id");
            if !rows.iter().any(|each| field(each, "interruption_id") == id) {
                rows.push(row);
            }
        }
        rows.sort_by(|a, b| {
            let at = |row: &Value| {
                field(row, "detected_at")
                    .and_then(car_store::value::number)
                    .unwrap_or(0.0)
            };
            let id = |row: &Value| match field(row, "interruption_id") {
                Some(Value::Str(id)) => id.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            at(a).total_cmp(&at(b)).then_with(|| id(a).cmp(&id(b)))
        });
        Ok((rows, full))
    }
}
