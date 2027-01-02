use super::*;

/// A strictly validated edit in request order, ready to merge into the stored settings.
#[derive(Debug)]
pub struct SettingsPatch<'a> {
    // Policy compares the submitted spelling, even when storage uses a canonical value.
    pub(super) requested: &'a Map,
    pub(super) values: Map,
}

impl<'a> SettingsPatch<'a> {
    pub fn validate(os: &dyn Os, changes: &'a Value) -> Result<Self, SettingsError> {
        let Value::Object(changes) = changes else {
            return Err(SettingsError::refused("settings must be an object"));
        };
        let mut unknown: Vec<&Str> = changes
            .keys()
            .filter(|name| name.as_str().is_none_or(|n| field_named(n).is_none()))
            .collect();
        unknown.sort();
        unknown.dedup();
        if !unknown.is_empty() {
            let mut message: Vec<u8> = b"unknown setting: ".to_vec();
            for (index, name) in unknown.iter().enumerate() {
                if index > 0 {
                    message.extend_from_slice(b", ");
                }
                message.extend_from_slice(name.as_bytes());
            }
            return Err(SettingsError::Refused(
                Str::from_surrogatepass(message).expect("whole names"),
            ));
        }
        let mut patch = Self {
            requested: changes,
            values: Default::default(),
        };
        for (name, value) in changes {
            let field = field_named(name.as_str().unwrap_or_default()).expect("known names only");
            if !right_type(field, value) {
                return Err(refuse(field.name, value));
            }
            match json::to_string(value, &Options::wire()) {
                Ok(_) => {}
                Err(json::Error::NotFinite) => return Err(refuse(field.name, value)),
                Err(json::Error::TooDeep) => return Err(SettingsError::Raised("RecursionError")),
                Err(_) => {
                    return Err(SettingsError::refused(format!(
                        "invalid value for {}: it holds half of a character pair, which cannot be stored",
                        field.name
                    )));
                }
            }
            let coerced = coerce_field(os, field, value);
            let same = pyval::eq(&coerced, value)
                || (field.name == "codex_exe" && matches!(value, Value::Null))
                || own(field.name)
                    .and_then(|spec| ownvalues::canonical(Some(spec), value, &[]))
                    .is_some_and(|spelled| pyval::eq(&spelled, &coerced));
            if !same {
                return Err(refuse(field.name, value));
            }
            patch.values.insert(name.clone(), coerced);
        }
        Ok(patch)
    }

    /// Borrow the original entries that survived admission, in request order.
    pub fn requested(&self) -> impl Iterator<Item = (&Str, &Value)> {
        self.values.keys().map(|name| (name, &self.requested[name]))
    }

    /// Move out the validated values in their storage spelling.
    pub fn into_map(self) -> Map {
        self.values
    }

    /// Hold the stored version from the read through the atomic replacement.
    pub fn update(self, os: &dyn Os, path: &Path) -> Result<Settings, SettingsError> {
        let _ = path.parent().map(std::fs::create_dir_all);
        let _held = hold(path)?;
        let mut merged = Settings::kept(os, path)?;
        for (name, value) in self.values {
            merged.values.insert(name, value);
        }
        persist(
            os,
            path,
            &Value::Object(merged.into_map()),
            MAX_SETTINGS_BYTES,
        )
    }
}
