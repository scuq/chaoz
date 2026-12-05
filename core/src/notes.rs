//! The notes by filter, the tags of the notes, and the pin and archive fields (F024).
//!
//! - Pin and archive are fields of a note with a stamp each: the newest write wins (ADR-004).
//! - Tags and open tasks are derived from the text on each save that changes it, as the search
//!   chunks are. They are a cache: the store can build them again from the text, and sync never
//!   sends them (ADR-002).
//! - A tag or a task in an item of an outline counts for its note.

use crate::hlc::{Stamp, wall_ms};
use crate::{ItemId, Result, Store, markdown};
use rusqlite::{Connection, OptionalExtension, params};

/// A field of a note that is on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Flag {
    /// Pinned notes come first in each list.
    Pinned = 0,
    /// Archived notes show only in the archive.
    Archived = 1,
}

/// A view of the notes for the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteFilter {
    /// The notes that are not archived.
    All,
    /// Notes without a tag.
    Untagged,
    /// Notes with an open task: a task item, or a "- [ ]" line in a text.
    Todo,
    /// Notes changed at or after this wall time in milliseconds, for example since midnight.
    ChangedSince(u64),
    Pinned,
    Archived,
    /// The notes in the trash.
    Trash,
    /// Notes with this tag or a tag below it: "area" also gives "area/project". Case is ignored.
    Tag(String),
}

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS flags(item INTEGER NOT NULL, flag INTEGER NOT NULL, value INTEGER NOT NULL,
    ts INTEGER NOT NULL, dev INTEGER NOT NULL, PRIMARY KEY(item, flag)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS tags(tag TEXT NOT NULL COLLATE NOCASE, item INTEGER NOT NULL,
    PRIMARY KEY(tag, item)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS tags_item ON tags(item);
CREATE TABLE IF NOT EXISTS open_tasks(item INTEGER PRIMARY KEY) WITHOUT ROWID;
";

/// The note of each item of `items` (a query of rowids), as the CTE `note(id)`.
const NOTES_OF: &str = "
WITH RECURSIVE up(id, parent) AS (
    SELECT i.id, i.parent FROM items i WHERE i.rowid IN (ITEMS)
    UNION ALL
    SELECT p.id, p.parent FROM up JOIN items p ON p.id = up.parent
    WHERE up.parent <> x'00000000000000000000000000000000'),
note(id) AS (SELECT DISTINCT id FROM up WHERE parent = x'00000000000000000000000000000000')";

/// The items with the tag `?2` or a tag below it.
const TAGGED: &str = "SELECT item FROM tags WHERE tag = ?2 OR lower(substr(tag, 1, length(?2) + 1)) = lower(?2) || '/'";

/// Writes the tags and the open-task mark of an item from its text.
pub(crate) fn derive(db: &Connection, rowid: i64, text: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM tags WHERE item=?1")?.execute([rowid])?;
    let mut ins = db.prepare_cached("INSERT OR IGNORE INTO tags(tag, item) VALUES(?1, ?2)")?;
    for t in markdown::tags(text) {
        ins.execute(params![t, rowid])?;
    }
    if markdown::has_open_task(text) {
        db.prepare_cached("INSERT OR IGNORE INTO open_tasks(item) VALUES(?1)")?.execute([rowid])?;
    } else {
        db.prepare_cached("DELETE FROM open_tasks WHERE item=?1")?.execute([rowid])?;
    }
    Ok(())
}

/// Builds the tags and open tasks of each item once, for a store from before F024.
pub(crate) fn backfill(db: &Connection) -> Result<()> {
    let done: Option<i64> = db.query_row("SELECT value FROM meta WHERE key='derived'", [], |r| r.get(0)).optional()?;
    if done.is_some() {
        return Ok(());
    }
    db.execute_batch("BEGIN IMMEDIATE")?;
    let r = (|| -> Result<()> {
        let texts: Vec<(i64, String)> = db
            .prepare("SELECT item, group_concat(text, '') FROM (SELECT item, text FROM chunks ORDER BY item, start) GROUP BY item")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (rowid, text) in texts {
            derive(db, rowid, &text)?;
        }
        db.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('derived', 1)", [])?;
        Ok(())
    })();
    db.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
    r
}

impl Store {
    /// Sets a field of a note.
    pub fn set_flag(&mut self, id: ItemId, flag: Flag, on: bool) -> Result<()> {
        self.batch(|s| {
            let rowid = s.rowid(id)?;
            let stamp = s.hlc.now();
            s.db.prepare_cached(
                "INSERT INTO flags(item, flag, value, ts, dev) VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(item, flag) DO UPDATE SET value=?3, ts=?4, dev=?5",
            )?
            .execute(params![rowid, flag as u8, on, stamp.ts as i64, stamp.dev as i64])?;
            Ok(())
        })
    }

    /// A field of a note and the stamp of its last change; off with a zero stamp if never set.
    pub fn flag(&self, id: ItemId, flag: Flag) -> Result<(bool, Stamp)> {
        let rowid = self.rowid(id)?;
        Ok(self
            .db
            .prepare_cached("SELECT value, ts, dev FROM flags WHERE item=?1 AND flag=?2")?
            .query_row(params![rowid, flag as u8], |r| {
                Ok((r.get(0)?, Stamp { ts: r.get::<_, i64>(1)? as u64, dev: r.get::<_, i64>(2)? as u64 }))
            })
            .optional()?
            .unwrap_or((false, Stamp { ts: 0, dev: 0 })))
    }

    /// Merges a field from another device: the newest write wins. True if it changed the note.
    pub fn merge_flag(&mut self, id: ItemId, flag: Flag, on: bool, stamp: Stamp) -> Result<bool> {
        self.hlc.check(stamp.ts)?;
        let n = self.batch(|s| {
            s.ensure_row(id, wall_ms(stamp.ts) as i64)?;
            let rowid = s.rowid(id)?;
            Ok(s.db
                .prepare_cached(
                    "INSERT INTO flags(item, flag, value, ts, dev) VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(item, flag) DO UPDATE SET value=?3, ts=?4, dev=?5
                     WHERE ts < ?4 OR (ts = ?4 AND dev < ?5)",
                )?
                .execute(params![rowid, flag as u8, on, stamp.ts as i64, stamp.dev as i64])?)
        })?;
        self.hlc.observe(stamp.ts);
        Ok(n > 0)
    }

    /// The notes of a filter, pinned notes first, then the newest change first.
    pub fn notes(&self, filter: &NoteFilter, limit: usize) -> Result<Vec<ItemId>> {
        let root = "x'00000000000000000000000000000000'";
        let trash = format!("x'{}'", hex(ItemId::TRASH));
        let (with, cond, parent) = match filter {
            NoteFilter::All => ("", "coalesce(a.value, 0) = 0".to_string(), root.to_string()),
            NoteFilter::Pinned => ("", "p.value = 1 AND coalesce(a.value, 0) = 0".to_string(), root.to_string()),
            NoteFilter::Archived => ("", "a.value = 1".to_string(), root.to_string()),
            NoteFilter::ChangedSince(_) => ("", "coalesce(a.value, 0) = 0 AND i.changed >= ?2".to_string(), root.to_string()),
            NoteFilter::Trash => ("", "1".to_string(), trash),
            NoteFilter::Tag(_) => (TAGGED, "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM note)".to_string(), root.to_string()),
            NoteFilter::Untagged => (
                "SELECT item FROM tags",
                "coalesce(a.value, 0) = 0 AND i.id NOT IN (SELECT id FROM note)".to_string(),
                root.to_string(),
            ),
            NoteFilter::Todo => (
                "SELECT item FROM open_tasks UNION SELECT rowid FROM items WHERE state = 1 AND state_ts > 0",
                "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM note)".to_string(),
                root.to_string(),
            ),
        };
        let cte = if with.is_empty() { String::new() } else { NOTES_OF.replace("ITEMS", with) };
        let sql = format!(
            "{cte} SELECT i.id FROM items i
             LEFT JOIN flags p ON p.item = i.rowid AND p.flag = 0
             LEFT JOIN flags a ON a.item = i.rowid AND a.flag = 1
             WHERE i.parent = {parent} AND {cond}
             ORDER BY coalesce(p.value, 0) DESC, i.changed DESC LIMIT ?1"
        );
        let mut st = self.db.prepare_cached(&sql)?;
        let limit = limit as i64;
        let rows = match filter {
            NoteFilter::ChangedSince(ms) => st.query_map(params![limit, *ms as i64], |r| r.get(0))?.collect(),
            NoteFilter::Tag(t) => st.query_map(params![limit, t], |r| r.get(0))?.collect(),
            _ => st.query_map(params![limit], |r| r.get(0))?.collect::<rusqlite::Result<Vec<ItemId>>>(),
        };
        Ok(rows?)
    }

    /// Each tag of the notes that are not archived or in the trash, with the number of notes that
    /// have it, sorted by name (case ignored).
    pub fn tags(&self) -> Result<Vec<(String, u32)>> {
        let mut st = self.db.prepare_cached(
            "WITH RECURSIVE up(tag, id, parent) AS (
                 SELECT t.tag, i.id, i.parent FROM tags t JOIN items i ON i.rowid = t.item
                 UNION
                 SELECT up.tag, p.id, p.parent FROM up JOIN items p ON p.id = up.parent
                 WHERE up.parent <> x'00000000000000000000000000000000')
             SELECT min(up.tag), count(DISTINCT up.id) FROM up JOIN items n ON n.id = up.id
             LEFT JOIN flags a ON a.item = n.rowid AND a.flag = 1
             WHERE up.parent = x'00000000000000000000000000000000' AND coalesce(a.value, 0) = 0
             GROUP BY up.tag COLLATE NOCASE ORDER BY up.tag COLLATE NOCASE",
        )?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u32)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
}

fn hex(id: ItemId) -> String {
    id.0.iter().map(|b| format!("{b:02x}")).collect()
}
