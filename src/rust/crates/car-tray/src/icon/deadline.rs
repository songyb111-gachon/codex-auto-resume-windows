use super::*;

impl Icon {
    // Frame and hover timers have their own cadence. A refused shell
    // operation and a live countdown retain the old second boundaries.
    pub(super) fn delay(&self, at: Instant, wall: f64) -> Duration {
        let slow = Duration::from_secs(30);
        let second = Duration::from_secs(1);
        if self.retry_delete || (self.enabled() && !self.registered) {
            return second;
        }
        if !self.enabled() {
            return slow;
        }
        let snapshot = &self.content.snapshot;
        if words::flag(snapshot, "waiting")
            && !words::paused(snapshot)
            && !self.unseen()
            && !words::flag(snapshot, "unavailable")
            && text(snapshot, "all_wait").is_empty()
            && crate::wire::number(get(snapshot, "next_at")).is_some_and(|end| end > wall)
        {
            return second;
        }
        if let Some(retry) = self.motion.retry
            && self.motion.failures < 3
            && self.motion.pending.is_none()
        {
            let seconds = retry
                .saturating_duration_since(self.epoch)
                .as_secs_f64()
                .ceil() as u64;
            let elapsed = at.duration_since(self.epoch).as_secs();
            return Duration::from_secs(seconds.saturating_sub(elapsed)).clamp(second, slow);
        }
        slow
    }
}
