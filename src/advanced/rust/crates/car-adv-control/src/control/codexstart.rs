//! Start the watcher once through the local WMI provider. The controller
//! supplies the approved command after checking Pause and owns any reporting.

use std::sync::Arc;
use std::time::Duration;

use car_machine::json::{Map, Value};
use car_platform::wmi::Answer;

const TIMEOUT: Duration = Duration::from_secs(30);

pub type Runner = Arc<dyn Fn(&str, Duration) -> Result<Answer, &'static str> + Send + Sync>;

#[derive(Clone)]
pub struct Create {
    pub runner: Runner,
}

impl Create {
    pub fn run(&self, command: &str) -> Value {
        let (key, value) = match (self.runner)(command, TIMEOUT) {
            Ok(Answer::Started(pid)) => ("pid", Value::from(i64::from(pid))),
            Ok(Answer::Refused(number)) => ("code", Value::from(100 + i64::from(number))),
            Ok(Answer::NoReply) => ("code", Value::from(4)),
            Ok(Answer::Timeout) => ("uncertain", Value::from("timeout")),
            Ok(Answer::Failed) => ("code", Value::from("PowerShellError")),
            Ok(Answer::Invalid) => ("code", Value::from("no_pid")),
            Err(word) => ("code", Value::from(word)),
        };
        let mut map = Map::new();
        map.insert(key.into(), value);
        Value::Object(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn every_reply_is_final_and_uses_the_original_words() {
        for (answer, expected) in [
            (Ok(Answer::Started(7321)), r#"{"pid":7321}"#),
            (Ok(Answer::Refused(21)), r#"{"code":121}"#),
            (Ok(Answer::NoReply), r#"{"code":4}"#),
            (Ok(Answer::Timeout), r#"{"uncertain":"timeout"}"#),
            (Ok(Answer::Failed), r#"{"code":"PowerShellError"}"#),
            (Ok(Answer::Invalid), r#"{"code":"no_pid"}"#),
            (Err("no_powershell"), r#"{"code":"no_powershell"}"#),
            (Err("PermissionError"), r#"{"code":"PermissionError"}"#),
        ] {
            let called = AtomicBool::new(false);
            let create = Create {
                runner: Arc::new(move |line, timeout| {
                    assert!(!called.swap(true, Ordering::SeqCst));
                    assert_eq!((line, timeout), ("watcher", Duration::from_secs(30)));
                    answer
                }),
            };
            assert_eq!(
                create.run("watcher"),
                car_machine::compat::loads(expected).unwrap()
            );
        }
    }
}
