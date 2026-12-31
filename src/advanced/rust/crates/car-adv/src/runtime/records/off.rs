//! What a person switched off with its conversation ends, also where the state could not be written at that moment.

use std::sync::{Mutex, PoisonError};

use car_machine::json::Value;

use crate::runtime::{HookResult, Runtime, caught};
use crate::state::Error;
use crate::vocabulary::{ContinuationReason, KeepReason, PromptReason};

/// The conversations of each home still to be ended in this process: core has them off already, and may have them on
/// again before this edition's state can be written.
static OWED: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn owed<R>(act: impl FnOnce(&mut Vec<(String, String)>) -> R) -> R {
    act(&mut OWED.lock().unwrap_or_else(PoisonError::into_inner))
}

impl Runtime {
    /// `conversation_off(thread_id)`: every message, continuation, keep going, prompt and chat message
    /// waiting there ends at once; one being sent is withdrawn, and ends when it comes back unsent. What cannot be
    /// written now is owed, and ends before this process offers or shows anything more.
    pub fn conversation_off(&self, thread_id: &Value) -> HookResult<()> {
        let ended = self.end_all_in(thread_id);
        if let (Err(Error::State { .. }), Value::Str(thread)) = (&ended, thread_id) {
            let one = (
                self.paths.home.clone(),
                thread.as_str().unwrap_or_default().to_owned(),
            );
            owed(|owed| {
                if !owed.contains(&one) {
                    owed.push(one);
                }
            });
        }
        caught(ended)?;
        Ok(())
    }

    /// What an earlier off still owes in this home.
    pub(crate) fn end_owed(&self) -> Result<(), Error> {
        let mine = owed(|owed| {
            let here = owed.iter().filter(|(home, _)| *home == self.paths.home);
            here.cloned().collect::<Vec<_>>()
        });
        for one in mine {
            self.end_all_in(&Value::Str(one.1.as_str().into()))?;
            owed(|owed| owed.retain(|kept| *kept != one));
        }
        Ok(())
    }

    fn end_all_in(&self, thread_id: &Value) -> Result<(), Error> {
        let at = || Value::Float(self.now());
        self.state.end_messages_in(thread_id, &at())?;
        self.state.end_continuations(
            &Value::Str(ContinuationReason::ConversationOff.as_str().into()),
            &Value::Null,
            thread_id,
            &at(),
        )?;
        self.state.stop_keep_going(
            &Value::Str(KeepReason::ConversationOff.as_str().into()),
            thread_id,
            &at(),
        )?;
        self.state.end_prompts(
            &Value::Str(PromptReason::ConversationOff.as_str().into()),
            thread_id,
            &at(),
        )?;
        self.state.chat_off_in(thread_id, &at())?;
        Ok(())
    }
}
