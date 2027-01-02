//! A second press of a card's cancel tells a recovery that is still being taken back from one that is over.
use car_machine::json::{Value, from_str};
use car_surface::notifier::{Activation, activate};
use car_surface::seam::{CardControl, Raised};
use car_surface::speech::Speech;
use std::cell::RefCell;

struct Asked(&'static str);

impl CardControl for Asked {
    fn cancel_interruption(&self, _id: &str, _actor: &str) -> Result<Value, Raised> {
        Ok(from_str(self.0).unwrap())
    }
    fn stop_power_countdown(&self, _nonce: &str, _actor: &str) -> Result<Value, Raised> {
        unreachable!()
    }
}

#[test]
fn a_second_press_says_whether_it_is_over() {
    let uri = car_surface::notice_uris::cancel_uri(&Value::from("a".repeat(64)));
    for (reply, word, why) in [
        (
            r#"{"thread_id":"t","changed":false,"effects":{},"withdrawing":true}"#,
            "withdrawing",
            "still being taken back",
        ),
        (
            r#"{"thread_id":"t","changed":false,"effects":{}}"#,
            "already_finished",
            "already finished",
        ),
    ] {
        let lines = RefCell::new(vec![]);
        let log = |line: &str| {
            lines.borrow_mut().push(line.to_owned());
            Ok(())
        };
        let with = Activation {
            control: Some(&Asked(reply)),
            announce: Some(&|_| panic!("nothing changed, so nothing is announced")),
            open_dashboard: None,
            open_link: None,
            open_chat: None,
            log: Some(&log),
            stay: Value::Array(vec![]),
        };
        let speech = Speech::new("en", &car_platform::localclock::Crt);
        assert_eq!(
            activate(&speech, &Value::from(uri.as_str()), &with),
            Ok(word.into())
        );
        let said = lines.borrow();
        assert!(said.len() == 1 && said[0].contains(why), "{said:?}");
    }
}
