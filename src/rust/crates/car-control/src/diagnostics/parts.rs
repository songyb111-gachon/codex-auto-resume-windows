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
        Ok(Self::public_settings(self.get_settings()?))
    }

    /// The settings with nothing of a person's in them: a setting that names somebody or something says only that it
    /// is set, and a list how many it names. A list of no shape known here says nothing.
    fn public_settings(mut settings: Map) -> Value {
        let count = |many: usize| Value::from(many as i64);
        settings
            .entry(Str::from("codex_exe"))
            .or_insert(Value::Null);
        for (name, value) in &mut settings {
            let shown = match name.as_str() {
                Some(homes::FIELD | homefind::DISMISSED) => match &*value {
                    Value::Array(items) => count(items.len()),
                    _ => Value::Null,
                },
                // A project's key is the same in every file, so two bundles could be joined by it: how many a list
                // names is said, and an empty list stays the empty text it is.
                Some(projects::ALWAYS | projects::NEVER) if pyval::truthy(value) => {
                    projects::parse_keys(value).map_or(Value::Null, |keys| count(keys.len()))
                }
                Some(name) if name == "codex_exe" || is_custom_text(name) => {
                    if pyval::truthy(value) {
                        Value::from("<set>")
                    } else {
                        Value::Null
                    }
                }
                _ => continue,
            };
            *value = shown;
        }
        Value::Object(settings)
    }

    pub(super) fn bundle_status(&self, redact: &Redactor) -> Value {
        let status = match self.get_status().map(Value::into_object) {
            Ok(Ok(status)) => status,
            Ok(Err(_)) => return Value::Null,
            Err(failure) => return only_error(told(&failure, redact)),
        };
        let mut out = Map::new();
        for name in [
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
                name,
                status.get(name).cloned().unwrap_or(Value::Null),
            );
        }
        // Not every status has these two, and one without them says so by leaving them out.
        for name in ["managed", "power_action"] {
            if let Some(found) = status.get(name) {
                put(&mut out, name, found.clone());
            }
        }
        Value::Object(out)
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
        if let Err(failure) = self.stored_parts(&mut state, redact) {
            put(&mut state, "records", Value::Array(Vec::new()));
            put(&mut state, "events", Value::Array(Vec::new()));
            put(
                &mut state,
                "state_error",
                Value::from(told(&failure, redact)),
            );
        }
        state
    }

    fn stored_parts(&self, state: &mut Map, redact: &Redactor) -> Res<()> {
        let store = self.open_current()?;
        // What the store says is said in the report, unlike in an answer.
        let unread = |error: car_store::Error| Failure::from(ControlError::plain(error.message()));
        put(
            state,
            "schema_version",
            Value::from(store.schema_version().map_err(unread)?),
        );
        let records = store
            .all_record_rows()
            .map_err(unread)?
            .iter()
            .map(|record| self.bundle_record(record, redact))
            .collect::<Res<_>>()?;
        put(state, "records", Value::Array(records));
        let mut events = store.events(None, None, 2000).map_err(unread)?;
        for event in &mut events {
            if let Some(owner) = event.get_mut("interruption_id")
                && pyval::truthy(owner)
            {
                *owner = Value::from(redact.alias(owner, "record"));
            }
        }
        put(
            state,
            "events",
            Value::Array(events.into_iter().map(Value::Object).collect()),
        );
        put(
            state,
            "statistics",
            Value::Object(store.statistics(0.0, None).map_err(unread)?),
        );
        Ok(())
    }

    pub(super) fn bundle_check(&self, redact: &Redactor) -> Value {
        self.host
            .checkup_for_bundle(&PathBuf::from(&self.paths.home), redact.key())
            .unwrap_or_else(|failed| only_error(failed.class))
    }

    pub(super) fn bundle_report(&self) -> Value {
        self.own_report_for_bundle().unwrap_or_else(only_error)
    }

    pub(super) fn bundle_extra(&self, redact: &Redactor) -> Option<Value> {
        let facts = Value::Object(Map::new());
        let asked = SurfaceFacts::new(Surface::Diagnostics, &facts);
        if let Answer::Is(added) = self.plug().surface_question(asked) {
            Some(redact.redacted(&added.into()))
        } else {
            None
        }
    }

    pub(super) fn bundle_logs(&self, redact: &Redactor) -> Value {
        Self::logs_from(Path::new(&self.paths.logs_dir), redact)
    }

    pub(super) fn logs_from(folder: &Path, redact: &Redactor) -> Value {
        let mut logs = Map::new();
        if redact.user.is_none() {
            // Without the name even a bare account in an exception could identify the person.
            return Value::Object(logs);
        }
        for name in LOGS {
            let path = folder.join(name);
            if path.is_file() {
                let lines = car_config::logbook::tail(&path, LOG_LINES)
                    .into_iter()
                    .map(|line| Value::from(redact.report_line(line)))
                    .collect();
                put(&mut logs, name, Value::Array(lines));
            }
        }
        Value::Object(logs)
    }
}

