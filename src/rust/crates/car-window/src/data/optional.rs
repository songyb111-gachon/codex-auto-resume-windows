use super::*;

impl Data {
    pub(super) fn needs_dashboard(&self) -> bool {
        self.snapshot.is_none() || self.page == "pending" && self.off_conversations.is_none()
    }

    pub(super) fn read_call(&self, r: Read) -> Call {
        let mut call = if r == Read::Dashboard && self.page == "pending" {
            Call::pending_dashboard()
        } else {
            Call::read(r.command())
        };
        if r == Read::Seen {
            call.argument = format!(r#"{{"through":{}}}"#, self.failure_through);
        }
        if r == Read::Statistics {
            call.argument = self
                .stats_days
                .map_or_else(|| "{}".into(), |days| format!("{{\"days\":{days}}}"));
        }
        call
    }
}
