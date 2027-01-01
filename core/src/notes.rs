//! The notes by filter, the tags of the notes, and the pin and archive fields (F024).
//!
//! - Pin, archive, and the place in the list are personal data of one user (ADR-029). Each has a
//!   stamp: the newest write wins (ADR-004). They are not part of a note batch: they sync
//!   between the devices of one user in a personal batch.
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

/// One value of the personal data of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersonalValue {
    Flag(Flag, bool),
    /// The place of the note in the list of the user: an order key (`keys::between`).
    Place(String),
}

/// One write of personal data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonalOp {
    pub note: ItemId,
    pub value: PersonalValue,
    pub stamp: Stamp,
}

/// The personal data that changed after a version of the store. It goes only to the devices of
/// the same user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersonalBatch {
    /// The batch has the changes after this version of the store that made it.
    pub since: u64,
    /// The version of the store that made the batch. The next export starts here.
    pub version: u64,
    pub ops: Vec<PersonalOp>,
}

/// A view of the notes for the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteFilter {
    /// The notes that are not archived.
    All,
    /// Notes without a tag.
    Untagged,
    /// Notes with an open task of the user: a task item, or a "- [ ]" line in a text, that does
    /// not start with @ai (ADR-047).
    Todo,
    /// Notes with an open task of an agent: a task item or a "- [ ]" line that starts with @ai.
    AiTodo,
    /// Notes changed at or after this wall time in milliseconds, for example since midnight.
    ChangedSince(u64),
    Pinned,
    Archived,
    /// The notes in the trash.
    Trash,
    /// Notes with this tag or a tag below it: "area" also gives "area/project". Case is ignored.
    Tag(String),
    /// Notes that the user shares, or that a different user shares with the user (F033).
    Shared,
    /// AI memory notes: notes with the tag `ai-memory` or a tag below it (ADR-044). The other
    /// filters, except Archived and Trash, leave them out unless the caller asks for them.
    Memory,
    /// Game data notes of nyx24: notes with the tag `nyx24` or a tag below it (ADR-050). The
    /// other filters, except Archived and Trash, leave them out unless the caller asks for them.
    GameData,
}

/// A reminder of an open task (ADR-047).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub note: ItemId,
    /// The item with the task: the note for a task line of a text note.
    pub item: ItemId,
    /// "YYYY-MM-DD HH:MM" in local time.
    pub at: String,
    /// The text of the task without the box and the mark.
    pub text: String,
}

/// The tag of an AI memory note (ADR-044).
pub const MEMORY_TAG: &str = "ai-memory";

/// The tag of a game data note of nyx24 (ADR-050).
pub const GAME_TAG: &str = "nyx24";

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS flags(item INTEGER NOT NULL, flag INTEGER NOT NULL, value INTEGER NOT NULL,
    ts INTEGER NOT NULL, dev INTEGER NOT NULL, seq INTEGER NOT NULL DEFAULT 1, PRIMARY KEY(item, flag)) WITHOUT ROWID;
