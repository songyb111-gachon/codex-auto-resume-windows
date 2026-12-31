//! One read that fails between the list of what is on its way and the look for it changes nothing of how it is looked for.
use super::own_home::chat;
use super::saved_home::{On, drive};
use super::*;
use car_adv::capabilities::Said;
use car_adv_codex::codex::inuse;
use car_policy::plug::{Alternative, Point};

fn proof(runtime: &Runtime, record: &Value) -> Option<Alternative> {
    match runtime.ask(Point::Delivery, &[record]) {
        Ok(Said::Word(word)) => Some(word),
        _ => None,
    }
}

#[test]
fn a_chat_message_on_its_way_keeps_its_proof_while_its_row_cannot_be_read() {
    scratch("unread-chat", &["codex_chat"], |runtime| {
        drive(runtime, "First");
        chat(runtime, "without a mark");
        let offered = core_takes(runtime, &On).unwrap();
        let row = offered[0].clone().into_object().unwrap();
        core_asks(runtime, &row, &["claim", "launch"]);
        let watched = core_takes(runtime, &On).unwrap();
        assert_eq!(watched.len(), 1);
        assert_eq!(proof(runtime, &watched[0]), Some(Alternative::ClientId));
        let other = rusqlite::Connection::open(&runtime.state.path).unwrap();
        let rename = |from: &str, to: &str| {
            let sql = format!("ALTER TABLE {from} RENAME TO {to}");
            other.execute_batch(&sql).unwrap();
        };
        rename("chat_messages", "chat_messages_away");
        assert_eq!(proof(runtime, &watched[0]), Some(Alternative::ClientId));
        rename("chat_messages_away", "chat_messages");
        // Another's is not taken for the chat's.
        let mut stranger = watched[0].clone().into_object().unwrap();
        stranger.insert("record_id".into(), text(&"f".repeat(64)));
        assert_eq!(proof(runtime, &Value::Object(stranger)), None);
        inuse::forget(&runtime.paths.home);
    });
}
