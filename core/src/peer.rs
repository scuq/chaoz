//! What a device keeps for the sync with one server (F031): the version up to which the server
//! has the changes of this device, the version of the server up to which this device has its
//! changes, and the notes that the server refused, which the device shows as read-only.

use crate::{Error, ItemId, Result, Store};
use rusqlite::{OptionalExtension, params};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS peers(name TEXT PRIMARY KEY, sent INTEGER NOT NULL, got INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS read_only(note BLOB PRIMARY KEY) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS sent_attachments(peer TEXT NOT NULL, hash TEXT NOT NULL, PRIMARY KEY(peer, hash)) WITHOUT ROWID;
";

/// The versions of the sync with one server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeerState {
    /// The version of this store up to which the server has the changes of this device.
    pub sent: u64,
    /// The version of the store of the server up to which this device has its changes.
    pub got: u64,
}

impl Store {
    /// The versions of the sync with a server. A new server starts at 0 in both directions.
    pub fn peer(&self, name: &str) -> Result<PeerState> {
        Ok(self
            .db
            .prepare_cached("SELECT sent, got FROM peers WHERE name=?1")?
            .query_row([name], |r| Ok(PeerState { sent: r.get::<_, i64>(0)? as u64, got: r.get::<_, i64>(1)? as u64 }))
            .optional()?
            .unwrap_or_default())
    }

    pub fn set_peer(&mut self, name: &str, state: PeerState) -> Result<()> {
        self.db
            .prepare_cached("INSERT OR REPLACE INTO peers(name, sent, got) VALUES(?1, ?2, ?3)")?
            .execute(params![name, state.sent as i64, state.got as i64])?;
        Ok(())
    }

    /// Forgets a server, after a sign-out: the next sign-in sends and gets each change again.
    pub fn forget_peer(&mut self, name: &str) -> Result<()> {
        self.db.prepare_cached("DELETE FROM peers WHERE name=?1")?.execute([name])?;
        self.db.prepare_cached("DELETE FROM sent_attachments WHERE peer=?1")?.execute([name])?;
        self.db.execute("DELETE FROM read_only", [])?;
        Ok(())
    }

    /// True if the server has the attachment.
    pub fn attachment_sent(&self, peer: &str, hash: &str) -> Result<bool> {
        Ok(self.db.prepare_cached("SELECT 1 FROM sent_attachments WHERE peer=?1 AND hash=?2")?.query_row([peer, hash], |_| Ok(())).optional()?.is_some())
    }

    pub fn mark_attachment_sent(&mut self, peer: &str, hash: &str) -> Result<()> {
        self.db.prepare_cached("INSERT OR IGNORE INTO sent_attachments(peer, hash) VALUES(?1, ?2)")?.execute([peer, hash])?;
        Ok(())
    }

    /// Marks a note as read-only: the server refused a change of it.
    pub fn set_read_only(&mut self, note: ItemId, on: bool) -> Result<()> {
        let sql = if on { "INSERT OR IGNORE INTO read_only(note) VALUES(?1)" } else { "DELETE FROM read_only WHERE note=?1" };
        self.db.prepare_cached(sql)?.execute([note])?;
        Ok(())
    }

    /// True if the server refused a change of the note: the app does not let the user edit it.
    pub fn is_read_only(&self, note: ItemId) -> Result<bool> {
        Ok(self.db.prepare_cached("SELECT 1 FROM read_only WHERE note=?1")?.query_row([note], |_| Ok(())).optional()?.is_some())
    }

    /// Refuses a local change of an item in a read-only note. With no read-only note, one read of
    /// an empty table.
    pub(crate) fn writable(&self, item: ItemId) -> Result<()> {
        let any = self.db.prepare_cached("SELECT EXISTS(SELECT 1 FROM read_only)")?.query_row([], |r| r.get::<_, bool>(0))?;
        if !any || item.is_fixed() {
            return Ok(());
        }
        match self.home(item)? {
            Some(note) if self.is_read_only(note)? => Err(Error::ReadOnly(note)),
            _ => Ok(()),
        }
    }

    /// Removes each note, each item, and each change from the store, after a sign-out that does
    /// not keep the notes. The device id stays.
    pub fn clear_notes(&mut self) -> Result<()> {
        let tables: Vec<String> = self
            .db
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT IN ('meta', 'search') AND name NOT LIKE 'search_%' AND name NOT LIKE 'sqlite_%'")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        self.batch(|s| {
            for t in &tables {
                s.db.execute(&format!("DELETE FROM \"{t}\""), [])?;
            }
            s.db.execute("INSERT INTO search(search) VALUES('delete-all')", [])?;
            for fixed in [ItemId::ROOT, ItemId::TRASH] {
                s.db.execute("INSERT OR IGNORE INTO items(id, created, changed) VALUES(?1, 0, 0)", [fixed])?;
            }
            s.docs.clear();
            Ok(())
        })
    }
}
