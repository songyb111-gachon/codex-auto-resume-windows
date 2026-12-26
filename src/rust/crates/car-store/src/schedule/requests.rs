//! Usage requests have a wall time for freshness and a separate identity for acknowledgement.
//! Keep the latter with the answer in one SQLite commit, without changing the state schema.
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use car_machine::{hash, pyfile};
use rusqlite::Connection;

use super::{USAGE_BY_RESCAN, USAGE_BY_RETRY, read_ascii};
use crate::{Error, Result, Store};

pub(super) fn unique() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        std::process::id(),
        crate::session::wall_clock().to_bits(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

// Writers and consumers exclude one another only for publication or comparison and removal.
// Windows releases the lock on process exit, including an interrupted write.
pub(super) fn lock(path: &Path) -> std::io::Result<std::fs::File> {
    let lock = path.with_extension("lock");
    if lock.is_symlink() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    crate::session::publication_lock(&lock)
}

pub(crate) struct Request {
    pub(super) key: String,
    pub(super) source: &'static str,
    pub(super) at: f64,
    fingerprint: String,
}

impl Request {
    pub(super) fn read(path: &Path, key: &str) -> Option<Self> {
        let bytes = read_ascii(path)?;
        let source = if car_machine::pytext::split(&bytes).nth(1) == Some(USAGE_BY_RESCAN) {
            USAGE_BY_RESCAN
        } else {
            USAGE_BY_RETRY
        };
        let at = car_machine::pytext::split(&bytes)
            .next()
            .and_then(|word| car_machine::pytext::float_from_text(word).ok())
            .unwrap_or(0.0);
        Some(Self {
            at,
            key: key.into(),
            source,
            fingerprint: hash::hex(&hash::sha256(bytes.as_bytes())),
        })
    }

    pub(super) fn take(&self, store: &Store) {
        if let Some(path) = store.usage_request(&self.key)
            && let Ok(_lock) = lock(&path)
            && let Some(current) = Self::read(&path, &self.key)
            && current.fingerprint == self.fingerprint
        {
            let _ = pyfile::unlink(path);
        }
    }
}

impl Store {
    pub(super) fn standing(&self, key: &str) -> Option<Request> {
        Request::read(&self.usage_request(key)?, key)
    }

    pub(super) fn observed(&self, key: &str) -> Option<Request> {
        self.usage_request_seen
            .borrow_mut()
            .take()
            .filter(|request| request.key == key)
            .or_else(|| self.standing(key))
    }

    fn receipts(&self) -> Result<std::path::PathBuf> {
        let path = self.state_dir.join("usage-answers.sqlite");
        if self.links.is_name_surrogate(&path) {
            return Err(Error::store("State paths must not be symbolic links"));
        }
        Ok(path)
    }

    pub(super) fn answered(&self, request: &Request) -> Result<bool> {
        let path = self.receipts()?;
        if !path.exists() {
            return Ok(false);
        }
        let db = crate::session::connect(&path)?;
        db.execute_batch("PRAGMA trusted_schema=OFF")?;
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM answers WHERE id=? AND token=?)",
            [&request.key, &request.fingerprint],
            |row| row.get(0),
        )?)
    }

    /// One receipt per recovery. The state and receipts use SQLite's rollback
    /// journal, so an interruption leaves both writes or neither.
    pub(super) fn answer<T: Default>(
        &self,
        request: Option<&Request>,
        write: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        let Some(request) = request else {
            return self.transaction(write);
        };
        let path = self.receipts()?;
        if !path.exists() {
            crate::session::connect(&path)?;
        }
        let db = self.open_connection()?;
        let path = pyfile::extended(&path);
        let name = path
            .to_str()
            .ok_or_else(|| Error::store("Invalid state path"))?;
        db.execute("ATTACH DATABASE ? AS receipts", [name])?;
        let result = self.transaction(|db| {
            db.execute_batch("CREATE TABLE IF NOT EXISTS receipts.answers (id TEXT PRIMARY KEY, token TEXT NOT NULL)")?;
            let changed = db.execute(
                "INSERT INTO receipts.answers VALUES (?,?) ON CONFLICT(id) DO UPDATE SET token=excluded.token WHERE token<>excluded.token",
                [&request.key, &request.fingerprint],
            )?;
            if changed == 0 {
                return Ok(T::default());
            }
            write(db)
        });
        db.execute_batch("DETACH DATABASE receipts")?;
        let answer = result?;
        request.take(self);
        Ok(answer)
    }
}
