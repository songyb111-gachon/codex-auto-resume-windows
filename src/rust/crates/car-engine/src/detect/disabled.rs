use super::*;

#[derive(Debug)]
pub struct DisabledStop {
    pub thread: String,
    pub turn: String,
    pub category: String,
    pub completed_at: f64,
}
impl Engine {
    /// The newest eligible failures of conversations switched off in this home.
    pub fn disabled_stops(&self) -> &[DisabledStop] {
        &self.disabled_stops
    }

    // The switch can happen after this tick's sweep. Prune only this draft, and
    // only while the same cancellation still owns it. A failed write defers this
    // record so its old words cannot be used on the next attempt.
    pub(super) fn draft_cleared(&self, found: RecordRef<'_>, seen: i64) -> Res<bool> {
        let Some(file) = &self.once_words else {
            return Ok(true);
        };
        let key = found.id().or_empty();
        file.try_prune(&mut |id| {
            Ok(id != key
                || self
                    .store
                    .try_switch_cancel(found, &self.home_key, &self.default_home_key)?
                    != Some(seen))
        })?;
        Ok(file.try_words(key)?.is_none())
    }

    pub(super) fn remember_disabled(&mut self, row: RecordRef<'_>) {
        let category = row.category_text().or_empty();
        let thread = row.thread_id().or_empty();
        let turn = row.turn_id().or_empty();
        let Some(at) = row
            .timestamp(Timestamp::Completed)
            .arithmetic()
            .filter(|t| t.is_finite())
        else {
            return;
        };
        if thread.is_empty() || turn.is_empty() || category.is_empty() || !self.recovers(category) {
            return;
        }
        let stops = &mut self.disabled_stops;
        if let Some(i) = stops.iter().position(|s| s.thread == thread) {
            if stops[i].completed_at >= at {
                return;
            }
            stops.remove(i);
        }
        let i = stops.partition_point(|s| s.completed_at >= at);
        if i < 16 {
            stops.insert(
                i,
                DisabledStop {
                    thread: thread.into(),
                    turn: turn.into(),
                    category: category.into(),
                    completed_at: at,
                },
            );
            stops.truncate(16);
        }
    }
}
