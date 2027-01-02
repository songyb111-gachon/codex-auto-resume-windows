//! The control layer itself, bound to one runtime home; the one door to the state; the settings as this layer offers
//! them.
//!
//! `Control` is cheap to construct and opens the store per call. Everything outside the process - the clock,
//! Windows, the policy keys, the Codex home - comes in through [`Host`](crate::host::Host), and the edition's plug
//! is the one the binary was built with (`Guarded::null()` in the standard edition). The plug is shared: a `Control`
//! holds an `Arc` of the one the watcher, its icon and its cards hold, and sees what that plug keeps.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use car_config::{Paths, Which};
use car_machine::json::{Map, Str, Value};
use car_machine::pyval;
use car_policy::plug::Guarded;
use car_policy::settings::managed::{self, Managed};
use car_policy::settings::{self, SettingsError, homes, notice_kinds, schema};
use car_store::LegacyStore;
use car_store::Store;
use car_store::errors::{Error as StoreError, Kind};
use car_store::open::{OpenState, Opened, UPGRADE_PENDING, open_state};

use crate::error::{ControlError, Failure, Res, refuse};
use crate::host::Host;

pub const NEWER_STATE: &str = "The recovery state was written by a newer version of Codex Auto Resume. Update this installation; do not delete the state.";

/// Every call a front end makes, over one installation.
pub struct Control {
    pub paths: Paths,
    pub host: Arc<dyn Host>,
    plug: Arc<Guarded>,
    /// The failure-seen file's identity as last read, and what it said.
    pub(crate) seen: std::cell::RefCell<Option<crate::seen::Remembered>>,
    /// Where this process started, on both clocks.
    pub(crate) baseline: std::cell::Cell<Option<crate::seen::Baseline>>,
    /// The heartbeat as last read, on the clock that never goes back.
    pub(crate) beat: std::cell::Cell<Option<crate::status::Beat>>,
}

/// What a state open gives, and the legacy marker the callers branch on.
pub enum State {
    Current(Store),
    Legacy(LegacyStore),
}

impl Control {
    pub fn new(paths: Paths, host: Arc<dyn Host>, plug: Arc<Guarded>) -> Control {
        Control {
            paths,
            host,
            plug,
            seen: std::cell::RefCell::new(None),
            baseline: std::cell::Cell::new(None),
            beat: std::cell::Cell::new(None),
        }
    }

    /// The edition's plug as core holds one.
    pub fn plug(&self) -> &Guarded {
        &self.plug
    }

    pub fn state_dir(&self) -> PathBuf {
        self.paths.path(Which::StateDir).to_path_buf()
    }

    /// The state as every per-call opener opens it; a store that will not open becomes a
    /// refusal a front end can show.
    pub fn open(&self, legacy_ok: bool) -> Res<State> {
        let host = Arc::clone(&self.host);
        let superseded = move || host.superseded();
        // A failed upgrade is the state being unavailable, whatever the store called it.
        let upgrade_failed = |error: StoreError| StoreError::store(error.message());
        let options = OpenState {
            legacy: "if_reducing",
            reducing: legacy_ok,
            check: false,
            upgrade_failed: Some(&upgrade_failed),
            hold_while_installing: true,
            superseded: Some(&superseded),
            clock: self.host.store_clock(),
        };
        match open_state(&self.state_dir(), &*self.host, &options) {
            Ok(Opened::Store(store)) => Ok(State::Current(store)),
            Ok(Opened::Legacy(store)) => Ok(State::Legacy(store)),
            Err(error) => Err(unopened(error)),
        }
    }

    /// The state opened for a switch. While an older watcher owns an older state only turning off is let through: an
    /// installation's own hold, with no watcher left, still switches both ways, as its setup does.
    pub fn open_switch(&self, on: bool) -> Res<State> {
        let state = self.open(true)?;
        if on && matches!(state, State::Legacy(_)) && self.watcher_running() != Some(false) {
            return Err(upgrade_pending());
        }
        Ok(state)
    }

