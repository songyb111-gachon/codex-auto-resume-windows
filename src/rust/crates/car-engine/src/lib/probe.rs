use super::Engine;

/// Report the number of entries held in each engine collection.
impl Engine {
    pub fn probe_sizes(&self) -> Vec<(&'static str, usize)> {
        let (since, seen) = self.lags.sizes();
        vec![
            ("handed_waits", self.handed_waits.len()),
            ("more_quiet", self.more_quiet.len()),
            ("told", self.told.len()),
            ("declined", self.declined.len()),
            ("known_otherwise", self.known_otherwise.len()),
            ("skips_told", self.skips_told.len()),
            ("passed_known", self.passed_known.len()),
            ("unadmitted", self.unadmitted.len()),
            ("announced", self.announced.len()),
            ("own_sends", self.own_sends.len()),
            ("stale_since", since),
            ("stale_seen", seen),
            ("no_trace", self.no_trace.0.len()),
            ("seen_queued", self.seen_queued.len()),
            ("loaded_cache", self.loaded_cache.len()),
            ("once_sent", self.once_sent.len()),
            ("once_back", self.once_back.len()),
            ("once_seen", self.once_seen.len()),
            ("session_holders", self.session_holders.len()),
            ("loaded_since", self.loaded_since.len()),
            ("for_open_seen", self.for_open_seen.len()),
            ("wrap_ups", self.wrap_ups.values().map(Vec::len).sum()),
            ("records_flying", self.records_flying.len()),
            ("back_refused", self.back_refused.len()),
            ("words_sent", self.words_sent.len()),
            ("records_noted", self.records_noted.len()),
            ("policy_values", self.policy_map().len()),
        ]
    }
}
