//! Optional window data. These entries never enter any recovery list.
use crate::{Control, error::Res, look, records::other_homes, status::stored_self_check};
use car_codex::LocalSource;
use car_machine::hash::{hex, sha256};
use car_machine::json::Value;
use car_machine::pyval::text;
use car_policy::settings::homes;
use car_store::value::{Row, get as field, text_of};

/// The note needs neither the conversation id nor a name. Scope the
/// lookup to its home even when a conversation was copied.
pub fn stop_key(home: &str, thread: &str) -> String {
    hex(&sha256(format!("{home}|{thread}").as_bytes())[..16])
}

fn stops(control: &Control, status: &Value) -> Option<Row> {
    let Value::Object(status) = status else {
        return None;
    };
    let Value::Object(watcher) = field(status, "watcher") else {
        return None;
    };
    if field(watcher, "ticking") != &true.into() {
        return None;
    }
    let mut note = stored_self_check(control)?.into_object().ok()?;
    if text_of(&note, "format") != Some(car_machine::vocab_gen::domain_public::SELF_CHECK_FORMAT)
        || !matches!(field(watcher, "started_at"), Value::Float(_))
        || field(&note, "started_at") != field(watcher, "started_at")
    {
        return None;
    }
    note.shift_remove("disabled_stops")?.into_object().ok()
}

impl Control {
    pub(crate) fn disabled_conversations(
        &self,
        pending: &[Value],
        base: Option<&LocalSource>,
        status: &Value,
    ) -> Res<Vec<Value>> {
        let mut ids = look::disabled(&self.open_current()?)?;
        for value in pending {
            if let Value::Object(row) = value
                && let Some(id) = text_of(row, "thread_id")
            {
                ids.remove(id);
            }
        }
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let stops = stops(self, status).unwrap_or_default();
        let settings = self.get_settings();
        let others = other_homes(self, settings.as_ref().ok().map(|s| field(s, homes::FIELD)));
        let names =
            |source: &LocalSource| source.conversation_labels(ids.iter().map(String::as_str));
        let mut readers = vec![("", Value::Null, base.map(names).unwrap_or_default())];
        for home in &others {
            let source = base.and_then(|b| b.elsewhere(home.path.as_str()?).ok());
            readers.push((
                &home.key,
                home.alias.clone(),
                source.as_ref().map(names).unwrap_or_default(),
            ));
        }
        let mut rows = Vec::new();
        for id in &ids {
            let mut chosen = None;
            let mut unknown = settings.is_err();
            let mut newest = 0.;
            for (key, alias, labels) in &readers {
                let mut row = match labels.get(id.as_str()) {
                    Some(None) => continue,
                    None => {
                        unknown = true;
                        Row::new()
                    }
                    Some(Some(labels)) => labels.to_map(),
                };
                row.insert("home".into(), alias.clone());
                if let Value::Array(pair) = field(&stops, &stop_key(key, id))
                    && let [kind, Value::Float(at)] = pair.as_slice()
                    && at.is_finite()
                    && *at > newest
                    && text(kind)
                        .and_then(car_machine::vocab_gen::domain_vocabulary::FailureCategory::parse)
                        .is_some()
                {
                    newest = *at;
                    row.insert("category".into(), kind.clone());
                    row.insert("completed_at".into(), (*at).into());
                    chosen = Some(row);
                } else if chosen.is_none() && labels.contains_key(id.as_str()) {
                    chosen = Some(row)
                }
            }
            if chosen.is_none() && !unknown {
                continue;
            }
            let mut row = chosen.unwrap_or_default();
            row.insert("thread_id".into(), id.as_str().into());
            rows.push(row.into());
        }
        Ok(rows)
    }
}
