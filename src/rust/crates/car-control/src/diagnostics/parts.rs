//! Owned parts in collection order. No probe holds the state while a later one runs.
use super::*;

impl Control {
    pub(super) fn bundle_header(&self) -> Map {
        let now = self.host.now();
        let mut bundle = Map::new();
        put(&mut bundle, "format", Value::from(FORMAT));
        put(&mut bundle, "created_at", Value::Float(now));
        put(&mut bundle, "note", Value::from(NOTE));
        let mut product = Map::new();
        put(&mut product, "version", Value::from(self.host.version()));
        put(&mut bundle, "product", Value::Object(product));
        put(&mut bundle, "system", self.host.system());
        bundle
    }

    pub(super) fn bundle_settings(&self) -> Res<Value> {
        let settings = self.get_settings()?;
        Ok(Self::public_settings(settings))
    }

    fn public_settings(mut settings: Map) -> Value {
        let set = |value: Option<&Value>| {
            if value.is_some_and(pyval::truthy) {
                Value::from("<set>")
            } else {
                Value::Null
            }
        };
        let exe = set(settings.get("codex_exe"));
        settings.insert(Str::from("codex_exe"), exe);
        for field in [
            homes::FIELD,
            homefind::DISMISSED,
            "project_keys_always",
            "project_keys_never",
        ] {
            if let Some(named) = settings.get(field) {
                if field.starts_with("project_keys_")
                    && matches!(named, Value::Array(keys) if keys.is_empty())
                {
                    continue;
                }
                let count = match named {
                    Value::Array(items) => Value::from(items.len() as i64),
                    _ => Value::Null,
                };
                settings.insert(Str::from(field), count);
            }
        }
        let names: Vec<Str> = settings.keys().cloned().collect();
        for name in names {
            if name.as_str().is_some_and(is_custom_text) {
                let value = set(settings.get(&name));
                settings.insert(name, value);
            }
        }
        Value::Object(settings)
    }

    pub(super) fn bundle_status(&self, redact: &Redactor) -> Value {
        match self.get_status() {
            Ok(Value::Object(status)) => {
                let mut out = Map::new();
                for key in [
                    "enabled",
                    "watcher",
                    "upgrade_pending",
                    "startup_enabled",
                    "pending",
                    "states",
                    "codes",
                ] {
                    put(
                        &mut out,
                        key,
                        status.get(key).cloned().unwrap_or(Value::Null),
                    );
                }
                if let Some(Value::Object(managed)) = status.get("managed") {
                    put(
                        &mut out,
                        "managed",
                        Value::Array(managed.keys().map(|key| Value::Str(key.clone())).collect()),
                    );
                } else if let Some(Value::Array(managed)) = status.get("managed") {
                    put(&mut out, "managed", Value::Array(managed.clone()));
                }
                if let Some(power) = status.get("power_action") {
                    put(&mut out, "power_action", power.clone());
                }
                Value::Object(out)
            }
            Ok(_) => Value::Null,
            Err(failure) => {
                let mut out = Map::new();
                put(
                    &mut out,
                    "error",
                    Value::from(first(&redact.text(&said(&failure)), 200)),
                );
                Value::Object(out)
            }
        }
    }

    pub(super) fn bundle_words(&self) -> Value {
        let count = crate::oncewords::OnceWords::of(&self.paths.once_words_file, &*self.host)
            .count()
            .map_or(Value::Null, |count| Value::from(count as i64));
        let mut once = Map::new();
        put(&mut once, "count", count);
        Value::Object(once)
    }

    // A late failure keeps a known schema_version but replaces both arrays in place.
    pub(super) fn bundle_state(&self, redact: &Redactor) -> Map {
        let mut state = Map::new();
        let stored = (|| -> Result<(), Failure> {
            let store = match self.open(false)? {
                State::Current(store) => store,
                State::Legacy(_) => {
                    return refuse(car_store::open::UPGRADE_PENDING, "upgrade_pending");
                }
            };
            let store_failure = |error: car_store::Error| {
                Failure::Control(ControlError::new(error.message(), "store"))
            };
            put(
                &mut state,
                "schema_version",
                Value::from(store.schema_version().map_err(store_failure)?),
            );
            let mut records = Vec::new();
            for row in store.all_records().map_err(store_failure)? {
                records.push(self.bundle_record(&row, redact)?);
            }
            put(&mut state, "records", Value::Array(records));
            let mut events = Vec::new();
            for event in store.events(None, None, 2000).map_err(store_failure)? {
                let mut event = event;
                if event.get("interruption_id").is_some_and(pyval::truthy) {
                    let alias = redact.alias(get(&event, "interruption_id"), "record");
                    event.insert(Str::from("interruption_id"), Value::from(alias));
                }
                events.push(Value::Object(event));
            }
            put(&mut state, "events", Value::Array(events));
            put(
                &mut state,
                "statistics",
                Value::Object(store.statistics(0.0, None).map_err(store_failure)?),
            );
            Ok(())
        })();
        if let Err(failure) = stored {
            put(&mut state, "records", Value::Array(Vec::new()));
            put(&mut state, "events", Value::Array(Vec::new()));
            put(
                &mut state,
                "state_error",
                Value::from(first(&redact.text(&said(&failure)), 200)),
            );
        }
        state
    }

    pub(super) fn bundle_check(&self, redact: &Redactor) -> Value {
        match self
            .host
            .checkup_for_bundle(&PathBuf::from(&self.paths.home), redact.key())
        {
            Ok(found) => found,
            Err(raised) => {
                let mut out = Map::new();
                put(&mut out, "error", Value::from(raised.class));
                Value::Object(out)
            }
        }
    }

    pub(super) fn bundle_report(&self) -> Value {
        match self.own_report_for_bundle() {
            Ok(found) => found,
            Err(class) => {
                let mut out = Map::new();
                put(&mut out, "error", Value::from(class));
                Value::Object(out)
            }
        }
    }

    pub(super) fn bundle_extra(&self, redact: &Redactor) -> Option<Value> {
        if let Answer::Is(added) = self
            .plug()
            .surface(Surface::Diagnostics, &Value::Object(Map::new()))
        {
            Some(redact.redacted(&added))
        } else {
            None
        }
    }

    pub(super) fn bundle_logs(&self, redact: &Redactor) -> Value {
        let mut logs = Map::new();
        let folder = PathBuf::from(&self.paths.logs_dir);
        for name in LOGS {
            let path = folder.join(name);
            if path.is_file() {
                let lines = car_config::logbook::tail(&path, LOG_LINES)
                    .iter()
                    .map(|line| Value::from(redact.text(line)))
                    .collect();
                put(&mut logs, name, Value::Array(lines));
            }
        }
        Value::Object(logs)
    }
}

#[test]
fn hunt_project_rules_leave_only_counts_in_each_export() {
    let fields = ["project_keys_always", "project_keys_never"];
    for _ in 0..2 {
        let settings = Map::from(fields.map(|name| {
            (
                Str::from(name),
                Value::Array(vec![Value::from("a".repeat(64))]),
            )
        }));
        let Value::Object(public) = Control::public_settings(settings) else {
            panic!()
        };
        for name in fields {
            assert_eq!(public[name], Value::from(1i64));
        }
    }
}