    /// The state for what only a current store answers: an older watcher's store is the pending upgrade.
    pub fn open_current(&self) -> Res<Store> {
        match self.open(false)? {
            State::Current(store) => Ok(store),
            State::Legacy(_) => Err(upgrade_pending()),
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.paths.path(Which::SettingsFile).to_path_buf()
    }

    /// The policy keys in force now.
    pub fn managed(&self) -> Managed {
        self.host.managed()
    }

    /// The stored settings as an administrator's policy keys leave them.
    pub fn get_settings(&self) -> Res<Map> {
        let os = self.host.os();
        let loaded = settings::load(&*os, &self.settings_path()).map_err(unread)?;
        Ok(managed::clamp(&loaded, &self.managed()))
    }

    /// An editor needs a real read, including when observing a changed file.
    pub(crate) fn editor_settings(&self) -> Res<Map> {
        let loaded = settings::read(&*self.host.os(), &self.settings_path()).map_err(unread)?;
        Ok(managed::clamp(&loaded, &self.managed()))
    }

    /// The stored settings an edit builds a whole list or table on, as a save keeps them.
    pub fn stored_settings(&self) -> Res<Map> {
        let os = self.host.os();
        match settings::kept(&*os, &self.settings_path()) {
            Ok(kept) => Ok(managed::clamp(&kept, &self.managed())),
            Err(error) => Err(refused(error)),
        }
    }

    /// The settings held for an edit made from what is stored: a list or a table with one entry changed.
    pub(crate) fn hold_settings(&self) -> Res<settings::Held> {
        self.paths
            .ensure_state()
            .map_err(|error| ControlError::plain(error.message()))?;
        let path = self.settings_path();
        if !car_machine::files::ordinary(&path, false)
            || !car_machine::files::ordinary(&path.with_extension("json.lock"), false)
        {
            return busy();
        }
        settings::hold(&path).map_err(|error| ControlError::plain(error.message()).into())
    }

    /// An edit made from what is stored, `changes` of it saved, with the settings held from the one to the other.
    pub(crate) fn edit_settings(&self, changes: impl FnOnce(&Value) -> Res<Value>) -> Res<Map> {
        let _whole = self.hold_settings()?;
        let stored = Value::Object(self.stored_settings()?);
        self.update_settings(&changes(&stored)?)
    }

    /// The settings with `changes` saved.
    pub fn update_settings(&self, changes: &Value) -> Res<Map> {
        let held = self.managed();
        let os = self.host.os();
        let path = self.settings_path();
        let mut changes = changes.clone();
        // What is refused or merged below follows from the file as it is, up to the save, and Observe only is
        // in the state as it is in the file before another edit is let in.
        let _whole = self.hold_settings()?;
        if held.active() {
            // Checked as ever first, so a wrong value is refused in the validator's own words; then a setting a
            // key decides keeps what the key says (managed.admit).
            settings::validate_update(&*os, &changes).map_err(refused)?;
            let effective = managed::clamp(&settings::kept(&*os, &path).map_err(refused)?, &held);
            if let Value::Object(asked) = &changes {
                let (kept, refusal) = managed::admit(asked, &effective, &held);
                if let Some(name) = refusal {
                    let mut text = name.as_bytes().to_vec();
                    text.extend_from_slice(b" is set by your administrator");
                    return refuse(
                        Str::from_surrogatepass(text).unwrap_or_default(),
                        "managed_by_policy",
                    );
                }
                changes = Value::Object(kept);
            }
        }
        self.strict_homes(&changes).map_err(refused)?;
        let changes = self.keep_unlisted_kinds(changes).map_err(refused)?;
        let said = if asked(&changes, homes::FIELD).is_some() {
            match crate::aside::HomesListed::before(&path) {
                Ok(Some(said)) => Some((said, self.still_lost(&changes)?)),
                Ok(None) => None,
                Err(_) => return busy(),
            }
        } else {
            None
        };
        let taken_out = self.taken_out(&changes)?;
        // A watcher can be between reloads. Close its final send gate before publishing Observe only.
        // When lifting the block the order stays reversed: first save the file, then open the gate.
        let blocking =
            held.force_observe_only || asked(&changes, "observe_only") == Some(&Value::Bool(true));
        let first = if blocking {
            settings::validate_update(&*os, &changes).map_err(refused)?;
            settings::kept(&*os, &path).map_err(refused)?;
            let store = self.open_current()?;
            store
                .set_observe_only(true)
                .map_err(from_store)?
                .then_some(store)
        } else {
            None
        };
        let save = || settings::update(&*os, &path, &changes);
        let saved = match taken_out {
            None => Ok((save(), true)),
            Some((store, folders)) => store
                .taking_out(&folders, save, Result::is_ok)
                .or_else(|_| busy()),
        };
        let saved = saved.and_then(|(saved, marked)| Ok((saved.map_err(refused)?, marked)));
        let (saved, marked) = saved.inspect_err(|_| {
            if let Some(store) = first {
                let _ = store.set_observe_only(false);
            }
        })?;
        let stays = !marked || said.is_some_and(|(said, missing)| !said.over(missing));
        let saved = managed::clamp(&saved, &held);
        let named = asked(&changes, "observe_only").is_some();
        if named && !blocking {
            self.observe_only(&saved)?;
        }
        if stays {
            return busy();
        }
        Ok(saved)
    }

    // Only the first list after a loss needs to discover the missing homes. A recovered
    // home deliberately taken out later must never rejoin the missing set.
    fn still_lost(&self, changes: &Value) -> Res<Vec<String>> {
        let Some(entries @ Value::Array(_)) = asked(changes, homes::FIELD) else {
            return busy();
        };
        // Explicitly cancelling the last recovery for a missing home resolves it too.
        let prior = crate::aside::unresolved_homes(&self.state_dir());
        let mut missing = pending_homes(&self.open_current()?)?;
        missing.retain(|key| prior.as_ref().is_none_or(|known| known.contains(key)));
        for home in crate::records::other_homes(self, Some(entries)) {
            missing.remove(&home.key);
        }
        Ok(missing.into_iter().collect())
    }

    /// The homes this change takes out of the list that something is still pending for, and the state to mark that in.
    /// The watcher may next look when they are listed again.
    fn taken_out(&self, changes: &Value) -> Res<Option<TakenOut>> {
        let Some(entries) = asked(changes, homes::FIELD) else {
            return Ok(None);
        };
        let stored = Value::Object(self.stored_settings()?);
        let left = crate::records::other_homes(self, Some(entries));
        let mut gone: BTreeMap<String, String> =
            crate::records::other_homes(self, asked(&stored, homes::FIELD))
                .into_iter()
                .filter(|home| left.iter().all(|each| each.key != home.key))
                .filter_map(|home| Some((home.key, home.path.as_str()?.to_owned())))
                .collect();
        if gone.is_empty() {
            return Ok(None);
        }
        let store = self.open_current()?;
        let pending = pending_homes(&store)?;
        if pending.is_empty() {
            return Ok(None);
        }
        // A folder that is away has another key than when it is there: the watcher noted that one with its path.
        let os = self.host.os();
        let written = |path: &str| homes::as_written(&*os, &path.into());
        let Ok(known) = store.watched_folders() else {
            return busy();
        };
        let away: Vec<_> = known
            .into_iter()
            .map(|(key, path, _)| (key, path))
            .filter(|(_, path)| gone.values().any(|each| written(each) == written(path)))
            .collect();
        gone.extend(away);
        gone.retain(|key, _| pending.contains(key));
        Ok((!gone.is_empty()).then(|| (store, gone.into_iter().collect())))
    }

    /// Whether one setting would take `value`, and as what.
    pub fn check_setting(&self, name: &Value, value: &Value) -> Res<Value> {
        let Value::Str(text) = name else {
            return refuse("name a setting", "request_failed");
        };
        let mut changes = Map::new();
        changes.insert(text.clone(), value.clone());
        let os = self.host.os();
        match settings::validate_update(&*os, &Value::Object(changes)) {
            Ok(clean) => {
                let mut reply = Map::new();
                reply.insert(Str::from("name"), name.clone());
                reply.insert(
                    Str::from("value"),
                    clean.get(text).cloned().unwrap_or(Value::Null),
                );
                Ok(Value::Object(reply))
            }
            Err(error) => Err(refused(error)),
        }
    }

    /// The Codex homes as written, checked against the folders on this PC.
    fn strict_homes(&self, changes: &Value) -> Result<(), SettingsError> {
        let Some(written) = asked(changes, homes::FIELD) else {
            return Ok(());
        };
        let os = self.host.os();
        // A pure removal does not require the remaining drives to be connected.
        if let Value::Array(left) = written
            && let Some(Value::Array(before)) =
                settings::kept(&*os, &self.settings_path())?.get(homes::FIELD)
            && left.len() < before.len()
        {
            let mut old = before.iter();
            if left.iter().all(|entry| old.any(|item| item == entry)) {
                return Ok(());
            }
        }
        let default_home = Str::from(self.host.codex_home());
        let identity = |path: &Str| -> Option<Value> {
            let text = path.as_str()?;
            car_platform::homelock::folder_identity(std::path::Path::new(text)).map(Value::from)
        };
        homes::strict(&*os, written, Some(&default_home), &identity).map_err(SettingsError::Refused)
    }

    /// The kinds of notice that stay on screen as written, with every stored id
    /// this process lists no kind for kept after them.
    fn keep_unlisted_kinds(&self, mut changes: Value) -> Result<Value, SettingsError> {
        let Some(Value::Array(written)) = asked(&changes, notice_kinds::FIELD) else {
            return Ok(changes);
        };
        let listed: Vec<String> = notice_kinds::ids();
        let os = self.host.os();
        let kept_file = settings::kept(&*os, &self.settings_path())?;
        let stored = notice_kinds::coerce(
            kept_file.get(notice_kinds::FIELD).unwrap_or(&Value::Null),
            &Value::Array(Vec::new()),
        );
        let Ok(stored) = stored.into_array() else {
            return Ok(changes);
        };
        let kept: Vec<Value> = stored
            .into_iter()
            .filter(|kind| match kind {
                Value::Str(text) => {
                    let name = text.as_str().unwrap_or_default();
                    !listed.iter().any(|each| each == name)
                        && !written.iter().any(|item| pyval::eq(item, kind))
                }
                _ => false,
            })
            .collect();
        if kept.is_empty() {
            return Ok(changes);
        }
        if let Value::Object(map) = &mut changes
            && let Some(Value::Array(written)) = map.get_mut(notice_kinds::FIELD)
        {
            written.extend(kept);
        }
        Ok(changes)
    }

    /// Observe only written into the state as the settings now say it, where the claim
    /// itself refuses every send while it is on. A state that cannot take it now is left to the watcher.
    ///
    /// Only a refusal and the store's own errors are left to it: any other failure leaves the save as the general
    /// refusal, after the settings were written.
    fn observe_only(&self, values: &Map) -> Res<()> {
        let on = values.get("observe_only").is_some_and(pyval::truthy);
        if on {
            return self
                .open_current()?
                .set_observe_only(true)
                .map(|_| ())
                .map_err(from_store);
        }
        match self.open(false) {
            Ok(State::Current(store)) => match store.set_observe_only(on) {
                Ok(_) | Err(StoreError::Store(..)) => Ok(()),
                Err(error) => Err(from_store(error)),
            },
            Ok(State::Legacy(_)) | Err(Failure::Control(_)) => Ok(()),
            Err(other) => Err(other),
        }
    }

    /// The schema, with `"managed": true` on each setting a policy key decides while one
    /// does, and on one the key holds only under a ceiling, `"ceiling"`.
    pub fn describe_settings(&self) -> Vec<Value> {
        let host = Arc::clone(&self.host);
        let current = move || self.language_of(&*host).to_owned();
        let described = schema::describe(&current);
        let held = self.managed();
        let decided = managed::fields(&held);
        let ceilings = managed::ceilings(&held);
        if decided.is_empty() {
            return described;
        }
        described
            .into_iter()
            .map(|mut entry| {
                let Value::Object(map) = &mut entry else {
                    return entry;
                };
                let name = map
                    .get("name")
                    .and_then(|value| match value {
                        Value::Str(text) => text.as_str().map(str::to_owned),
                        _ => None,
                    })
                    .unwrap_or_default();
                if decided.contains(&name.as_str()) {
                    map.insert(Str::from("managed"), Value::Bool(true));
                    if let Some(ceiling) = ceilings.get(name.as_str()) {
                        map.insert(Str::from("ceiling"), ceiling.clone());
                    }
                }
                entry
            })
            .collect()
    }

    /// The language this process speaks.
    pub fn language_of(&self, host: &dyn Host) -> &'static str {
        let environ = |name: &str| host.environ(name);
        let windows = || host.windows_languages();
        car_words::l10n::current(&environ, &windows)
    }

