use car_store::Store;
use rusqlite::Connection;
use std::sync::Arc;

struct Plain;
impl car_store::session::Links for Plain {
    fn is_symlink(&self, path: &std::path::Path) -> bool {
        path.is_symlink()
    }
}

#[test]
fn a_locked_receipt_is_not_a_missing_receipt() {
    let dir = std::env::temp_dir().join(format!("car-receipts-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let store = Store::open(&dir, Arc::new(Plain)).unwrap();
    let path = dir.join("usage-answers.sqlite");
    let absent = store.queue_digest("item", None);
    assert!(!path.exists());
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TABLE answers(id TEXT)").unwrap();
    let no_table = store.queue_digest("item", None);
    let digest = "a".repeat(64);
    store.queue_digest("item", Some(&digest)).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let locked = store.queue_digest("item", None);
    db.execute_batch("ROLLBACK").unwrap();
    let found = store.queue_digest("item", None);
    let missing = store.queue_digest("other", None);
    drop(db);
    std::fs::write(dir.join("usage-answers.sqlite"), [b'x'; 8192]).unwrap();
    let damaged = store.queue_digest("item", None);
    drop(store);
    std::fs::remove_dir_all(dir).unwrap();
    assert!(locked.is_err());
    assert_eq!(damaged.unwrap(), None);
    assert_eq!(found.unwrap(), Some(digest));
    assert_eq!(missing.unwrap(), None);
    assert_eq!(absent.unwrap(), None);
    assert_eq!(no_table.unwrap(), None);
}
