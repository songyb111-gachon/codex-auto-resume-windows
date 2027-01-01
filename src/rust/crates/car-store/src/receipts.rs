//! The receipts of what was put into Codex's queue, in a small file beside the state.
use crate::errors::Result;
use crate::session::connect;
use rusqlite::{Connection, OpenFlags, OptionalExtension};

/// Whether SQLite says that the file is damaged, which no later look changes.
fn lost(error: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(
        error.sqlite_error_code(),
        Some(DatabaseCorrupt | NotADatabase)
    )
}

impl crate::Store {
    /// A bounded receipt for the words sent, never the words. This is outside
    /// the versioned state so older readers can still open it unchanged.
    pub fn queue_digest(&self, id: &str, save: Option<&str>) -> Result<Option<String>> {
        let path = self.receipts()?;
        let mut db = if save.is_some() {
            connect(&path)?
        } else {
            if matches!(path.try_exists(), Ok(false)) {
                return Ok(None);
            }
            Connection::open_with_flags(
                car_machine::files::extended(&path),
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?
        };
        db.busy_timeout(std::time::Duration::ZERO)?;
        if let Some(hash) = save {
            db.execute_batch("PRAGMA trusted_schema=OFF")?;
            let tx = db.transaction()?;
            tx.execute_batch("CREATE TABLE IF NOT EXISTS queued_words (id TEXT PRIMARY KEY, digest TEXT NOT NULL)")?;
            tx.execute(
                "INSERT OR REPLACE INTO queued_words VALUES (?,?)",
                [id, hash],
            )?;
            tx.execute_batch("DELETE FROM queued_words WHERE rowid <= (SELECT max(rowid)-1024 FROM queued_words)")?;
            tx.commit()?;
            return Ok(None);
        }
        let kept = (|| {
            db.execute_batch("PRAGMA trusted_schema=OFF")?;
            // Usage answers may have created the file before any queue receipt was kept.
            if !db
                .prepare("SELECT 1 FROM sqlite_master WHERE name='queued_words'")?
                .exists([])?
            {
                return Ok(None);
            }
            db.query_row("SELECT digest FROM queued_words WHERE id=?", [id], |r| {
                r.get(0)
            })
            .optional()
        })();
        match kept {
            // A file in use is asked again. A damaged one has lost its receipts for good, and an order that says stop
            // does not wait for it.
            Err(error) if lost(&error) => Ok(None),
            kept => Ok(kept?),
        }
    }
}
