//! Both forms of the pending list share the same rows and formatted times.
//! Preserve original cells in JSON even for unusual stored values.
use super::*;
use car_machine::domain::public::{public_code, public_reason};
use car_machine::domain::record::Record;

pub(super) struct Pending {
    thread: Value,
    interruption: Value,
    state: Value,
    code: &'static str,
    reason: Value,
    detected: String,
    reset: Option<String>,
    limit: Value,
    uncertain: Value,
    next: Option<String>,
    retries: Value,
    attempts: Value,
    resumed: Option<String>,
    last_error: Value,
    queue: Value,
    cancel: Value,
    enabled: bool,
}

impl Pending {
    pub(super) fn read(app: &App, store: &car_store::Store, row: Map) -> Result<Self, CliError> {
        let row = Record::from_row(row);
        let thread = row.field("thread_id");
        let enabled = store
            .thread_enabled(&text_of(Some(thread)))
            .map_err(store_error)?;
        let code = public_code(row.as_value()).map_err(|class| CliError(class.to_owned()))?;
        let reason = public_reason(row.as_value()).map_err(|class| CliError(class.to_owned()))?;
        let local = |name: &str| {
            let value = row.field(name);
            pyval::truthy(value).then(|| app.format_local(value))
        };
        let detected = app.format_local(row.field("detected_at"));
        let reset = local("reset_at");
        let next = local("next_retry_at");
        let resumed = local("resumed_at");
        let mut cells = row.into_row();
        let mut take = |key: &str| cells.swap_remove(key).unwrap_or(Value::Null);
        Ok(Self {
            thread: take("thread_id"),
            enabled,
            code,
            reason,
            interruption: take("interruption_id"),
            state: take("state"),
            detected,
            reset,
            limit: take("limit_type"),
            uncertain: take("uncertain"),
            next,
            retries: take("retry_count"),
            attempts: take("attempt_count"),
            resumed,
            last_error: take("last_error"),
            queue: take("queue_id"),
            cancel: take("cancel_requested"),
        })
    }

    pub(super) fn into_value(self) -> Value {
        let time = |text: Option<String>| text.map_or(Value::Null, Value::from);
        Value::Object(
            [
                ("thread_id", self.thread),
                ("interruption_id", self.interruption),
                ("state", self.state),
                ("code", self.code.into()),
                ("reason", self.reason),
                ("detected_at", self.detected.into()),
                ("reset_at", time(self.reset)),
                ("limit_type", self.limit),
                ("uncertain", self.uncertain),
                ("next_retry_at", time(self.next)),
                ("retry_count", self.retries),
                ("attempt_count", self.attempts),
                ("resumed_at", time(self.resumed)),
                ("last_error", self.last_error),
                ("queue_id", self.queue),
                ("cancel_requested", self.cancel),
                ("thread_enabled", Value::Bool(self.enabled)),
            ]
            .into_iter()
            .map(|(key, value)| (Str::from(key), value))
            .collect(),
        )
    }

    pub(super) fn show(&self, io: &mut Io) {
        io.say(&format!("thread {}", text_of(Some(&self.thread))));
        io.say(&format!(
            "  status       : {}{}",
            self.code,
            if self.enabled {
                ""
            } else {
                "  (thread disabled)"
            }
        ));
        io.say(&format!("  state        : {}", text_of(Some(&self.state))));
        io.say(&format!("  detected     : {}", self.detected));
        io.say(&format!(
            "  reset        : {}  [{}{}]",
            self.reset
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("unknown"),
            if pyval::truthy(&self.limit) {
                text_of(Some(&self.limit))
            } else {
                "unknown".to_owned()
            },
            if pyval::truthy(&self.uncertain) {
                ", uncertain"
            } else {
                ""
            }
        ));
        io.say(&format!(
            "  next check   : {}",
            self.next
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("-")
        ));
        io.say(&format!(
            "  retries      : {} launch retries, {} reservations",
            percent_d(&self.retries),
            percent_d(&self.attempts)
        ));
        if let Some(resumed) = self.resumed.as_deref().filter(|s| !s.is_empty()) {
            io.say(&format!("  resumed      : {resumed}"));
        }
        if pyval::truthy(&self.last_error) {
            io.say(&format!(
                "  last reason  : {}",
                text_of(Some(&self.last_error))
            ));
        }
        let key = text_of(Some(&self.interruption));
        io.say(&format!(
            "  interruption : {}",
            key.chars().take(16).collect::<String>()
        ));
    }
}
