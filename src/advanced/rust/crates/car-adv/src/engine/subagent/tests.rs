//! When every subagent of a conversation is known to have ended.

use super::*;
use crate::codex::lineage::CHILDREN_LIMIT;

fn child(status: &str) -> Child {
    Child {
        thread_id: "0a1b2c3d-0001-7000-8000-00000000000b".into(),
        turn_id: Value::Null,
        status: Value::from(status),
        category: Value::Null,
    }
}

#[test]
fn more_subagents_than_are_read_are_not_all_known() {
    let mut children = vec![child("completed"); CHILDREN_LIMIT];
    assert!(children_read_cleanly(&children));
    children.push(child("completed"));
    assert!(!children_read_cleanly(&children));
}

#[test]
fn one_status_nobody_knows_is_enough() {
    let mut children = vec![child("completed"); 30];
    children[29] = child("a-later-codexs-word");
    assert!(!children_read_cleanly(&children));
}
