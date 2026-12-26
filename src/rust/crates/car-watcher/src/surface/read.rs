//! Live popup reads and the borrowed reads of one tick share all acting calls.
use super::*;
use car_control::{error::Res, look::Look};
use car_store::Store;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, Default)]
pub(crate) struct Acted(Arc<AtomicU64>);
impl Acted {
    pub(crate) fn count(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
    pub(crate) fn finished(&self) {
        self.0.fetch_add(1, Ordering::Release);
    }
}

/// car-control's `Control` as the popup calls it: every write with the reference's default actor, `gui`, and the
/// popup's own pending source for `list_pending` and `set_project_rule`.
pub struct ControlPopup<'a, R = Option<LocalSource>> {
    pub control: &'a Control,
    pub source: R,
}

trait Read {
    fn names(&self) -> Option<&LocalSource>;
    fn pending(&self, control: &Control) -> Res<Vec<Value>>;
    fn status(&self, control: &Control) -> Res<Value>;
}

impl Read for Option<LocalSource> {
    fn names(&self) -> Option<&LocalSource> {
        self.as_ref()
    }
    fn pending(&self, control: &Control) -> Res<Vec<Value>> {
        control.list_pending(false, self.names())
    }
    fn status(&self, control: &Control) -> Res<Value> {
        control.get_status()
    }
}

/// Borrows the loop's connection for the duration of the popup read only.
struct TickRead<'a> {
    store: &'a Store,
    look: &'a Look,
    names: Option<LocalSource>,
}
impl Read for TickRead<'_> {
    fn names(&self) -> Option<&LocalSource> {
        self.names.as_ref()
    }
    fn pending(&self, control: &Control) -> Res<Vec<Value>> {
        control.pending_with(self.store, self.look, self.names())
    }
    fn status(&self, control: &Control) -> Res<Value> {
        control.get_status_with(self.store, self.look)
    }
}

impl<R: Read> PopupControl for ControlPopup<'_, R> {
    fn list_pending(&self, _source: Option<&Value>) -> Result<Value, Raised> {
        self.source
            .pending(self.control)
            .map(Value::Array)
            .map_err(raised)
    }
    fn get_status(&self) -> Result<Value, Raised> {
        self.source.status(self.control).map_err(raised)
    }
    fn set_enabled(&self, enabled: bool) -> Result<Value, Raised> {
        self.control.set_enabled(enabled).map_err(raised)
    }
    fn set_interruption_recovery(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        enabled: bool,
    ) -> Result<Value, Raised> {
        self.control
            .set_interruption_recovery(interruption_id, thread_id, enabled, "gui")
            .map_err(raised)
    }
    fn postpone(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        preset: &Value,
    ) -> Result<Value, Raised> {
        self.control
            .postpone(
                interruption_id,
                thread_id,
                &Value::Null,
                preset,
                &Value::Null,
                "gui",
            )
            .map_err(raised)
    }
    fn unpostpone(&self, interruption_id: &Value, thread_id: &Value) -> Result<Value, Raised> {
        self.control
            .unpostpone(interruption_id, thread_id, "gui")
            .map_err(raised)
    }
    fn release_hold(&self, interruption_id: &Value, thread_id: &Value) -> Result<Value, Raised> {
        self.control
            .release_hold(interruption_id, thread_id, "gui")
            .map_err(raised)
    }
    fn set_thread_tier(
        &self,
        thread_id: &Value,
        tier: &Value,
        interruption_id: &Value,
    ) -> Result<Value, Raised> {
        self.control
            .set_thread_tier(thread_id, tier, interruption_id, "gui")
            .map_err(raised)
    }
    fn set_project_rule(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        always: bool,
        _source: Option<&Value>,
    ) -> Result<Value, Raised> {
        self.control
            .set_project_rule(
                interruption_id,
                thread_id,
                always,
                self.source.names(),
                "gui",
            )
            .map_err(raised)
    }
    fn set_once_words(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        words: &Value,
    ) -> Result<Value, Raised> {
        self.control
            .set_once_words(interruption_id, thread_id, words)
            .map_err(raised)
    }
}

pub(crate) fn tick_view(
    popup: &Popup,
    live: ControlPopup<'_>,
    store: &Store,
    look: &Look,
    before: u64,
    snapshot: &mut Map,
    now: f64,
) -> Option<Value> {
    // The click may have finished between the read and try_lock. Decide under the same lock
    // that covers its writes. A busy popup never makes the tick wait.
    let mut shared = turn(popup)?;
    if shared.acted.count() != before {
        shared.read(&live, now);
        shared.sync_switch(snapshot);
    } else {
        shared.read(
            &ControlPopup {
                control: live.control,
                source: TickRead {
                    store,
                    look,
                    names: live.source,
                },
            },
            now,
        );
    }
    Some(shared.draw(snapshot, now))
}
