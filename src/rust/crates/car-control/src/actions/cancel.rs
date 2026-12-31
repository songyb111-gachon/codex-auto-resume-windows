use super::*;

/// What a repeated cancel says while the first one is still being carried out.
const WITHDRAWING: &str = "already cancelled; a continuation already handed to Codex is withdrawn if it is still \
                           queued, and one already running is not stopped";

impl Control {
    /// Whether a cancel asked for earlier is still being carried out on one of these records.
    fn being_withdrawn<'a>(&self, ids: impl Iterator<Item = &'a Str>) -> Res<bool> {
        let store = self.open_current()?;
        for id in ids {
            let Some(found) = store
                .record(&InterruptionId::new(id.clone()))
                .map_err(from_store)?
            else {
                continue;
            };
            let each = found.as_ref();
            if each.cancel_requested().coerced()
                && (!in_state(each, RecordState::is_terminal)
                    || car_store::actions::followed(found.to_row(), self.host.now())
                        .map_err(from_store)?)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// One exact interruption stopped, and what continues it. Retried while the watcher is writing, for
    /// CANCEL_RETRY_SECONDS.
    pub fn cancel_interruption(&self, id: &Value, actor: &str) -> Res<Value> {
        Ok(self.cancel_told(id, actor)?.0)
    }

    /// The answer, and whether it is of a recovery cancelled before and not over yet.
    pub(super) fn cancel_told(&self, id: &Value, actor: &str) -> Res<(Value, bool)> {
        let key = interruption_id(id)?;
        let deadline = self.host.monotonic() + CANCEL_RETRY_SECONDS;
        let (result, found) = loop {
            // A notification may outlive an installation. Only its exact cancellation
            // can use the older store here, just as in the notification history handler.
            let store = self.open(actor == "toast")?;
            let attempt = match &store {
                State::Legacy(older) => match older.cancel_for_notice(&key, self.host.now()) {
                    Ok(Some((thread, changed, requested))) => {
                        let effect = if requested {
                            "cancel_requested"
                        } else {
                            "cancelled"
                        };
                        let answer = object(vec![
                            ("thread_id", thread.into()),
                            ("changed", changed.into()),
                            (
                                "effects",
                                object(if changed {
                                    vec![(&key, effect.into())]
                                } else {
                                    vec![]
                                }),
                            ),
                        ]);
                        return Ok((answer, false));
                    }
                    Ok(None) => return Err(Refused::UnknownRecord.into()),
                    Err(error) => Err(error),
                },
                // Retry a StoreError from the cancel or its following read.
                State::Current(current) => current
                    .cancel_interruption(&key, self.host.now(), actor)
                    .and_then(|result| match result {
                        Some(result) => {
                            self.host
                                .after_cancel(self.paths.path(Which::StateDir), &key);
                            current
                                .record(&InterruptionId::new(Str::from(key.as_str())))
                                .map(|found| Some((result, found)))
                        }
                        None => Ok(None),
                    }),
            };
            match attempt {
                Ok(None) => return Err(Refused::UnknownRecord.into()),
                Ok(Some((result, Some(found)))) => break (result, found),
                // A record gone between the cancel and the read after it is one that is no more.
                Ok(Some((_, None))) => return Err(Refused::UnknownRecord.into()),
                Err(StoreError::Store(..)) => {
                    drop(store);
                    if self.host.monotonic() >= deadline {
                        return refuse(
                            "the state is busy; the cancel was not recorded",
                            "state_busy",
                        );
                    }
                    self.host.sleep(CANCEL_PAUSE_SECONDS);
                }
                Err(other) => return Err(from_store(other)),
            }
        };
        let changed = pyval::truthy(get(&result, "changed"));
        let effects = get(&result, "effects").clone();
        let (requested, withdrawing) = match &effects {
            Value::Object(map) => (
                map.values()
                    .any(|effect| pyval::text(effect) == Some("cancel_requested")),
                !changed && self.being_withdrawn(map.keys())?,
            ),
            _ => (false, false),
        };
        let message = if withdrawing {
            WITHDRAWING
        } else if !changed {
            "already finished; nothing to stop"
        } else if requested {
            "cancelled; a continuation already handed to Codex is withdrawn if it is still queued, and one already \
             running is not stopped"
        } else {
            "cancelled"
        };
        let mut answer = vec![
            ("interruption_id", Value::from(key.as_str())),
            ("thread_id", found.field("thread_id").clone()),
            ("state", found.field("state").clone()),
            ("changed", get(&result, "changed").clone()),
            ("effects", effects),
            ("message", Value::from(message)),
        ];
        // Told only where it is so, as the answer for every recovery does.
        if withdrawing {
            answer.push(("withdrawing", true.into()));
        }
        Ok((object(answer), withdrawing))
    }
}
