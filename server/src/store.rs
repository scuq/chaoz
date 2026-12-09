//! The data of the server on the disk (ADR-027, ADR-031): the central SQLite database that
//! SQLCipher encrypts as a whole, and attachment files that are each sealed with a key of their
//! own. The notes of each user are in a store of their own (`sync`).

use crate::keys::{self, KEY_LEN, MasterKey};
use crate::{Error, Result};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const DB_FILE: &str = "server.db";
const BLOB_DIR: &str = "blobs";

/// One entry of the audit log. It never holds note content.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct AuditEntry {
    pub at_ms: i64,
    /// Who did it: "server", an account, or an endpoint.
    pub actor: String,
    /// The client address, or empty.
    pub addr: String,
    pub action: String,
    pub detail: String,
}

/// The store of one server.
pub struct Store {
    db: Mutex<Connection>,
    dir: PathBuf,
    /// The counts of the connection log that wait for the database.
    pending: Mutex<crate::connections::Pending>,
}

impl Store {
    /// Opens the store in the data directory, and makes it at the first start. A wrong master
    /// key gives an error and changes nothing.
    pub fn open(dir: &Path, master: &MasterKey) -> Result<Self> {
        std::fs::create_dir_all(dir.join(BLOB_DIR))?;
        let db = Connection::open(dir.join(DB_FILE))?;
        set_key(&db, "key", &master.derive("database"))?;
        db.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
            .map_err(|_| Error::Store("cannot open the database: wrong master key, or a damaged file".into()))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS audit (
                 id INTEGER PRIMARY KEY,
                 at_ms INTEGER NOT NULL,
                 actor TEXT NOT NULL,
                 addr TEXT NOT NULL,
                 action TEXT NOT NULL,
                 detail TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS blobs (
                 id TEXT PRIMARY KEY,
                 key BLOB NOT NULL,
                 size INTEGER NOT NULL,
                 created_ms INTEGER NOT NULL) WITHOUT ROWID;",
        )?;
        db.execute_batch(crate::accounts::SCHEMA)?;
        crate::accounts::migrate(&db)?;
        db.execute_batch(crate::oauth::SCHEMA)?;
        db.execute_batch(crate::sync::SCHEMA)?;
        db.execute_batch(crate::attach::SCHEMA)?;
        db.execute_batch(crate::share::SCHEMA)?;
        db.execute_batch(crate::mcp::SCHEMA)?;
        crate::mcp::migrate(&db)?;
        db.execute_batch(crate::connections::SCHEMA)?;
        Ok(Self { db: Mutex::new(db), dir: dir.to_path_buf(), pending: Mutex::default() })
    }

    pub(crate) fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn pending(&self) -> std::sync::MutexGuard<'_, crate::connections::Pending> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adds an entry to the audit log. `detail` must not hold note content.
    pub fn audit(&self, actor: &str, addr: &str, action: &str, detail: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO audit (at_ms, actor, addr, action, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now_ms(), actor, addr, action, detail],
        )?;
        Ok(())
    }

    /// The newest entries of the audit log, the newest first.
    pub fn audit_log(&self, limit: u32) -> Result<Vec<AuditEntry>> {
        let db = self.db();
        let mut q = db.prepare("SELECT at_ms, actor, addr, action, detail FROM audit ORDER BY id DESC LIMIT ?1")?;
        let rows = q.query_map([limit], |r| {
            Ok(AuditEntry { at_ms: r.get(0)?, actor: r.get(1)?, addr: r.get(2)?, action: r.get(3)?, detail: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The newest entries of one actor, the newest first: the activity of an account.
    pub fn audit_for(&self, actor: &str, limit: u32) -> Result<Vec<AuditEntry>> {
        let db = self.db();
        let mut q =
            db.prepare("SELECT at_ms, actor, addr, action, detail FROM audit WHERE actor = ?1 ORDER BY id DESC LIMIT ?2")?;
        let rows = q.query_map(params![actor, limit], |r| {
            Ok(AuditEntry { at_ms: r.get(0)?, actor: r.get(1)?, addr: r.get(2)?, action: r.get(3)?, detail: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps the bytes of an attachment as a sealed file and gives its id.
    pub fn put_blob(&self, data: &[u8]) -> Result<String> {
        let id = hex::encode(keys::random::<16>()?);
        let key: [u8; KEY_LEN] = keys::random()?;
        let path = self.blob_path(&id);
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, keys::seal(&key, data)?)?;
        std::fs::rename(&tmp, &path)?;
        self.db().execute(
            "INSERT INTO blobs (id, key, size, created_ms) VALUES (?1, ?2, ?3, ?4)",
            params![id, key.as_slice(), data.len() as i64, now_ms()],
        )?;
        Ok(id)
    }

    /// The bytes of an attachment; None if there is no such id.
    pub fn get_blob(&self, id: &str) -> Result<Option<Vec<u8>>> {
        let key: Option<Vec<u8>> =
            self.db().query_row("SELECT key FROM blobs WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        let Some(key) = key else { return Ok(None) };
        let key: [u8; KEY_LEN] = key.try_into().map_err(|_| Error::Store("an attachment key has a wrong length".into()))?;
        Ok(Some(keys::open(&key, &std::fs::read(self.blob_path(id))?)?))
    }

    /// Removes an attachment. True if it was there.
    pub fn delete_blob(&self, id: &str) -> Result<bool> {
        let n = self.db().execute("DELETE FROM blobs WHERE id = ?1", [id])?;
        if n > 0 {
            let _ = std::fs::remove_file(self.blob_path(id));
        }
        Ok(n > 0)
    }

    fn blob_path(&self, id: &str) -> PathBuf {
        self.dir.join(BLOB_DIR).join(id)
    }

    /// Encrypts the database with a new master key. The attachment keys are in the database, so
    /// the attachment files stay as they are.
    pub fn rekey(&self, new: &MasterKey) -> Result<()> {
        let db = self.db();
        // SQLCipher writes each page again: one file, with no write-ahead log, for the time.
        db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode = DELETE;")?;
        set_key(&db, "rekey", &new.derive("database"))?;
        db.execute_batch("PRAGMA journal_mode = WAL;")?;
        Ok(())
    }

    /// Writes a consistent copy of the database and the attachments to an empty directory. The
    /// copy is encrypted with the same master key.
    pub fn backup(&self, dest: &Path) -> Result<()> {
        std::fs::create_dir_all(dest.join(BLOB_DIR))?;
        let target = dest.join(DB_FILE);
        if target.exists() {
            return Err(Error::Store(format!("{} is there already", target.display())));
        }
        // The lock stays for the copy of the files, so that the database and the files agree.
        let db = self.db();
        db.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;
        for entry in std::fs::read_dir(self.dir.join(BLOB_DIR))? {
            let entry = entry?;
            if entry.path().extension().is_some_and(|e| e == "tmp") {
                continue;
            }
            std::fs::copy(entry.path(), dest.join(BLOB_DIR).join(entry.file_name()))?;
        }
        Ok(())
    }
}

/// Gives SQLCipher a raw key of 32 bytes, with `PRAGMA key` or `PRAGMA rekey`.
pub(crate) fn set_key(db: &Connection, pragma: &str, key: &[u8; KEY_LEN]) -> Result<()> {
    db.pragma_update(None, pragma, format!("x'{}'", hex::encode(key)))?;
    Ok(())
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
