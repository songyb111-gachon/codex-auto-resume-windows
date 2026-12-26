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
            .map_err(|class| Fault::named(class, ""))
    }
}

impl App {
    pub(super) fn tick_snapshot(&mut self, store: &Store, blocked: bool) {
        let _ = crate::fail::guarded(|| {
            let before = self.acted.count();
            let look = self.tray_control.look(store)?;
            let snapshot = car_surface::tray::model::Counts::try_of(
                &look.pending,
                look.disabled.as_ref().map_err(|_| "StoreError"),
                car_machine::lax::Lax::Typed(look.settings.enabled),
                &look.marks,
            )
            .map_err(|class| Fault::named(class, ""))?
            .to_value();
            let mut snapshot = match snapshot {
                Value::Object(map) => map,
                _ => Map::new(),
            };
            // P10: what the edition's plug adds to what the icon draws from, under its one key.
            let added = self.plug.surface(
                car_policy::plug::Surface::Tray,
                &Value::Object(snapshot.clone()),
            );
            if let car_policy::plug::Answer::Is(found) = &added {
                snapshot.insert(car_policy::plug::EXTRA.into(), found.clone());
            }
            self.edition_notices(&added)?;
            snapshot.insert("blocked".into(), Value::Bool(blocked));
            // What the icon asked its control layer, and the popup's read and view (the host computes neither).
            let control = &self.tray_control;
            crate::surface::icon_answers(control, &mut snapshot);
            let now = crate::clock::wall();
            let source = crate::surface::names(&*self.host, &self.paths.split_chains_file);
            // REVRACE F3: not behind a click's store writes - that click sends the snapshot this tick skips.
            let Some(field) = crate::surface::tick_view(
                &self.popup,
                crate::surface::ControlPopup { control, source },
                store,
                &look,
                before,
                &mut snapshot,
                now,
            ) else {
                return Ok(());
            };
            self.events.queue_snapshot(Value::Object(snapshot), field);
            Ok(())
        });
    }
}