    /// Every setting as shipped, but the Codex homes.
    pub fn restore_defaults(&self) -> Res<Map> {
        self.restore_settings(false)
    }

    /// The MCP reset has the same write permissions as a settings update.
    pub(crate) fn restore_settings(&self, from_codex: bool) -> Res<Map> {
        let os = self.host.os();
        let path = self.settings_path();
        let _whole = self.hold_settings()?;
        // The Codex homes are where to watch, not a preference: Restore defaults keeps them.
        let (mut backup, mut lost) = (None, None);
        let keep = |mut found: Map| {
            found.retain(|key, _| {
                key.as_str().is_some_and(|name| {
                    name == homes::FIELD
                        || (from_codex && (settings::is_custom_text(name) || name == "codex_exe"))
                })
            });
            found
        };
        let aside =
            || crate::aside::set_aside(&*self.host, &*os, &path, self.host.now()).map_err(refused);
        let found = settings::kept(&*os, &path);
        if let Err(
            error @ SettingsError::Unreadable {
                transient: true, ..
            },
        ) = found
        {
            return Err(refused(error));
        }
        // The Dashboard says the messages a person wrote go with the settings. Those for one time are in a file of
        // their own, and gone before anything here lets a recovery go on.
        if !from_codex {
            self.clear_once_words()?;
        }
        let kept = match found {
            Ok(found) => keep(found),
            Err(SettingsError::Unreadable { .. }) => {
                // A file it cannot read at all is the one way out of a save it refuses: kept beside it first.
                lost = Some(crate::aside::HomesLost::say(&path).map_err(refused)?);
                backup = aside()?;
                Map::new()
            }
            Err(SettingsError::Refused(_)) => {
                // Of a newer version: no save may drop what only that version knows, so all of it is kept beside first.
                let found = settings::load(&*os, &path).map_err(refused)?;
                backup = aside()?;
                keep(found)
            }
            Err(error) => return Err(unread(error)),
        };
        let mut values = settings::defaults();
        for (name, value) in kept {
            values.insert(name, value);
        }
        let saved = settings::save(&*os, &path, &Value::Object(values)).map_err(refused)?;
        if let Some(lost) = lost {
            lost.stands();
        }
        if let (Some(folder), Some(made)) = (path.parent(), backup) {
            crate::aside::prune(folder, &made);
        }
        let saved = managed::clamp(&saved, &self.managed());
        self.observe_only(&saved)?;
        Ok(saved)
    }
}

