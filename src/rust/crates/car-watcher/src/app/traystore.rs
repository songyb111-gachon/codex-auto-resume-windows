//! The state as the icon's snapshot reads it.

use super::*;

/// car-store's `Store` as the icon's snapshot reads it (`ui/tray/model.py`'s `store`).
pub(super) struct StoreTray<'a>(pub(super) &'a Store);

impl car_surface::seam::TrayStore for StoreTray<'_> {
    fn pending(&self) -> car_machine::pyval::Py<Vec<Value>> {
        Ok(self
            .0
            .pending()
            .map_err(|error| error.class())?
            .into_iter()
            .map(Value::Object)
            .collect())
    }
    fn disabled_threads(&self) -> car_machine::pyval::Py<Vec<Value>> {
        self.0.disabled_threads().map_err(|error| error.class())
    }
    fn settings(&self) -> car_machine::pyval::Py<Value> {
        Ok(Value::Object(
            self.0
                .settings_facts()
                .map_err(|error| error.class())?
                .into_row(),
        ))
    }
    fn failure_marks(&self) -> car_machine::pyval::Py<Value> {
        Ok(Value::Object(
            self.0.failure_marks().map_err(|error| error.class())?,
        ))
    }
}

impl StoreTray<'_> {
    pub(super) fn snapshot(&self) -> Res<Value> {
        car_surface::tray::model::Counts::read(self)
            .map(|counts| counts.to_value())
            .map_err(|class| Failed::new(class, ""))
    }
}
