use super::*;

#[test]
fn a_marker_needs_its_own_turn_position_on_each_side() {
    let row = |n: Value| Map::from([("turn_id".into(), "t".into()), ("ordinal".into(), n)]);
    let turns = (vec![row(Value::Float(2.5))], vec![row(38.into())]);
    let compare = |a, b| marker_comparison(&[row(a)], &[row(b)], Some(&turns));
    assert!(compare(Value::Float(2.5), 38.into()));
    assert!(!compare(Value::Float(3.5), 38.into()));
    assert!(!compare(Value::Float(2.5), 39.into()));
    assert!(!compare(Value::Null, 38.into()));
}

#[test]
fn measured_markers_keep_the_provisional_position() {
    let db = Connection::open_in_memory().unwrap();
    let marker = "[codex-auto-resume:0123456789abcdef]";
    db.execute_batch(r#"CREATE TABLE thread_turns(thread_id,turn_id,status,rollout_ordinal,first_user_item_id);
        CREATE TABLE thread_items(thread_id,turn_id,item_type,item_id,item_json);
        INSERT INTO thread_turns VALUES('a','00000000-0000-7000-9000-000000000001','completed',2.5,'u');
        INSERT INTO thread_items VALUES('a','00000000-0000-7000-9000-000000000001','userMessage','u',
        '{"type":"userMessage","id":"u","content":[{"type":"text","text":"[codex-auto-resume:0123456789abcdef]"}]}');"#).unwrap();
    let turns = later(&db, "a", 1, marker).unwrap();
    let rows = marked(&db, "a", marker).unwrap();
    assert_eq!(rows[0]["ordinal"], turns[0]["ordinal"]);
}
