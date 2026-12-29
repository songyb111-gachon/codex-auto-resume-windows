use car_machine::json::Value;
use car_store::{Store, session::Links};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct Home(pub PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
pub struct Local;
impl Links for Local {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

pub fn wal(name: &str) -> (Home, Store, rusqlite::Connection) {
    let path = std::env::temp_dir().join(format!("car-session-{name}-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let home = Home(path);
    let store = Store::open(&home.0, Arc::new(Local)).unwrap();
    let db = rusqlite::Connection::open(&store.path).unwrap();
    drop(store);
    db.execute_batch("PRAGMA journal_mode=WAL").unwrap();
    let store = Store::open(&home.0, Arc::new(Local)).unwrap();
    assert_eq!(store.pragma("journal_mode").unwrap(), Value::lit("wal"));
    (home, store, db)
}
