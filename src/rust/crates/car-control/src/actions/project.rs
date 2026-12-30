use super::*;
use car_policy::classify::projects;
use car_policy::settings::homes;

impl Control {
    /// Always, or Never, for the project one exact task's conversation is filed under.
    pub fn set_project_rule(
        &self,
        id: &Value,
        thread: &Value,
        always: bool,
        source: Option<&car_codex::source::LocalSource>,
        actor: &str,
    ) -> Res<Value> {
        let key = interruption_id(id)?;
        let thread = thread_id(thread)?;
        let found = {
            let store = self.open_current()?;
            bound_record(&store, &key, &thread)?
        };
        let values = self.stored_settings()?;
        let others = crate::records::other_homes(self, values.get(homes::FIELD));
        let mut readers: Vec<(Str, Option<car_codex::source::LocalSource>)> = Vec::new();
        let mut seen: Vec<((String, String), Option<String>)> = Vec::new();
        let mut project_of = |record: &Record| -> Option<String> {
            let home_key = home_text(record).to_owned();
            let thread_of = thread_text(record).to_owned();
            let home = crate::records::home_of(&others, record).map(|home| &home.path);
            let mark = (home_key, thread_of.clone());
            if let Some((_, found)) = seen.iter().find(|(each, _)| *each == mark) {
                return found.clone();
            }
            let mut reader = source;
            if let (Some(path), Some(base)) = (home, source) {
                let at = match readers.iter().position(|(each, _)| each == path) {
                    Some(at) => at,
                    None => {
                        let made = path.as_str().and_then(|text| base.elsewhere(text).ok());
                        readers.push((path.clone(), made));
                        readers.len() - 1
                    }
                };
                reader = readers[at].1.as_ref();
            }
            // A project that cannot be read is no project's: it is refused below, and never held.
            let found = reader.and_then(|reader| reader.project_key(&thread_of).ok().flatten());
            seen.push((mark, found.clone()));
            found
        };
        let Some(project) = project_of(&found) else {
            return refuse(
                "the project of that conversation cannot be read",
                "project_unreadable",
            );
        };
        let project_value = Value::from(project.as_str());
        let saved =
            self.edit_settings(
                |stored| match projects::rule(stored, &project_value, always) {
                    Ok(changes) => Ok(changes),
                    Err(class) if FaultKind::from_class(class) == Some(FaultKind::InvalidValue) => {
                        refuse(
                            format!("at most {} projects can be listed", projects::MAX_KEYS),
                            "too_many_projects",
                        )
                    }
                    Err(class) => Err(class.into()),
                },
            )?;
        let saved = Value::Object(saved);
        let allowed = projects::allows(&saved, &project_value);
        let mut held = Value::from(0);
        if !allowed {
            let store = self.open_current()?;
            let mut keys: Vec<String> = Vec::new();
            for each in store.pending_records().map_err(from_store)? {
                if !each.as_ref().held()
                    && in_state(each.as_ref(), RecordState::is_waiting)
                    && project_of(&each).as_deref() == Some(project.as_str())
                {
                    keys.push(id_text(&each).to_owned());
                }
            }
            let hold = projects::hold_for(&saved, &project_value).unwrap_or("notify_only");
            held = Value::from(
                store
                    .hold_waiting(&keys, hold, self.host.now(), actor)
                    .map_err(from_store)?,
            );
        }
        Ok(object(vec![
            ("thread_id", Value::from(thread.as_str())),
            ("always", Value::Bool(always)),
            (
                "project_policy",
                pyval::get(&saved, "project_policy").cloned()?,
            ),
            ("allowed", Value::Bool(allowed)),
            ("held", held),
        ]))
    }
}
