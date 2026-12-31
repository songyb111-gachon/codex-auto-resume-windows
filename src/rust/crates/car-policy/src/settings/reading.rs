use super::*;

/// `read(path)`: the settings, or Unreadable for a file that is there and cannot be read now, holds no JSON, or is
/// too large. Only a missing file gives the defaults.
pub fn read(os: &dyn Os, path: &Path) -> Result<Map, SettingsError> {
    Settings::from_file(os, path).map(Settings::into_map)
}

/// The identity compared at a tick: its time, its length and Windows' own change time. None records a missing file,
/// never a failed lookup.
pub type Stamp = Option<(std::time::SystemTime, u64, Option<i64>)>;

fn unavailable(error: std::io::Error) -> SettingsError {
    SettingsError::Unreadable {
        reason: FileFault::of(&error).class().to_owned(),
        transient: true,
    }
}

fn version(meta: &std::fs::Metadata, changed: Option<i64>) -> Result<Stamp, SettingsError> {
    if !meta.is_file() {
        return Err(unavailable(std::io::ErrorKind::PermissionDenied.into()));
    }
    let written = meta.modified().map_err(unavailable)?;
    Ok(Some((written, meta.len(), changed)))
}

/// Inspect the name without following a link. Only a missing name is absence, even if
/// some other Windows errors also map to Python's FileNotFoundError.
pub fn stamp(os: &dyn Os, path: &Path) -> Result<Stamp, SettingsError> {
    // One handle for all three, as `symlink_metadata` opens one. A file that refuses it is asked that way still.
    let mut changed = None;
    let looked = match car_machine::files::inspect(path) {
        Ok(file) => {
            changed = os.changed(&file);
            file.metadata()
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(error),
        Err(_) => std::fs::symlink_metadata(path),
    };
    match looked {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unavailable(error)),
        // A link is never followed. One that leads nowhere holds nobody's settings: there is no file, as in v0.6.26, and
        // a save takes its place; one that leads somewhere may hold a person's choice this cannot read.
        Ok(meta) if meta.file_type().is_symlink() => match std::fs::metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            _ => Err(unavailable(std::io::ErrorKind::PermissionDenied.into())),
        },
        Ok(meta) => version(&meta, changed),
    }
}

/// Keep the stamp and bytes of one open file together, including at startup.
pub fn read_stamped(os: &dyn Os, path: &Path) -> Result<(Map, Stamp), SettingsError> {
    Settings::read_stamped(os, path).map(|(values, stamp)| (values.into_map(), stamp))
}

/// Power requires a readable list before ordinary field coercion can replace it with defaults.
pub fn read_for_power(os: &dyn Os, path: &Path) -> Result<Map, SettingsError> {
    Settings::read_for_power(os, path).map(Settings::into_map)
}

impl Settings {
    /// Only an absent file supplies defaults.
    pub fn from_file(os: &dyn Os, path: &Path) -> Result<Self, SettingsError> {
        Self::read_stamped(os, path).map(|(settings, _)| settings)
    }

    pub fn read_stamped(os: &dyn Os, path: &Path) -> Result<(Self, Stamp), SettingsError> {
        read_open(os, path, false, |p| car_machine::files::open(p))
    }

    /// Display may fall back to defaults for an unreadable file.
    pub fn load(os: &dyn Os, path: &Path) -> Result<Self, SettingsError> {
        match Self::from_file(os, path) {
            Err(SettingsError::Unreadable { .. }) => Ok(Self { values: defaults() }),
            other => other,
        }
    }

    pub fn kept(os: &dyn Os, path: &Path) -> Result<Self, SettingsError> {
        read_open(os, path, true, |p| car_machine::files::open(p)).map(|(settings, _)| settings)
    }

    pub fn read_for_power(os: &dyn Os, path: &Path) -> Result<Self, SettingsError> {
        read_checked(os, path, true, true, |p| car_machine::files::open(p))
            .map(|(settings, _)| settings)
    }
}

pub(super) fn read_open(
    os: &dyn Os,
    path: &Path,
    editing: bool,
    open: impl FnOnce(&Path) -> std::io::Result<std::fs::File>,
) -> Result<(Settings, Stamp), SettingsError> {
    read_checked(os, path, editing, false, open)
}

