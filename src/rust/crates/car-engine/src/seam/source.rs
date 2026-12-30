use super::*;

/// The first look borrows the source and its list until the readings are dropped.
pub type Projections<'a> = Box<dyn Iterator<Item = Py<Map>> + 'a>;

/// The engine's reader of Codex: `LocalSource`'s methods the engine calls, beyond the watch's.
pub trait Source: car_scheduler::Source {
    crate::lags::source_methods!();

    /// Only a reader able to keep the whole decision on one witnessed
    /// history can authorize launch while either file is unavailable.
    /// `queued` is set where the conversation's queue held anything.
    fn launch_clear(
        &self,
        _id: &str,
        _proof: &str,
        _marker: &str,
        _valid: &mut dyn FnMut(&Map) -> bool,
        _queued: &mut bool,
    ) -> bool {
        false
    }

    fn try_launch_clear(
        &self,
        id: &str,
        proof: &str,
        marker: &str,
        valid: &mut dyn FnMut(&Row) -> bool,
        queued: &mut bool,
    ) -> Result<bool, Fault> {
        Ok(self.launch_clear(id, proof, marker, valid, queued))
    }

    fn discard_snapshot(&self, _thread: &str) {}

    /// Whether a waiting conversation's file stands still, seen without a question to Codex.
    fn watch_rollout(&self, _thread: &str) {}

    /// The last look before a send begins: where Codex is asked, with time of its own.
    fn begin_last_look(&self) {}

    /// The next part of a tick begins: where Codex is asked, with time and an order of its own.
    fn begin_next_part(&self) {}

    fn queue_read_only(&self) -> bool {
        false
    }

    /// A full history look was intentionally put off. Some says whether
    /// the shorter queue watch is due instead.
    fn deferred_watch(&self) -> Option<bool> {
        None
    }

    fn documented_service(&self) -> (Option<String>, bool) {
        (None, false)
    }
    fn page_limit(&self, _thread: &str) -> Option<&'static str> {
        None
    }

    /// Detection cannot list new failures, but a recorded turn can still be checked.
    fn history_fallback(&self) -> bool {
        false
    }

    /// One reading per conversation, in order, for the tick's first look.
    /// A final check before a send always uses a new scalar reading.
    fn projections<'a>(&'a self, thread_ids: &'a [String]) -> Projections<'a> {
        Box::new(thread_ids.iter().map(move |id| self.projection(id)))
    }

    fn latest(&self, thread_id: &str) -> Py<Option<Map>>;
    /// Whether the conversation is archived, deleted or otherwise none this product recovers, so that no history of it
    /// will come; None where that cannot be read now. A reader that cannot tell says so of each: a failure its history
    /// does not show has then ended (v0.6.26).
    fn gone(&self, _thread_id: &str) -> Option<bool> {
        Some(true)
    }
    /// As in later_turns, the id and ordinal must come from the same turn.
    fn progress(&self, thread_id: &str, after_ordinal: &Value, after_turn: Option<&str>)
    -> Py<Map>;
    /// `latest_failures(since, needs_you=..., admissible=..., shapes=...)`.
    fn latest_failures(
        &self,
        since: f64,
        needs_you: &[&str],
        admissible: bool,
        shapes: bool,
    ) -> Py<Vec<Map>>;
    fn passed_over(&self, since: f64, before: f64, known: &BTreeSet<String>) -> Py<Map>;
    /// b2fix (beta.2 review): `passed_over` for a look that comes back every minute (NU5's unknown labels): Codex's
    /// reader remembers each failed turn's owner for the watcher's run (`LocalSource::passed_over_remembered`); a
    /// source that keeps nothing answers `passed_over`'s.
    fn passed_over_remembered(&self, since: f64, before: f64, known: &BTreeSet<String>) -> Py<Map> {
        self.passed_over(since, before, known)
    }
    fn reset_hint(&self, thread_id: &str, turn_id: &str) -> Py<Map>;
    /// v0.6.27 beta (seat nu-a, NU6): `LocalSource::failure_snapshot` - the rate-limit snapshot before a failed turn
    /// whose error tag this version does not know. A source that keeps no rollouts (the proxy's, the reference's
    /// stand-ins) answers the unknown hint (car-codex's `payload::unknown_reset()`), so nothing is ever corroborated
    /// there and its traces stay v0.6.26's. No default: the hint is car-codex's value, which the engine does not name
    /// (B17), so each source answers it (seat intodev).
    fn failure_snapshot(&self, thread_id: &str, turn_id: &str) -> Py<Map>;
    /// Seat b2red: whether this source can say what the usage was at a failure's time (`failure_snapshot`), and so
    /// whether NU6 may corroborate a failure it brings. Only the product's reader can (`Codex`); a source that answers
    /// the unknown hint is never asked for `unknown` failures or their shapes, so at the defaults it is asked v0.6.26's
    /// read exactly (`latest_failures(since)`, the tag's test_needs_you, test_plug_points and test_engine test_06).
    fn corroborates(&self) -> bool {
        false
    }
    fn turn_markers(&self, thread_id: &str, turn_id: &str, markers: &[String]) -> Py<Vec<String>>;
    fn turn_progress(&self, thread_id: &str, turn_id: &str) -> Py<Option<bool>>;
    fn turn_observation(&self, thread_id: &str, turn_id: &str, marker: &str) -> Py<Map>;
    fn marker_presence(&self, thread_id: &str, marker: &str) -> Py<Map>;
    fn projection(&self, thread_id: &str) -> Py<Map>;
    fn project_key(&self, thread_id: &str) -> Py<Option<String>>;
    fn task_facts(&self, thread_id: &str, fingerprint: bool, tokens: bool) -> Py<Map>;
    fn stalled_turns(&self, since: f64, quiet_seconds: f64, now: f64) -> Py<Vec<Map>>;
    fn activity(&self, threads: &[String], now: f64, booted: &Value) -> Py<Map>;
    fn newer_than_engine(
        &self,
        thread_id: &str,
        kinds: &BTreeSet<String>,
        engine_version: &Value,
    ) -> Py<bool>;
    fn taken(
        &self,
        thread_id: &str,
        kinds: &BTreeSet<String>,
        widened: &BTreeSet<String>,
    ) -> Py<bool>;
    /// `source.session_kinds = kinds; source.widened = widened` (engine/kinds.py).
    fn set_kinds(&mut self, kinds: &BTreeSet<String>, widened: &BTreeSet<String>);
    /// `codex.payload.detect(row)`: the failure a row of `latest`/`latest_failures` records, or None. Pure: it reads
    /// the row it is handed and nothing of Codex.
    fn detect(&self, row: &Value) -> Py<Option<Map>>;
    /// `codex.payload.admissible(row)`: the failure of a row that P17's admission may take up, or None. Pure.
    fn admissible(&self, row: &Value) -> Py<Option<Map>>;
    /// `codex.payload.needing(row, kinds)`: the failure of a row whose category is one of `kinds`, or None (NU6 reads
    /// a corroborated failure's turn, which Codex's history still calls unknown, with it). Pure.
    fn needing(&self, row: &Value, kinds: &[&str]) -> Py<Option<Map>>;
}