/// The state, and the keys and paths of the homes to mark in it as taken out.
type TakenOut = (Store, Vec<(String, String)>);

/// The other homes something is still pending for.
fn pending_homes(store: &Store) -> Res<BTreeSet<String>> {
    let pending = store.pending_records().map_err(from_store)?;
    let homes = pending.iter().map(crate::records::home_text);
    Ok(homes
        .filter(|key| !key.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The one setting `name` among the changes a caller asks for. Changes that are no object name none.
fn asked<'a>(changes: &'a Value, name: &str) -> Option<&'a Value> {
    match changes {
        Value::Object(map) => map.get(name),
        _ => None,
    }
}

fn busy<T>() -> Res<T> {
    refuse("the state is busy", "state_busy")
}

/// A change the settings refuse is refused in their own words.
fn refused(error: SettingsError) -> Failure {
    if error.is_settings_error() {
        ControlError::plain(error.message()).into()
    } else {
        unread(error)
    }
}

/// Settings that could not be read are no refusal of what somebody asked: the bridge answers them generally.
pub(crate) fn unread(error: SettingsError) -> Failure {
    error.class().into()
}

/// An older watcher still owns the state.
pub(crate) fn upgrade_pending() -> Failure {
    ControlError::new(UPGRADE_PENDING, "upgrade_pending").into()
}

/// Why the state did not open, as a front end is told it.
fn unopened(error: StoreError) -> Failure {
    match error {
        StoreError::Store(Kind::UpgradePending, _) => upgrade_pending(),
        StoreError::Store(Kind::StateFromNewerVersion, _) => {
            ControlError::new(NEWER_STATE, "newer_state").into()
        }
        StoreError::Store(Kind::Store | Kind::RecordSchemaMismatch, message) => ControlError::new(
            format!("local state is unavailable: {message}"),
            "store_unavailable",
        )
        .into(),
        other => from_store(other),
    }
}

/// A store's own error met inside a call that had opened it: known by its kind, and never a refusal.
pub(crate) fn from_store(error: StoreError) -> Failure {
    error.into_fault().into()
}

/// One conversation's own continuation messages, by thread.
pub const CONVERSATION_MESSAGES: &str = car_policy::classify::continuation::BY_THREAD_FIELD;
/// How many conversations may have one.
pub const MAX_CONVERSATION_MESSAGES: usize = 50;

impl Control {
    /// `text` as a Custom message is stored, or the refusal the settings validator words.
    pub fn validated_text(&self, text: &Value) -> Res<()> {
        let mut changes = Map::new();
        changes.insert(Str::from("custom_message"), text.clone());
        let os = self.host.os();
        match settings::validate_update(&*os, &Value::Object(changes)) {
            Ok(_) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }

    /// One conversation's own continuation message: `text` for it, or null - or text of nothing but spaces - to take it
    /// away.
    pub fn set_conversation_message(&self, thread: &Value, text: &Value) -> Res<Value> {
        let thread = crate::error::thread_id(thread)?;
        let _whole = self.hold_settings()?;
        let mut held: Map = match self.stored_settings()?.get(CONVERSATION_MESSAGES) {
            Some(Value::Object(map)) => map.clone(),
            _ => Map::new(),
        };
        let blank = match text {
            Value::Null => true,
            Value::Str(each) => match each.as_str() {
                Some(plain) => car_machine::chars::strip(plain).is_empty(),
                None => false,
            },
            _ => false,
        };
        if blank {
            held.shift_remove(thread.as_str());
        } else {
            self.validated_text(text)?;
            held.insert(Str::from(thread.as_str()), text.clone());
            if held.len() > MAX_CONVERSATION_MESSAGES {
                return refuse(
                    format!(
                        "at most {MAX_CONVERSATION_MESSAGES} conversations can have a message of their own"
                    ),
                    "too_many_messages",
                );
            }
        }
        let mut changes = Map::new();
        changes.insert(
            Str::from(CONVERSATION_MESSAGES),
            if held.is_empty() {
                Value::Null
            } else {
                Value::Object(held)
            },
        );
        let saved = self.update_settings(&Value::Object(changes))?;
        let own = match saved.get(CONVERSATION_MESSAGES) {
            Some(Value::Object(map)) => Some(map),
            _ => None,
        };
        let mut reply = Map::new();
        reply.insert(Str::from("thread_id"), Value::from(thread.as_str()));
        reply.insert(
            Str::from("set"),
            Value::Bool(own.is_some_and(|map| map.get(thread.as_str()).is_some())),
        );
        reply.insert(
            Str::from("count"),
            Value::from(own.map_or(0, |map| map.len()) as i64),
        );
        Ok(Value::Object(reply))
    }

    /// One interruption's words for this time, as they are read and checked again.
    pub fn once_words(&self, id: &Value) -> Res<Value> {
        let key = crate::error::interruption_id(id)?;
        let held =
            crate::oncewords::OnceWords::of(&self.paths.once_words_file, &*self.host).read()?;
        let Some(held) = held else {
            return refuse("the words for this time cannot be read now", "state_busy");
        };
        let text = held
            .into_iter()
            .find(|(each, _)| *each == key)
            .map(|(_, (text, _))| text);
        let mut reply = Map::new();
        reply.insert(Str::from("interruption_id"), Value::from(key));
        reply.insert(Str::from("set"), Value::Bool(text.is_some()));
        reply.insert(Str::from("text"), text.map_or(Value::Null, Value::Str));
        Ok(Value::Object(reply))
    }
}
