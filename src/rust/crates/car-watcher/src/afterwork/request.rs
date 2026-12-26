//! The live power port checks again at the Windows call. The final toast can take seconds.
use super::*;

pub(crate) struct AtRequest<P, F>(pub P, pub F);
impl<P: Powerdown, F: Fn() -> bool> Powerdown for AtRequest<P, F> {
    fn available(&self, action: &Value) -> Res<(bool, Option<String>)> {
        self.0.available(action)
    }
    fn other_sessions(&self) -> Res<Value> {
        self.0.other_sessions()
    }
    fn idle_seconds(&self) -> Res<Value> {
        self.0.idle_seconds()
    }
    fn last_error(&self) -> Res<Value> {
        self.0.last_error()
    }

    fn act(&self, action: &Value) -> Res<Value> {
        if (self.1)() {
            return Ok(Value::Null);
        }
        let others = if pyval::is(action, "shut_down") {
            self.other_sessions()?
        } else {
            0.into()
        };
        if decision::judge_presence(action, &others, &self.idle_seconds()?).is_some() || (self.1)()
        {
            return Ok(Value::Null);
        }
        self.0.act(action)
    }
}