/// A part that could not be collected.
fn only_error(why: impl Into<Value>) -> Value {
    let mut out = Map::new();
    put(&mut out, "error", why.into());
    Value::Object(out)
}

/// A refusal's sentence, redacted before it is cut. Another failure has no words here.
fn told(failure: &Failure, redact: &Redactor) -> String {
    let said = match failure {
        Failure::Control(error) => scalar_text(&Value::Str(error.message.clone())),
        Failure::Other(_) => String::new(),
    };
    redact.report_text(&said).chars().take(200).collect()
}

#[test]
fn reports_hide_relative_folders_even_without_a_file_suffix() {
    let folder = std::env::temp_dir().join(format!("car-export-relative-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let log = folder.join("errors.log");
    std::fs::write(&log, "failed: Clients/Acme/private").unwrap();
    let redact = Redactor {
        key: vec![0; 16],
        user: Some("ExampleUser".into()),
    };
    let logs = Control::logs_from(&folder, &redact);
    std::fs::remove_file(log).unwrap();
    std::fs::remove_dir(folder).unwrap();
    let expected = car_machine::json::from_str(r#"{"errors.log":["failed: <path>"]}"#).unwrap();
    assert_eq!(logs, expected);
    let fields = car_machine::json::from_str(r#"{"Clients/Acme":["backup/private"]}"#).unwrap();
    assert_eq!(
        redact.redacted(&fields),
        car_machine::json::from_str(r#"{"<path>":["<path>"]}"#).unwrap()
    );
    // What Codex refused stays readable, and so does a count. A name among those words is a folder's again.
    for said in [
        "thread/queue/add refused (-32600)",
        "account/rateLimits/read: timed out",
        "try 3/5",
    ] {
        assert_eq!(redact.report_text(said), said);
    }
    for hidden in [
        "thread/Acme/add",
        "account/private",
        "turn/",
        "Thread/queue",
    ] {
        let shown = redact.report_text(hidden);
        assert_eq!(
            shown,
            if hidden == "turn/" { hidden } else { "<path>" },
            "{hidden}"
        );
    }
}

#[test]
fn logs_are_omitted_when_the_account_name_is_unknown() {
    let folder = std::env::temp_dir().join(format!("car-export-name-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let log = folder.join("errors.log");
    std::fs::write(&log, "account=ExampleUser").unwrap();
    let redact = Redactor {
        key: vec![0; 16],
        user: None,
    };
    let logs = Control::logs_from(&folder, &redact);
    std::fs::remove_file(log).unwrap();
    std::fs::remove_dir(folder).unwrap();
    assert_eq!(logs, Value::Object(Map::new()));
}

#[test]
fn hunt_project_rules_leave_only_counts_in_each_export() {
    let keys = ["a".repeat(64), "b".repeat(64)];
    let settings = Map::from([
        (
            Str::from(projects::ALWAYS),
            Value::from(projects::format_keys(&keys)),
        ),
        (Str::from(projects::NEVER), Value::from("")),
    ]);
    let Value::Object(public) = &Control::public_settings(settings) else {
        panic!()
    };
    assert_eq!(public[projects::ALWAYS], Value::from(2i64));
    assert_eq!(public[projects::NEVER], Value::from("")); // as v0.6.26 has it
}

#[test]
fn a_list_of_no_known_shape_is_not_counted_as_none() {
    let shown = |homes: Value| {
        let settings = Map::from([(Str::from(homes::FIELD), homes)]);
        match &Control::public_settings(settings) {
            Value::Object(public) => public[homes::FIELD].clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(shown(Value::Array(Vec::new())), Value::from(0i64));
    for odd in [
        Value::Null,
        Value::from("a home"),
        Value::Object(Map::new()),
    ] {
        assert_eq!(shown(odd), Value::Null);
    }
}
