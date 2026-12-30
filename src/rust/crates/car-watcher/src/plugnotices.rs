//! `runtime/plugnotices.py`: the notices an edition's plug adds to the icon's snapshot, shown by the watcher.
//!
//! The advanced edition's usage meter, update check and account switch say what happened in the snapshot; the
//! watcher shows each once in its life, under the notifications switch and off the tick path. The standard edition
//! adds none.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use car_machine::json::{Map, Str, Value};
use car_machine::lax::{Decode, Number};
use car_policy::plug::Answer;

use crate::fail::Res;

/// How many notice keys a watcher remembers per part: each sighting moves a key to the newest end, and past this
/// many the OLDEST is forgotten, never a new one refused.
pub const SHOWN_KEYS: usize = 64;

/// Where a click on a notice about one conversation goes, as the edition's plug said it at the last look. A notice is
/// shown on another thread than the watcher's own, so the watcher's events hold it (`events::Events::clicks`).
#[derive(Debug, Default)]
pub struct Clicks {
    open_codex: AtomicBool,
    chat: AtomicBool,
}

impl Clicks {
    /// `self._open_codex`: the click opens Codex at the conversation.
    pub fn open_codex(&self) -> bool {
        self.open_codex.load(Ordering::SeqCst)
    }

    /// `self._chat`: the chat is on, so the person's own choice of a click counts.
    pub fn chat(&self) -> bool {
        self.chat.load(Ordering::SeqCst)
    }
}

/// The watcher's part (App's `_open_codex`, `_chat` and the four `_<part>_shown` memories).
#[derive(Clone, Debug, Default)]
pub struct PlugNotices {
    /// Whether a notice offers Open Codex beside its other buttons (v0.6.18).
    pub open_codex: bool,
    /// Whether the in-app chat is on (v0.6.19, notifier.click_destination).
    pub chat: bool,
    /// The same two, where a notice is shown.
    clicks: Arc<Clicks>,
    /// The keys shown, per part, oldest first.
    shown: [Memory; PARTS.len()],
    // Only timestamped warnings survive a restart at the source.
    receipts: Vec<String>,
}

/// The parts of an edition's snapshot that carry notices.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Meter,
    Update,
    Account,
    Autoswitch,
}

/// In the order they are told.
const PARTS: [Part; 4] = [Part::Meter, Part::Update, Part::Account, Part::Autoswitch];

impl Part {
    /// Its key in the snapshot.
    fn key(self) -> &'static str {
        match self {
            Part::Meter => "meter",
            Part::Update => "update",
            Part::Account => "account",
            Part::Autoswitch => "autoswitch",
        }
    }

    /// The notice it raises.
    fn event(self) -> &'static str {
        match self {
            Part::Meter => "near_limit",
            Part::Update => "update_offered",
            Part::Account => "account_changed",
            Part::Autoswitch => "accounts_exhausted",
        }
    }

    /// The name its memory is asked by.
    fn memory(self) -> &'static str {
        match self {
            Part::Meter => "_near_limit_shown",
            Part::Update => "_update_shown",
            Part::Account => "_account_shown",
            Part::Autoswitch => "_autoswitch_shown",
        }
    }

    /// What the notice says of an item: the edition's own cells, as they came.
    fn detail(self, item: &Map) -> Map {
        let cell = |key: &str| Value::from(item.get(key).cloned());
        match self {
            Part::Meter => detail([
                ("minutes", cell("window_minutes")),
                ("percent", cell("used_percent")),
                ("reset_at", cell("reset_at")),
                ("kind", cell("kind")),
            ]),
            Part::Update => detail([
                ("version", cell("version")),
                ("prerelease", is_true(item.get("prerelease")).into()),
            ]),
            Part::Account => detail([("count", cell("count"))]),
            Part::Autoswitch => detail([("why", cell("why"))]),
        }
    }
}

fn is_true(cell: Option<&Value>) -> bool {
    cell.and_then(bool::decode) == Some(true)
}

fn object<'a>(value: &'a Value, key: &str) -> Option<&'a Map> {
    match value {
        Value::Object(map) => match map.get(key) {
            Some(Value::Object(found)) => Some(found),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Clone, Debug, Default)]
struct Memory {
    keys: Vec<Str>,
    refused: Vec<(Str, f64)>,
}

fn remember<T>(items: &mut Vec<T>, item: T) {
    if items.len() == SHOWN_KEYS {
        items.remove(0);
    }
    items.push(item);
}

