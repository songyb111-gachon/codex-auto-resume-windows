//! What SQLite holds in this process, by its own counter: one number for the watcher's number line (car-watcher
//! `numbers`, v0.6.28). Nothing of any database is read.

/// The bytes every connection of this process holds together (`sqlite3_memory_used`), or None where SQLite counts none:
/// the watcher always has its state open, so a 0 there is no reading.
pub fn held() -> Option<u64> {
    // SAFETY: no argument; SQLite's own counter.
    let used = unsafe { rusqlite::ffi::sqlite3_memory_used() };
    u64::try_from(used).ok().filter(|used| *used > 0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_open_connection_is_counted() {
        let connection = rusqlite::Connection::open_in_memory().expect("a database");
        connection
            .execute_batch("CREATE TABLE t (x); INSERT INTO t VALUES (1)")
            .expect("a table");
        assert!(super::held().is_some_and(|bytes| bytes > 1024));
    }
}
