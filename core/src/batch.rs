//! Batches of changes for one note (ADR-029). The note is the unit of sync, of rights, and of
//! versions: a server takes or refuses the changes of one note as a whole.
//!
//! - Each change of the store gets the next version of the store. An export gives the changes
//!   of one note after a version. A device keeps one version for each peer and each note.
//! - A move carries the note that its item leaves and the note that it goes into. A move
//!   between two notes is in the batches of both notes.
//! - A task state and a text change belong to the note that their item is in at the export.
//! - An item that comes into a note brings its items, their states, and their full text, because
//!   a device with only this note does not have them.
//! - A snapshot is a batch that makes a store with nothing equal to the note.
//! - An import merges as ADR-004 says. A batch that came before changes nothing.

use crate::hlc::Stamp;
use crate::store::{MOVE_COLUMNS, move_row, reindex};
use crate::{ItemId, MergeReport, MoveOp, Result, State, Store};
use loro::{ExportMode, VersionVector};
use rusqlite::{OptionalExtension, params};
use std::collections::HashSet;

/// The text marks that the store keeps for each item.
const MARKS_KEPT: i64 = 8;

/// The items of a subtree, the top first, with the columns that an export reads.
const SUBTREE: &str = "
WITH RECURSIVE sub(id) AS (
    SELECT ?1 UNION ALL SELECT i.id FROM items i JOIN sub ON i.parent = sub.id)
SELECT i.id, i.rowid, i.state, i.state_ts, i.state_dev, i.state_seq, i.text_seq, i.text_own
FROM sub JOIN items i ON i.id = sub.id";

/// Whose changes an export gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Each change: for a server that sends a note to a device.
    All,
    /// Only the changes of this device: for a device that sends its work to a server.
    Own,
}

/// A task state of an item, with the stamp of its write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateOp {
    pub item: ItemId,
    pub state: State,
    pub stamp: Stamp,
}

/// Text changes of one item, as Loro updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextOp {
    pub item: ItemId,
    pub updates: Vec<u8>,
}

/// The changes of one note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub note: ItemId,
    /// The batch has the changes after this version of the store that made it.
    pub since: u64,
    /// The version of the store that made the batch. The next export starts here.
    pub version: u64,
    pub moves: Vec<MoveOp>,
    pub states: Vec<StateOp>,
    pub texts: Vec<TextOp>,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.states.is_empty() && self.texts.is_empty()
    }
}

/// What an import changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub moves: MergeReport,
    /// Task states that the batch changed.
    pub states: usize,
    /// Items whose text got a new change.
    pub texts: usize,
    /// The version of the store after the import.
    pub version: u64,
}

/// What the store took back after a server refused a batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakeBack {
    /// Moves of this device that are gone.
    pub moves: usize,
    /// Task states of this device that are gone.
    pub states: usize,
    /// Items whose text is the text of the server again.
    pub texts: usize,
    /// What the snapshot of the server changed after that.
    pub imported: ImportReport,
}

struct Row {
    id: ItemId,
    rowid: i64,
    state: State,
    stamp: Stamp,
    state_seq: i64,
    text_seq: i64,
    text_own: i64,
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok(Row {
        id: r.get(0)?,
        rowid: r.get(1)?,
        state: match r.get::<_, i64>(2)? {
            1 => State::Open,
            2 => State::Done,
            _ => State::None,
        },
        stamp: Stamp { ts: r.get::<_, i64>(3)? as u64, dev: r.get::<_, i64>(4)? as u64 },
        state_seq: r.get(5)?,
        text_seq: r.get(6)?,
        text_own: r.get(7)?,
    })
}