fn receipt(key: &str) -> String {
    use car_machine::hash::{hex, sha256};
    hex(&sha256(key.as_bytes())[..8])
}

fn detail<const N: usize>(pairs: [(&str, Value); N]) -> Map {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(key.into(), value);
    }
    map
}

impl PlugNotices {
    pub fn new() -> PlugNotices {
        PlugNotices::default()
    }

    /// The part of the watcher whose events these are.
    pub fn of(events: &crate::events::Events) -> PlugNotices {
        PlugNotices {
            clicks: events.clicks(),
            ..PlugNotices::default()
        }
    }

    /// `_edition_notices(added)`: what the plug added to the icon's snapshot - the meter's warnings, the update
    /// check's offers and whether a notice offers Open Codex, whether the in-app chat is on, a change of account -
    /// each only while the plug says so. `notice(event, detail)` is `_watcher_notice`; what it raises ends the rest,
    /// as the exception leaves `_edition_notices`.
    pub fn edition_notices(
        &mut self,
        added: &Answer<Value>,
        notice: &mut dyn FnMut(&str, Map) -> Res<()>,
    ) -> Res<()> {
        self.offer(added, crate::clock::wall(), &mut |event, detail| {
            notice(event, detail).map(|_| true)
        })
    }

    pub(crate) fn offer(
        &mut self,
        added: &Answer<Value>,
        now: f64,
        notice: &mut dyn FnMut(&str, Map) -> Res<bool>,
    ) -> Res<()> {
        let on = |key: &str| match added {
            Answer::Is(found) => {
                object(found, "notice").is_some_and(|notice| is_true(notice.get(key)))
            }
            _ => false,
        };
        self.open_codex = on("open_codex");
        self.chat = on("chat");
        self.clicks
            .open_codex
            .store(self.open_codex, Ordering::SeqCst);
        self.clicks.chat.store(self.chat, Ordering::SeqCst);
        let Answer::Is(added) = added else {
            return Ok(());
        };
        for (part, memory) in PARTS.into_iter().zip(&mut self.shown) {
            let Some(Value::Array(items)) =
                object(added, part.key()).and_then(|part| part.get("notices"))
            else {
                continue;
            };
            for item in items {
                let Value::Object(item) = item else {
                    continue;
                };
                let Some(Value::Str(key)) = item.get("key") else {
                    continue;
                };
                if let Some(at) = memory.keys.iter().position(|k| k == key) {
                    let seen = memory.keys.remove(at);
                    memory.keys.push(seen);
                    continue;
                }
                if let Some(at) = memory.refused.iter().position(|(k, _)| k == key) {
                    let last = memory.refused[at].1;
                    if now >= last && now - last < car_engine::impossible::LOOK_EVERY_SECONDS {
                        continue;
                    }
                    memory.refused.remove(at);
                }
                let timed =
                    part == Part::Meter && item.get("at").and_then(Number::decode).is_some();
                let stamp = key.as_str().filter(|_| timed).map(receipt);
                if stamp.as_ref().is_some_and(|r| self.receipts.contains(r)) {
                    remember(&mut memory.keys, key.clone());
                    continue;
                }
                match notice(part.event(), part.detail(item)) {
                    Ok(true) => {
                        remember(&mut memory.keys, key.clone());
                        if let Some(stamp) = stamp {
                            remember(&mut self.receipts, stamp);
                        }
                    }
                    failed => {
                        remember(&mut memory.refused, (key.clone(), now));
                        failed?;
                    }
                }
            }
        }
        Ok(())
    }

    // The existing self-check note has a 4096-byte read limit. Never store
    // the underlying names, and restore only on the first look.
    pub(crate) fn label_seen(&self, key: &str) -> bool {
        self.receipts.contains(&receipt(key))
    }

    pub(crate) fn accepted_label(&mut self, key: &str) {
        remember(&mut self.receipts, receipt(key));
    }

    pub(crate) fn restore_receipts(&mut self, previous: Option<&Value>) {
        if let Some(Value::Object(note)) = previous
            && let Some(Value::Array(saved)) = note.get("warning_receipts")
        {
            self.receipts = saved
                .iter()
                .take(SHOWN_KEYS)
                .filter_map(car_machine::pyval::text)
                .filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(str::to_owned)
                .collect();
        }
    }

    pub(crate) fn save_receipts(&self, note: &mut Map) {
        if !self.receipts.is_empty() {
            let receipts = self.receipts.iter().map(|id| Value::from(id.as_str()));
            note.insert("warning_receipts".into(), Value::Array(receipts.collect()));
        }
    }