-- The place of a note in the list of one user: an order key.
CREATE TABLE IF NOT EXISTS places(item INTEGER PRIMARY KEY, key TEXT NOT NULL,
    ts INTEGER NOT NULL, dev INTEGER NOT NULL, seq INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS tags(tag TEXT NOT NULL COLLATE NOCASE, item INTEGER NOT NULL,
    PRIMARY KEY(tag, item)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS tags_item ON tags(item);
-- kind: the bits markdown::TASK_HUMAN, TASK_AI and ITEM_AI of the text of the item (ADR-047).
CREATE TABLE IF NOT EXISTS open_tasks(item INTEGER PRIMARY KEY, kind INTEGER NOT NULL DEFAULT 1) WITHOUT ROWID;
-- The reminders of the open tasks of an item (ADR-047): at is 'YYYY-MM-DD HH:MM' in local time;
-- line 1 for a task line of the text, 0 for the item itself while it is an open task.
CREATE TABLE IF NOT EXISTS reminders(item INTEGER NOT NULL, at TEXT NOT NULL, line INTEGER NOT NULL, text TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS reminders_item ON reminders(item);
CREATE INDEX IF NOT EXISTS reminders_at ON reminders(at);
";

/// The note of each item of `items` (a query of rowids), as the CTE `note(id)`.
const NOTES_OF: &str = "
WITH RECURSIVE up(id, parent) AS (
    SELECT i.id, i.parent FROM items i WHERE i.rowid IN (ITEMS)
    UNION ALL
    SELECT p.id, p.parent FROM up JOIN items p ON p.id = up.parent
    WHERE up.parent <> x'00000000000000000000000000000000'),
note(id) AS (SELECT DISTINCT id FROM up WHERE parent = x'00000000000000000000000000000000')";

/// The AI memory notes, as the CTEs `mup` and `memory(id)` (ADR-044).
const MEMORY_OF: &str = "
mup(id, parent) AS (
    SELECT i.id, i.parent FROM items i WHERE i.rowid IN (
        SELECT item FROM tags WHERE tag = 'ai-memory' OR (tag > 'ai-memory/' AND tag < 'ai-memory0'))
    UNION ALL
    SELECT p.id, p.parent FROM mup JOIN items p ON p.id = mup.parent
    WHERE mup.parent <> x'00000000000000000000000000000000'),
memory(id) AS (SELECT DISTINCT id FROM mup WHERE parent = x'00000000000000000000000000000000')";

/// The game data notes of nyx24, as the CTEs `gup` and `game(id)` (ADR-050).
const GAME_OF: &str = "
gup(id, parent) AS (
    SELECT i.id, i.parent FROM items i WHERE i.rowid IN (
        SELECT item FROM tags WHERE tag = 'nyx24' OR (tag > 'nyx24/' AND tag < 'nyx240'))
    UNION ALL
    SELECT p.id, p.parent FROM gup JOIN items p ON p.id = gup.parent
    WHERE gup.parent <> x'00000000000000000000000000000000'),
game(id) AS (SELECT DISTINCT id FROM gup WHERE parent = x'00000000000000000000000000000000')";

/// The items with the tag `?2` or a tag below it.
const TAGGED: &str = "SELECT item FROM tags WHERE tag = ?2 OR lower(substr(tag, 1, length(?2) + 1)) = lower(?2) || '/'";

/// Writes the tags and the open-task mark of an item from its text.
pub(crate) fn derive(db: &Connection, rowid: i64, text: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM tags WHERE item=?1")?.execute([rowid])?;
    let mut ins = db.prepare_cached("INSERT OR IGNORE INTO tags(tag, item) VALUES(?1, ?2)")?;
    for t in markdown::tags(text) {
        ins.execute(params![t, rowid])?;
    }
    db.prepare_cached("DELETE FROM reminders WHERE item=?1")?.execute([rowid])?;
    let mut rem = db.prepare_cached("INSERT INTO reminders(item, at, line, text) VALUES(?1, ?2, ?3, ?4)")?;
    for r in markdown::reminders(text) {
        rem.execute(params![rowid, r.at, r.line, r.text])?;
    }
    let kinds = markdown::task_kinds(text);
    if kinds != 0 {
        db.prepare_cached("INSERT OR REPLACE INTO open_tasks(item, kind) VALUES(?1, ?2)")?.execute(params![rowid, kinds])?;
    } else {
        db.prepare_cached("DELETE FROM open_tasks WHERE item=?1")?.execute([rowid])?;
    }
    Ok(())
}

/// The version of the rules for tags and open tasks. A store with a lower meta value 'derived'
/// derives them again at open: 1 = F024, 2 = colour codes are not tags (ADR-046), 3 = the kind of
/// each open task, 4 = reminders (ADR-047).
pub(crate) const DERIVED: i64 = 4;

/// Builds the tags and open tasks of each item again, for a store from before F024 or with older
/// tag rules (meta 'derived' lower than DERIVED).
pub(crate) fn backfill(db: &Connection) -> Result<()> {
    let done: Option<i64> = db.query_row("SELECT value FROM meta WHERE key='derived'", [], |r| r.get(0)).optional()?;
    if done.is_some_and(|v| v >= DERIVED) {
        return Ok(());
    }
    db.execute_batch("BEGIN IMMEDIATE")?;
    let r = (|| -> Result<()> {
        if done.is_some_and(|v| v < 3) {
            // Before 3, open_tasks had no column kind.
            db.execute_batch(
                "DROP TABLE IF EXISTS open_tasks;
                 CREATE TABLE open_tasks(item INTEGER PRIMARY KEY, kind INTEGER NOT NULL DEFAULT 1) WITHOUT ROWID;",
            )?;
        }
        let texts: Vec<(i64, String)> = db
            .prepare("SELECT item, group_concat(text, '') FROM (SELECT item, text FROM chunks ORDER BY item, ord) GROUP BY item")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (rowid, text) in texts {
            derive(db, rowid, &text)?;
        }
        db.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('derived', ?1)", [DERIVED])?;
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
            let seq = s.next_seq()?;
            s.db.prepare_cached(
                "INSERT INTO flags(item, flag, value, ts, dev, seq) VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(item, flag) DO UPDATE SET value=?3, ts=?4, dev=?5, seq=?6",
            )?
            .execute(params![rowid, flag as u8, on, stamp.ts as i64, stamp.dev as i64, seq])?;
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
            let n = s
                .db
                .prepare_cached(
                    "INSERT INTO flags(item, flag, value, ts, dev) VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(item, flag) DO UPDATE SET value=?3, ts=?4, dev=?5
                     WHERE ts < ?4 OR (ts = ?4 AND dev < ?5)",
                )?
                .execute(params![rowid, flag as u8, on, stamp.ts as i64, stamp.dev as i64])?;
            if n > 0 {
                let seq = s.next_seq()?;
                s.db.prepare_cached("UPDATE flags SET seq=?1 WHERE item=?2 AND flag=?3")?.execute(params![seq, rowid, flag as u8])?;
            }
            Ok(n)
        })?;
        self.hlc.observe(stamp.ts);
        Ok(n > 0)
    }

    /// Sets the place of a note in the list of the user: an order key.
    pub fn set_place(&mut self, id: ItemId, key: &str) -> Result<()> {
        self.batch(|s| {
            let rowid = s.rowid(id)?;
            let stamp = s.hlc.now();
            let seq = s.next_seq()?;
            s.db.prepare_cached(
                "INSERT INTO places(item, key, ts, dev, seq) VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(item) DO UPDATE SET key=?2, ts=?3, dev=?4, seq=?5",
            )?
            .execute(params![rowid, key, stamp.ts as i64, stamp.dev as i64, seq])?;
            Ok(())
        })
    }

    /// The place of a note in the list of the user. None if the user never set it.
    pub fn place(&self, id: ItemId) -> Result<Option<String>> {
        let rowid = self.rowid(id)?;
        Ok(self.db.prepare_cached("SELECT key FROM places WHERE item=?1")?.query_row([rowid], |r| r.get(0)).optional()?)
    }

    /// Merges a place from another device: the newest write wins. True if it changed the note.
    pub fn merge_place(&mut self, id: ItemId, key: &str, stamp: Stamp) -> Result<bool> {
        self.hlc.check(stamp.ts)?;
        let n = self.batch(|s| {
            s.ensure_row(id, wall_ms(stamp.ts) as i64)?;
            let rowid = s.rowid(id)?;
            let n = s
                .db
                .prepare_cached(
                    "INSERT INTO places(item, key, ts, dev, seq) VALUES(?1, ?2, ?3, ?4, 0)
                     ON CONFLICT(item) DO UPDATE SET key=?2, ts=?3, dev=?4
                     WHERE ts < ?3 OR (ts = ?3 AND dev < ?4)",
                )?
                .execute(params![rowid, key, stamp.ts as i64, stamp.dev as i64])?;
            if n > 0 {
                let seq = s.next_seq()?;
                s.db.prepare_cached("UPDATE places SET seq=?1 WHERE item=?2")?.execute(params![seq, rowid])?;
            }
            Ok(n)
        })?;
        self.hlc.observe(stamp.ts);
        Ok(n > 0)
    }

    /// The personal data that changed after a version of the store: pin, archive, and place.
    /// With `Source::Own`, only the writes of this device.
    pub fn export_personal(&self, since: u64, source: crate::Source) -> Result<PersonalBatch> {
        let own = matches!(source, crate::Source::Own).then_some(self.hlc.dev as i64);
        let mut ops = Vec::new();
        let stamp = |r: &rusqlite::Row<'_>, at: usize| -> rusqlite::Result<Stamp> {
            Ok(Stamp { ts: r.get::<_, i64>(at)? as u64, dev: r.get::<_, i64>(at + 1)? as u64 })
        };
        let mut st = self.db.prepare_cached(
            "SELECT i.id, f.flag, f.value, f.ts, f.dev FROM flags f JOIN items i ON i.rowid = f.item
             WHERE f.seq > ?1 AND (?2 IS NULL OR f.dev = ?2) ORDER BY f.ts, f.dev",
        )?;
        let rows = st.query_map(params![since as i64, own], |r| {
            let flag = if r.get::<_, i64>(1)? == Flag::Archived as i64 { Flag::Archived } else { Flag::Pinned };
            Ok(PersonalOp { note: r.get(0)?, value: PersonalValue::Flag(flag, r.get(2)?), stamp: stamp(r, 3)? })
        })?;
        for op in rows {
            ops.push(op?);
        }
        let mut st = self.db.prepare_cached(
            "SELECT i.id, p.key, p.ts, p.dev FROM places p JOIN items i ON i.rowid = p.item
             WHERE p.seq > ?1 AND (?2 IS NULL OR p.dev = ?2) ORDER BY p.ts, p.dev",
        )?;
        let rows = st.query_map(params![since as i64, own], |r| {
            Ok(PersonalOp { note: r.get(0)?, value: PersonalValue::Place(r.get(1)?), stamp: stamp(r, 2)? })
        })?;
        for op in rows {
            ops.push(op?);
        }
        Ok(PersonalBatch { since, version: self.version()?, ops })
    }

    /// Merges a personal batch in one transaction. Gives the number of writes that changed the
    /// store. A batch that came before changes nothing.
    pub fn import_personal(&mut self, batch: &PersonalBatch) -> Result<usize> {
        self.batch(|s| {
            let mut changed = 0;
            for op in &batch.ops {
                let new = match &op.value {
                    PersonalValue::Flag(flag, on) => s.merge_flag(op.note, *flag, *on, op.stamp)?,
                    PersonalValue::Place(key) => s.merge_place(op.note, key, op.stamp)?,
                };
                changed += usize::from(new);
            }
            Ok(changed)
        })
    }

    /// The notes of a filter, pinned notes first, then the newest change first. AI memory
    /// notes are only in Memory, Archived and Trash (ADR-044), game data notes only in
    /// GameData, Archived and Trash (ADR-050).
    pub fn notes(&self, filter: &NoteFilter, limit: usize) -> Result<Vec<ItemId>> {
        self.notes_with(filter, limit, false)
    }

    /// The notes of a filter; with `hidden`, the filter also gives the AI memory notes and the
    /// game data notes. The agents, the backup and the export ask for them.
    pub fn notes_with(&self, filter: &NoteFilter, limit: usize, hidden: bool) -> Result<Vec<ItemId>> {
        let root = "x'00000000000000000000000000000000'";
        let trash = format!("x'{}'", hex(ItemId::TRASH));
        let (with, cond, parent) = match filter {
            NoteFilter::All => ("", "coalesce(a.value, 0) = 0".to_string(), root.to_string()),
            NoteFilter::Pinned => ("", "p.value = 1 AND coalesce(a.value, 0) = 0".to_string(), root.to_string()),
            NoteFilter::Archived => ("", "a.value = 1".to_string(), root.to_string()),
            NoteFilter::ChangedSince(_) => ("", "coalesce(a.value, 0) = 0 AND i.changed >= ?2".to_string(), root.to_string()),
            // A purged capture (ADR-050) is an empty item with no items that came from inside a
            // note: the trash does not show it. An empty note that the user left stays there.
            NoteFilter::Trash => (
                "",
                format!(
                    "(EXISTS(SELECT 1 FROM chunks c WHERE c.item = i.rowid AND c.text <> '') OR EXISTS(SELECT 1 FROM items k WHERE k.parent = i.id)
                      OR coalesce((SELECT m.old_parent FROM moves m WHERE m.item = i.id AND m.new_parent = {trash} AND m.applied = 1
                                   ORDER BY m.ts DESC LIMIT 1), {root}) = {root})"
                ),
                trash,
            ),
            NoteFilter::Shared => ("", "coalesce(a.value, 0) = 0 AND i.id IN (SELECT note FROM share_marks)".to_string(), root.to_string()),
            NoteFilter::Tag(_) => (TAGGED, "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM note)".to_string(), root.to_string()),
            NoteFilter::Untagged => (
                "SELECT item FROM tags",
                "coalesce(a.value, 0) = 0 AND i.id NOT IN (SELECT id FROM note)".to_string(),
                root.to_string(),
            ),
            NoteFilter::Todo => (
                "SELECT item FROM open_tasks WHERE kind & 1 UNION SELECT rowid FROM items WHERE state = 1 AND state_ts > 0
                 AND rowid NOT IN (SELECT item FROM open_tasks WHERE kind & 4)",
                "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM note)".to_string(),
                root.to_string(),
            ),
            NoteFilter::AiTodo => (
                "SELECT item FROM open_tasks WHERE kind & 2 UNION SELECT i.rowid FROM items i JOIN open_tasks o
                 ON o.item = i.rowid WHERE i.state = 1 AND i.state_ts > 0 AND o.kind & 4",
                "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM note)".to_string(),
                root.to_string(),
            ),
            NoteFilter::Memory => ("", "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM memory)".to_string(), root.to_string()),
            NoteFilter::GameData => ("", "coalesce(a.value, 0) = 0 AND i.id IN (SELECT id FROM game)".to_string(), root.to_string()),
        };
        let hide = !hidden && !matches!(filter, NoteFilter::Memory | NoteFilter::GameData | NoteFilter::Archived | NoteFilter::Trash);
        let cond = if hide { format!("{cond} AND i.id NOT IN (SELECT id FROM memory) AND i.id NOT IN (SELECT id FROM game)") } else { cond };
        let mut ctes: Vec<String> = Vec::new();
        if !with.is_empty() {
            ctes.push(NOTES_OF.replace("ITEMS", with).trim().trim_start_matches("WITH RECURSIVE").to_string());
        }
        if hide || matches!(filter, NoteFilter::Memory) {
            ctes.push(MEMORY_OF.to_string());
        }
        if hide || matches!(filter, NoteFilter::GameData) {
            ctes.push(GAME_OF.to_string());
        }
        let cte = if ctes.is_empty() { String::new() } else { format!("WITH RECURSIVE {}", ctes.join(",")) };
        let sql = format!(
            "{cte} SELECT i.id FROM items i
             LEFT JOIN flags p ON p.item = i.rowid AND p.flag = 0
             LEFT JOIN flags a ON a.item = i.rowid AND a.flag = 1
             WHERE i.parent = {parent} AND {cond}
             ORDER BY coalesce(p.value, 0) DESC, i.changed DESC, i.id DESC LIMIT ?1"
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

    /// The reminders of the open tasks of the notes that are not in the trash, the earliest
    /// first (ADR-047). The time is "YYYY-MM-DD HH:MM" in local time: the client turns it into a
    /// date.
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        let rows: Vec<(ItemId, String, String)> = self
            .db
            .prepare_cached(
                "SELECT i.id, r.at, r.text FROM reminders r JOIN items i ON i.rowid = r.item
                 WHERE r.line = 1 OR (i.state = 1 AND i.state_ts > 0) ORDER BY r.at, i.id",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::with_capacity(rows.len());
        for (item, at, text) in rows {
            if let Some(note) = self.note_of(item)?
                && note != ItemId::TRASH
            {
                out.push(Reminder { note, item, at, text });
            }
        }
        Ok(out)
    }

    /// True if the note is an AI memory note: it or an item below it has the tag `ai-memory`.
    pub fn is_memory(&self, note: ItemId) -> Result<bool> {
        let mut st = self.db.prepare_cached(&format!("WITH RECURSIVE {MEMORY_OF} SELECT EXISTS(SELECT 1 FROM memory WHERE id = ?1)"))?;
        Ok(st.query_row([note], |r| r.get(0))?)
    }

    /// The AI memory notes, in no order. The tag index finds them, so this is fast.
    pub fn memory_notes(&self) -> Result<std::collections::HashSet<ItemId>> {
        let mut st = self.db.prepare_cached(&format!("WITH RECURSIVE {MEMORY_OF} SELECT id FROM memory"))?;
        let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// True if the note is a game data note of nyx24: it or an item below it has the tag
    /// `nyx24` or a tag below it (ADR-050).
    pub fn is_game(&self, note: ItemId) -> Result<bool> {
        let mut st = self.db.prepare_cached(&format!("WITH RECURSIVE {GAME_OF} SELECT EXISTS(SELECT 1 FROM game WHERE id = ?1)"))?;
        Ok(st.query_row([note], |r| r.get(0))?)
    }

    /// The game data notes, in no order. The tag index finds them, so this is fast.
    pub fn game_notes(&self) -> Result<std::collections::HashSet<ItemId>> {
        let mut st = self.db.prepare_cached(&format!("WITH RECURSIVE {GAME_OF} SELECT id FROM game"))?;
        let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// True if the note or an item below it has the tag or a tag below it. Case is ignored.
    pub fn note_has_tag(&self, note: ItemId, tag: &str) -> Result<bool> {
        let mut ids = vec![note];
        ids.extend(self.subtree(note)?.into_iter().map(|(i, ..)| i));
        let mut q = self.db.prepare_cached(
            "SELECT 1 FROM tags t JOIN items i ON i.rowid = t.item
             WHERE i.id = ?1 AND (t.tag = ?2 OR lower(substr(t.tag, 1, length(?2) + 1)) = lower(?2) || '/')",
        )?;
        for id in ids {
            if q.exists(params![id, tag])? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Each tag of the notes that are not archived, in the trash, AI memory (ADR-044) or game
    /// data (ADR-050), with the number of notes that have it, sorted by name (case ignored).
    pub fn tags(&self) -> Result<Vec<(String, u32)>> {
        let mut st = self.db.prepare_cached(&format!(
            "WITH RECURSIVE up(tag, id, parent) AS (
                 SELECT t.tag, i.id, i.parent FROM tags t JOIN items i ON i.rowid = t.item
                 UNION
                 SELECT up.tag, p.id, p.parent FROM up JOIN items p ON p.id = up.parent
                 WHERE up.parent <> x'00000000000000000000000000000000'),{MEMORY_OF},{GAME_OF}
             SELECT min(up.tag), count(DISTINCT up.id) FROM up JOIN items n ON n.id = up.id
             LEFT JOIN flags a ON a.item = n.rowid AND a.flag = 1
             WHERE up.parent = x'00000000000000000000000000000000' AND coalesce(a.value, 0) = 0
               AND up.id NOT IN (SELECT id FROM memory) AND up.id NOT IN (SELECT id FROM game)
             GROUP BY up.tag COLLATE NOCASE ORDER BY up.tag COLLATE NOCASE"
        ))?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u32)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
}

fn hex(id: ItemId) -> String {
    id.0.iter().map(|b| format!("{b:02x}")).collect()
}
