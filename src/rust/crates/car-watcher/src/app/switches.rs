//! Keep the database gates in step with saved settings and managed policy.
use super::*;
use car_machine::lax::Decode;

impl App {
    /// A settings change (including removal) during a long look must be
    /// applied before a launch. Only stat the file at the final consent.
    pub(super) fn stop_check(&self) -> Box<dyn Fn(bool) -> bool> {
        let stop = self.stop.clone();
        let events = self.events.clone();
        let file = self.paths.path(Which::SettingsFile).to_owned();
        let seen = self.settings_stamp.clone();
        Box::new(move |launching| {
            (launching
                && !car_policy::settings::stamp(&file).is_ok_and(|stamp| Some(stamp) == seen.get()))
                || events.stop_asked()
                || stop.as_ref().is_some_and(|s| s.wait(0.))
        })
    }

    /// `_observe_only(engine)`: Observe only written into the state as the settings file says it; a write that
    /// fails is recorded and changes nothing that is sent.
    pub(super) fn observe_only(&self, store: &Store) {
        let result = crate::fail::guarded(|| {
            let file = self.paths.path(Which::SettingsFile);
            let _lock = car_policy::settings::hold(file)
                .map_err(|_| Fault::new(FaultKind::Io, "settings busy"))?;
            let saved = car_policy::settings::read(&*self.os, file)
                .map_err(|_| Fault::new(FaultKind::Io, "settings unreadable"))?;
            let values = managed::clamp(&saved, &self.managed);
            store.set_observe_only(observes_only(&values))?;
            Ok(())
        });
        if let Err(failed) = result {
            self.record_failure("observe-only switch", &failed);
        }
    }

    /// `_managed_pause(engine)`: an administrator's DisableAutoResume written into the state as a Pause.
    pub(super) fn managed_pause(&mut self, store: &Store) {
        if !self.managed.disable_auto_resume {
            return;
        }
        let result = crate::fail::guarded(|| {
            if store.settings_facts()?.enabled {
                store.set_enabled(false, crate::clock::wall())?;
                self.info(
                    "auto-resume paused: an administrator's policy key says so (DisableAutoResume)",
                );
            }
            Ok(())
        });
        if let Err(failed) = result {
            self.record_failure("administrator's pause", &failed);
        }
    }
}

/// A switch of the settings in force that is exactly on or off. Anything else there is neither, as is no cell at all.
fn switch(key: keys::SettingKey<bool>, settings: &Map) -> Option<bool> {
    key.lookup(settings).and_then(bool::decode)
}

pub(super) fn observes_only(settings: &Map) -> bool {
    switch(keys::observe_only(), settings) == Some(true)
}

/// The person's own quiet hours, cell by cell as they were stored.
pub(super) fn quiet_hours(stored: &Map) -> [Option<&car_machine::json::Value>; 3] {
    [
        keys::quiet_hours_start().lookup(stored),
        keys::quiet_hours_end().lookup(stored),
        keys::quiet_hours_days().lookup(stored),
    ]
}

/// The sound of a notice that needs the person.
pub(super) fn sounds(settings: &Map) -> bool {
    switch(keys::needs_you_sound(), settings) == Some(true)
}

/// Only an icon turned off is not drawn: a cell that says nothing draws it.
pub(super) fn hides_icon(settings: &Map) -> bool {
    switch(keys::show_tray(), settings) == Some(false)
}

/// `codex_exe or self.settings.get("codex_exe")`: the watcher has no argument; a setting that is text and not empty.
pub(super) fn codex_exe_setting(settings: &Map) -> Option<String> {
    keys::codex_exe()
        .lookup(settings)
        .and_then(crate::join::text)
        .filter(|found| !found.is_empty())
        .map(str::to_owned)
}

pub(super) fn adapter(error: car_machine::domain::errors::AdapterError) -> Adapter {
    Adapter(error.0.to_owned())
}

impl App {
    /// `_read_settings()`: the stored settings, or None while the file is there and cannot be read (said once).
    pub(super) fn read_settings(&mut self) -> Option<Map> {
        match car_policy::settings::read_stamped(&*self.os, self.paths.path(Which::SettingsFile)) {
            Err(car_policy::settings::SettingsError::Unreadable { reason, .. }) => {
                if !self.settings_unread {
                    self.settings_unread = true;
                    self.info(&format!("the settings file could not be read ({reason}); the settings in force are kept, nothing is done on the defaults, and it is read again at the next tick"));
                }
                None
            }
            Err(_) => None,
            Ok((stored, stamp)) => {
                self.settings_stamp.set(Some(stamp));
                if self.settings_unread {
                    self.settings_unread = false;
                    self.info("the settings file was read again");
                }
                Some(stored)
            }
        }
    }
}
