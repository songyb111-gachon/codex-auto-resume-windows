//! A save confirms these words for the selected home only.
use super::*;
use crate::error::ControlError;
use crate::oncewords::{OnceWords, Put};

/// Why the words were not written: the words' own refusal, the caller's, or a file that cannot be read.
impl From<Put<Failure>> for Failure {
    fn from(why: Put<Failure>) -> Failure {
        let (message, code) = match why {
            Put::Guard(failure) => return failure,
            Put::Raised(class) => return class.into(),
            Put::Words(error) if error.code == "too_many_messages" => {
                (error.message, "too_many_messages")
            }
            Put::Words(error) if error.code == "state_busy" => {
                ("the state is busy".into(), "state_busy")
            }
            Put::Words(error) => (error.message, "request_failed"),
        };
        ControlError::new(message, code).into()
    }
}

impl Control {
    /// The words for this time of every recovery taken away, or a refusal that takes none. The words of a recovery that
    /// is being sent just now stay until that is over: one that never starts would put them back after this.
    pub(crate) fn clear_once_words(&self) -> Res<()> {
        let held = OnceWords::of(&self.paths.once_words_file, &*self.host);
        let cleared = held.clear_all(|keys| {
            // A state that does not open sends nothing either.
            let Ok(store) = self.open_current() else {
                return Ok(());
            };
            for key in keys {
                if record(&store, key)?
                    .is_some_and(|found| in_state(found.as_ref(), RecordState::is_claimed))
                {
                    return Err(Refused::Claimed.into());
                }
            }
            Ok(())
        });
        match cleared {
            Ok(true) => Ok(()),
            Ok(false) | Err(Put::Words(_)) => refuse("the state is busy", "state_busy"),
            Err(why) => Err(why.into()),
        }
    }

    /// Words for this time for one exact waiting recovery, or taken away (null, or nothing but spaces).
    pub fn set_once_words(&self, id: &Value, thread: &Value, text: &Value) -> Res<Value> {
        let key = interruption_id(id)?;
        let thread = thread_id(thread)?;
        let held = OnceWords::of(&self.paths.once_words_file, &*self.host);
        let blank = match text {
            Value::Null => true,
            Value::Str(each) => each
                .as_str()
                .is_some_and(|plain| car_machine::chars::strip(plain).is_empty()),
            _ => false,
        };
        let reply = |set: bool| {
            object(vec![
                ("interruption_id", Value::from(key.as_str())),
                ("thread_id", Value::from(thread.as_str())),
                ("set", Value::Bool(set)),
            ])
        };
        let still_waiting = || -> Res<Record> {
            let found = bound_record(&self.open_current()?, &key, &thread)?;
            let now = found.as_ref();
            if now.cancel_requested().coerced() {
                return Err(Refused::CancelRequested.into());
            }
            Err(match now.state().required() {
                Ok(state) if state.is_waiting() => return Ok(found),
                Ok(state) if state.is_claimed() => Refused::Claimed,
                Ok(state) if state.is_observing() => Refused::Observing,
                _ => Refused::InFlight,
            }
            .into())
        };
        let result = if blank {
            held.clear(&key, || {
                if record(&self.open_current()?, &key)?
                    .is_some_and(|found| in_state(found.as_ref(), RecordState::is_claimed))
                {
                    return Err(Refused::Claimed.into());
                }
                Ok(())
            })
        } else {
            self.validated_text(text)?;
            let found = still_waiting()?;
            let folder = match home_text(&found) {
                key if !key.is_empty() => key.to_owned(),
                _ => car_policy::settings::homes::key(
                    &*self.host.os(),
                    &Str::from(self.host.codex_home()),
                )?,
            };
            held.in_home(&folder)
                .put(&key, text, None, || still_waiting().map(drop))
        };
        match result {
            Ok(true) => Ok(reply(!blank)),
            Ok(false) => refuse("the state is busy", "state_busy"),
            Err(why) => Err(why.into()),
        }
    }
}