impl Store {
    fn subtree_rows(&self, top: ItemId, changed_after: Option<u64>) -> Result<Vec<Row>> {
        let sql = match changed_after {
            Some(_) => format!("{SUBTREE} WHERE i.state_seq > ?2 OR i.text_seq > ?2"),
            None => format!("{SUBTREE} WHERE ?2 IS NULL"),
        };
        let mut st = self.db.prepare_cached(&sql)?;
        let rows = st.query_map(params![top, changed_after.map(|v| v as i64)], row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps the version of the text of an item at a version of the store.
    fn mark_text(&self, rowid: i64, version: u64, vv: &[u8]) -> Result<()> {
        self.db
            .prepare_cached("INSERT OR REPLACE INTO text_marks(item, seq, vv) VALUES(?1, ?2, ?3)")?
            .execute(params![rowid, version as i64, vv])?;
        self.db
            .prepare_cached(
                "DELETE FROM text_marks WHERE item=?1 AND seq < (SELECT seq FROM text_marks WHERE item=?1 ORDER BY seq DESC LIMIT 1 OFFSET ?2)",
            )?
            .execute(params![rowid, MARKS_KEPT - 1])?;
        Ok(())
    }

    /// The text changes of an item after a version of the store. With no mark at or before that
    /// version, the full text: an import of a change that is there already changes nothing.
    fn text_op(&mut self, r: &Row, since: Option<u64>, version: u64) -> Result<Option<TextOp>> {
        let base: Option<Vec<u8>> = match since {
            Some(since) => self
                .db
                .prepare_cached("SELECT vv FROM text_marks WHERE item=?1 AND seq<=?2 ORDER BY seq DESC LIMIT 1")?
                .query_row(params![r.rowid, since as i64], |x| x.get(0))
                .optional()?,
            None => None,
        };
        let c = self.doc(r.rowid)?;
        let now = c.doc.oplog_vv();
        if now == VersionVector::default() {
            return Ok(None);
        }
        let updates = match base {
            Some(vv) => c.doc.export(ExportMode::updates(&VersionVector::decode(&vv)?))?,
            None => c.doc.export(ExportMode::Snapshot)?,
        };
        let now = now.encode();
        self.mark_text(r.rowid, version, &now)?;
        Ok(Some(TextOp { item: r.id, updates }))
    }

    /// Adds an item and each item below it to a batch as they are now: the last move of each,
    /// its task state, and its full text.
    fn snapshot_into(&mut self, top: ItemId, batch: &mut Batch, full: &mut HashSet<ItemId>) -> Result<()> {
        for r in self.subtree_rows(top, None)? {
            if !full.insert(r.id) {
                continue;
            }
            let last = self
                .db
                .prepare_cached(&format!("SELECT {MOVE_COLUMNS} FROM moves WHERE item=?1 AND applied=1 ORDER BY ts DESC, dev DESC LIMIT 1"))?
                .query_row([r.id], move_row)
                .optional()?;
            batch.moves.extend(last);
            if r.stamp.ts > 0 {
                batch.states.push(StateOp { item: r.id, state: r.state, stamp: r.stamp });
            }
            let text = self.text_op(&r, None, batch.version)?;
            batch.texts.extend(text);
        }
        Ok(())
    }

    /// The changes of one note after a version of the store. Version 0 gives each change.
    pub fn export_note(&mut self, note: ItemId, since: u64, source: Source) -> Result<Batch> {
        self.batch(|s| {
            let own = matches!(source, Source::Own).then_some(s.hlc.dev);
            let mut batch = Batch { note, since, version: s.version()?, moves: Vec::new(), states: Vec::new(), texts: Vec::new() };
            batch.moves = s
                .db
                .prepare_cached(&format!(
                    "SELECT {MOVE_COLUMNS} FROM moves
                     WHERE seq > ?1 AND (note_from = ?2 OR note_to = ?2) AND (?3 IS NULL OR dev = ?3) ORDER BY ts, dev"
                ))?
                .query_map(params![since as i64, note, own.map(|d| d as i64)], move_row)?
                .collect::<rusqlite::Result<_>>()?;
            // An item that came into the note brings all that is below it.
            let mut full = HashSet::new();
            let entered: Vec<ItemId> = batch.moves.iter().filter(|m| m.to == Some(note) && m.from != Some(note)).map(|m| m.item).collect();
            for item in entered {
                if s.is_ancestor(note, item)? {
                    s.snapshot_into(item, &mut batch, &mut full)?;
                }
            }
            for r in s.subtree_rows(note, Some(since))? {
                if full.contains(&r.id) {
                    continue;
                }
                if r.state_seq > since as i64 && own.is_none_or(|d| d == r.stamp.dev) {
                    batch.states.push(StateOp { item: r.id, state: r.state, stamp: r.stamp });
                }
                let text_seq = if own.is_some() { r.text_own } else { r.text_seq };
                if text_seq > since as i64 {
                    let text = s.text_op(&r, Some(since), batch.version)?;
                    batch.texts.extend(text);
                }
            }
            batch.moves.sort_by_key(|m| m.stamp);
            batch.moves.dedup_by_key(|m| m.stamp);
            Ok(batch)
        })
    }

    /// One note as it is now, as a batch: a store with nothing gets the note from it.
    pub fn snapshot_note(&mut self, note: ItemId) -> Result<Batch> {
        self.batch(|s| {
            let mut batch = Batch { note, since: 0, version: s.version()?, moves: Vec::new(), states: Vec::new(), texts: Vec::new() };
            s.snapshot_into(note, &mut batch, &mut HashSet::new())?;
            batch.moves.sort_by_key(|m| m.stamp);
            Ok(batch)
        })
    }

    /// The notes with a change after a version of the store, in the order of their ids. A note
    /// in the trash is in the list too.
    pub fn changed_notes(&self, since: u64, source: Source) -> Result<Vec<ItemId>> {
        let own = matches!(source, Source::Own).then_some(self.hlc.dev as i64);
        let mut notes: HashSet<ItemId> = self
            .db
            .prepare_cached(
                "SELECT note_from FROM moves WHERE seq > ?1 AND note_from IS NOT NULL AND (?2 IS NULL OR dev = ?2)
                 UNION SELECT note_to FROM moves WHERE seq > ?1 AND note_to IS NOT NULL AND (?2 IS NULL OR dev = ?2)",
            )?
            .query_map(params![since as i64, own], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let items: Vec<ItemId> = self
            .db
            .prepare_cached(
                "SELECT id FROM items WHERE (state_seq > ?1 AND (?2 IS NULL OR state_dev = ?2))
                 OR (text_seq > ?1 AND (?2 IS NULL OR text_own > ?1))",
            )?
            .query_map(params![since as i64, own], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for item in items {
            notes.extend(self.home(item)?);
        }
        let mut notes: Vec<ItemId> = notes.into_iter().collect();
        notes.sort();
        Ok(notes)
    }

    /// Merges a batch in one transaction: the moves, the task states, and the text (ADR-004).
    /// A batch that came before changes nothing, also not the version of the store.
    pub fn import_batch(&mut self, batch: &Batch) -> Result<ImportReport> {
        self.batch(|s| {
            let moves = s.apply_moves(&batch.moves)?;
            let mut report = ImportReport { moves, ..ImportReport::default() };
            for op in &batch.states {
                report.states += usize::from(s.merge_state(op.item, op.state, op.stamp)?);
            }
            for op in &batch.texts {
                report.texts += usize::from(s.import_text_changed(op.item, &op.updates)?);
            }
            report.version = s.version()?;
            Ok(report)
        })
    }

    /// A server refused the changes of a note, for example because the user can only read it.
    /// The store takes back the changes of this device to the note after the version `since`:
    /// its moves, its task states, and its text changes. Then it merges the snapshot of the
    /// server, so that the note is as the server has it. `since` is the version of the last
    /// batch of the note that the server took.
    pub fn take_back(&mut self, note: ItemId, since: u64, server: &Batch) -> Result<TakeBack> {
        self.batch(|s| {
            let dev = s.hlc.dev as i64;
            let mut report = TakeBack::default();
            let mut rows: Vec<i64> = s.subtree_rows(note, None)?.iter().map(|r| r.rowid).collect();

            let gone: HashSet<Stamp> = s
                .db
                .prepare_cached("SELECT ts, dev FROM moves WHERE seq > ?1 AND dev = ?2 AND (note_from = ?3 OR note_to = ?3)")?
                .query_map(params![since as i64, dev, note], |r| Ok(Stamp { ts: r.get::<_, i64>(0)? as u64, dev: r.get::<_, i64>(1)? as u64 }))?
                .collect::<rusqlite::Result<_>>()?;
            if let Some(first) = gone.iter().map(|g| g.ts).min() {
                s.replay(first, &[], &gone)?;
                report.moves = gone.len();
                // An item that this device moved out of the note is in the note again.
                rows.extend(s.subtree_rows(note, None)?.iter().map(|r| r.rowid));
                rows.sort_unstable();
                rows.dedup();
            }

            for rowid in rows {
                report.states += s
                    .db
                    .prepare_cached(
                        "UPDATE items SET state=0, state_ts=0, state_dev=0, state_seq=0 WHERE rowid=?1 AND state_dev=?2 AND state_seq > ?3",
                    )?
                    .execute(params![rowid, dev, since as i64])?;
                let own_text = s
                    .db
                    .prepare_cached("UPDATE items SET text_seq=0, text_own=0 WHERE rowid=?1 AND text_own > ?2")?
                    .execute(params![rowid, since as i64])?;
                if own_text > 0 {
                    // A text change cannot leave a Loro document: the document of the server
                    // replaces the document of this device.
                    for table in ["docs", "doc_updates", "text_marks"] {
                        s.db.prepare_cached(&format!("DELETE FROM {table} WHERE item=?1"))?.execute([rowid])?;
                    }
                    s.docs.remove(&rowid);
                    reindex(&s.db, rowid, "")?;
                    report.texts += 1;
                }
            }
            report.imported = s.import_batch(server)?;
            Ok(report)
        })
    }
}