    /// The keys a memory holds, oldest first (for tests and the diffs).
    pub fn keys(&self, name: &str) -> Vec<Str> {
        PARTS
            .iter()
            .position(|part| part.memory() == name)
            .map(|at| self.shown[at].keys.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_machine::lax::FaultKind;

    fn warning(key: &str, at: Option<f64>) -> Answer<Value> {
        let mut notice = detail([
            ("key", Value::from(key)),
            ("window_minutes", Value::from(300)),
        ]);
        if let Some(at) = at {
            notice.insert("at".into(), Value::Float(at));
        }
        let notices = detail([("notices", Value::Array(vec![Value::Object(notice)]))]);
        Answer::Is(Value::Object(detail([("meter", Value::Object(notices))])))
    }

    fn told(notices: &mut PlugNotices, added: &Answer<Value>) -> usize {
        let mut count = 0;
        notices
            .edition_notices(added, &mut |event, _| {
                assert_eq!(event, "near_limit");
                count += 1;
                Ok(())
            })
            .expect("told");
        count
    }

    #[test]
    fn a_restart_without_admission_still_offers_a_current_warning() {
        let mut restarted = PlugNotices::new();
        restarted.restore_receipts(Some(&Value::Object(Map::new())));
        assert_eq!(told(&mut restarted, &warning("fresh", Some(990.))), 1);
    }

    #[test]
    fn a_failed_warning_has_no_receipt() {
        let mut notices = PlugNotices::new();
        let added = warning("fresh", Some(990.));
        assert!(
            notices
                .edition_notices(&added, &mut |_, _| Err(crate::fail::Fault::new(
                    FaultKind::Io,
                    ""
                )))
                .is_err()
        );
        assert!(notices.keys("_near_limit_shown").is_empty());
    }

    #[test]
    fn refused_warning_retries_once_per_minute_and_only_admission_survives_restart() {
        let mut notices = PlugNotices::new();
        let added = warning("fresh", Some(990.));
        let mut attempts = vec![];
        for now in [1000., 1005., 1059., 1060., 1120.] {
            notices
                .offer(&added, now, &mut |_, _| {
                    attempts.push(now);
                    Ok(now >= 1060.)
                })
                .unwrap();
            let mut note = Map::new();
            notices.save_receipts(&mut note);
            let mut restart = PlugNotices::new();
            restart.restore_receipts(Some(&Value::Object(note)));
            assert_eq!(told(&mut restart, &added), usize::from(now < 1060.));
        }
        assert_eq!(attempts, [1000., 1060.]);
    }

    #[test]
    fn receipts_fit_beside_a_full_wait_memory_and_do_not_store_names() {
        let mut notices = PlugNotices::new();
        for n in 0..100 {
            assert_eq!(
                told(&mut notices, &warning(&format!("private-{n}"), Some(990.))),
                1
            );
        }
        assert_eq!(notices.receipts.len(), SHOWN_KEYS);
        let keys = Value::Array(vec![Value::from("a".repeat(32)); 48]);
        let mut note = detail([("all_wait", Value::Object(detail([("told", keys)])))]);
        notices.save_receipts(&mut note);
        let serialized = car_machine::json::to_string(
            &Value::Object(note),
            &car_machine::json::Options::wire().separators(",", ":"),
        )
        .unwrap();
        assert!(serialized.len() < 3200);
        assert!(!serialized.contains("private"));
    }

    #[test]
    fn a_restarted_watcher_does_not_say_the_last_ones_warning_again() {
        let mut before = PlugNotices::new();
        assert_eq!(told(&mut before, &warning("codex:300:1", Some(990.0))), 1);
        let mut note = Map::new();
        before.save_receipts(&mut note);
        let mut restarted = PlugNotices::new();
        restarted.restore_receipts(Some(&Value::Object(note)));
        assert_eq!(
            told(&mut restarted, &warning("codex:300:1", Some(990.0))),
            0
        );
        assert_eq!(
            told(&mut restarted, &warning("codex:300:2", Some(1000.0))),
            1
        );
        assert_eq!(
            told(&mut restarted, &warning("codex:300:2", Some(1000.0))),
            0
        );
        // A notice that does not say when it was made is shown once, as it was.
        assert_eq!(told(&mut restarted, &warning("codex:300:3", None)), 1);
        let mut first = PlugNotices::new();
        assert_eq!(told(&mut first, &warning("codex:300:1", Some(990.0))), 1);
    }
}