fn read_checked(
    os: &dyn Os,
    path: &Path,
    editing: bool,
    power: bool,
    open: impl FnOnce(&Path) -> std::io::Result<std::fs::File>,
) -> Result<(Settings, Stamp), SettingsError> {
    if stamp(os, path)?.is_none() {
        return Ok((Settings { values: defaults() }, None));
    }
    if os.is_symlink(path) {
        return Err(unavailable(std::io::ErrorKind::PermissionDenied.into()));
    }
    // A failure after a successful lookup (even a disappearance) is retried next tick.
    let file = open(path).map_err(unavailable)?;
    let meta = file.metadata().map_err(unavailable)?;
    let stamp = version(&meta, os.changed(&file))?;
    let bytes = bounded_bytes(file, meta.len())?;
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Err(SettingsError::Unreadable {
            reason: "UnicodeDecodeError".into(),
            transient: false,
        });
    };
    let raw = match car_machine::compat::loads(text) {
        Ok(raw) => raw,
        Err(car_machine::compat::LoadsError::Value) => {
            return Err(SettingsError::Unreadable {
                reason: "JSONDecodeError".into(),
                transient: false,
            });
        }
        Err(car_machine::compat::LoadsError::IntTooLong) => {
            return Err(SettingsError::Unreadable {
                reason: "ValueError".into(),
                transient: false,
            });
        }
        // F4 (AUDIT-v0628): a file nested past the JSON depth is an unreadable file, as any other damaged one - where
        // v0.6.26 let a RecursionError out of `read`, so `load` raised and the watcher could not start on it.
        Err(car_machine::compat::LoadsError::Recursion) => {
            return Err(SettingsError::Unreadable {
                reason: "RecursionError".into(),
                transient: false,
            });
        }
    };
    if power
        && !matches!(&raw, Value::Object(map) if map.get(homes::FIELD).is_none_or(|v| homes::well_formed(os,v)))
    {
        return Err(unavailable(std::io::ErrorKind::InvalidData.into()));
    }
    let damaged = || SettingsError::Unreadable {
        reason: "ValueError".into(),
        transient: false,
    };
    let Value::Object(settings) = &raw else {
        return Err(damaged());
    };
    if let Some(Value::Int(version)) = settings.get("config_version") {
        let ours = version.as_i64();
        if editing
            && !version.to_string().starts_with('-')
            && ours.is_none_or(|n| n > CONFIG_VERSION)
        {
            return Err(SettingsError::refused(
                "the settings file is from a newer version".to_owned(),
            ));
        }
        if ours.is_none() {
            return Err(damaged());
        }
    }
    let values = Settings::read(os, &Value::Object(migrate(&raw)));
    Ok((values, stamp))
}

fn bounded_bytes(reader: impl std::io::Read, size: u64) -> Result<Vec<u8>, SettingsError> {
    use std::io::Read;
    let too_large = || SettingsError::Unreadable {
        reason: "too_large".into(),
        transient: false,
    };
    if size > MAX_SETTINGS_BYTES {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    reader
        .take(MAX_SETTINGS_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unavailable)?;
    if bytes.len() as u64 > MAX_SETTINGS_BYTES {
        return Err(too_large());
    }
    Ok(bytes)
}

#[cfg(test)]
mod read_tests {
    use super::*;

    struct Plain;
    impl Os for Plain {
        fn is_symlink(&self, _: &Path) -> bool {
            false
        }
        fn is_junction(&self, _: &Path) -> bool {
            false
        }
        fn normcase(&self, text: &[u16]) -> Vec<u16> {
            text.to_vec()
        }
        fn abspath(&self, text: &[u16]) -> Vec<u16> {
            text.to_vec()
        }
        fn resolve(&self, text: &[u16]) -> Result<Vec<u16>, &'static str> {
            Ok(text.to_vec())
        }
    }

    #[test]
    fn the_stamp_is_the_opened_versions_even_when_the_name_now_points_elsewhere() {
        let root =
            std::env::temp_dir().join(format!("car-v0629-fixr4-version-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("settings.json");
        let old = root.join("original");
        std::fs::write(&path, br#"{"recover_timeout":true}"#).unwrap();
        let before = std::fs::metadata(&path).unwrap();
        let (values, stamp) = read_open(&Plain, &path, false, |path| {
            let opened = std::fs::File::open(path)?;
            std::fs::rename(path, &old)?;
            std::fs::write(path, br#"{"recover_timeout":false}"#)?;
            Ok(opened)
        })
        .unwrap();
        let next = read_stamped(&Plain, &path).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(
            values.as_map().get("recover_timeout"),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            stamp,
            Some((before.modified().unwrap(), before.len(), None))
        );
        assert_ne!(stamp, next.1);
        assert_eq!(next.0.get("recover_timeout"), Some(&Value::Bool(false)));
    }

    #[test]
    fn growth_after_the_handle_check_stops_at_the_first_byte_over() {
        use std::io::Read;
        let mut growing = std::io::repeat(b' ').take(MAX_SETTINGS_BYTES + 100);
        assert!(
            matches!(bounded_bytes(&mut growing, 2), Err(SettingsError::Unreadable {reason, transient:false}) if reason=="too_large")
        );
        assert_eq!(growing.limit(), 99);
    }

    #[test]
    fn a_larger_replacement_is_refused_on_the_handle() {
        let path =
            std::env::temp_dir().join(format!("car-v0629-fixr4-read-{}.json", std::process::id()));
        std::fs::write(&path, "{}").unwrap();
        let answer = read_open(&Plain, &path, false, |path| {
            let mut data = br#"{"observe_only":false}"#.to_vec();
            data.resize(MAX_SETTINGS_BYTES as usize + 1, b' ');
            std::fs::write(path, data)?;
            car_machine::files::open(path)
        });
        std::fs::remove_file(&path).unwrap();
        assert!(
            matches!(answer, Err(SettingsError::Unreadable {ref reason, transient:false}) if reason=="too_large")
        );
    }
}
