//! Versions of a note (F034, ADR-029): a point in the history of one note, with its author,
//! its time, and a short summary.
//!
//! - The content of a version is the note as plain data: each item with its parent, its order
//!   key, its text, and its task state. It is not a batch: a restore does not import it.
//! - A restore is a set of new local changes that make the note equal to the content: moves,
//!   text changes, and task states. So it syncs and merges as each other change. A change of a
//!   different device that the restore did not see stays.
//! - The server keeps the versions in the store of the owner of the note (ADR-031). It cuts a
//!   version at the end of each run of edits of one author, and before and after each change
//!   set of an agent. A run ends after a pause, or when a different author edits.
//! - The attachments of a version are the addresses in its texts. The bytes stay in the store,
//!   so a restore brings them back with the text.

use crate::{Error, ItemId, Result, State, Store};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS versions(
    note BLOB NOT NULL, seq INTEGER NOT NULL, at_ms INTEGER NOT NULL, author TEXT NOT NULL,
    author_id TEXT NOT NULL, agent INTEGER NOT NULL, summary TEXT NOT NULL, hash BLOB NOT NULL,
    content BLOB NOT NULL, PRIMARY KEY(note, seq)) WITHOUT ROWID;
-- The run of edits of one author on a note that no version holds yet.
CREATE TABLE IF NOT EXISTS version_runs(
    note BLOB PRIMARY KEY, author TEXT NOT NULL, author_id TEXT NOT NULL, agent INTEGER NOT NULL,
    last_ms INTEGER NOT NULL) WITHOUT ROWID;
";

const DAY_MS: u64 = 24 * 3600 * 1000;

/// One item of the content of a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionItem {
    pub id: ItemId,
    /// The parent: the root for the note itself.
    pub parent: ItemId,
    /// The order key among the siblings.
    pub key: String,
    pub text: String,
    pub state: State,
}

/// The content of a note at one point: the note first, then each item below it, depth first in
/// the order of the outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteContent {
    pub note: ItemId,
    pub items: Vec<VersionItem>,
}

/// Who made a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    /// What tells two authors apart, for example the id of the connection. Two connections can
    /// have the same name.
    pub id: String,
    /// The name that the history shows, for example "alice on MacBook".
    pub name: String,
    /// True for an AI agent: the server keeps a version before and after each change set.
    pub agent: bool,
}

/// One version of a note, with no content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionInfo {
    /// The number of the version, larger for a later version of the note.
    pub seq: u64,
    pub at_ms: u64,
    pub author: Author,
    /// What changed after the version before, for example "+12 words, 2 items moved".
    pub summary: String,
}

/// What a restore changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub moved: usize,
    pub texts: usize,
    pub states: usize,
    /// Items of the version that the store did not have: they come back with a new id.
    pub created: usize,
    /// Items that are not in the version: they go to the trash.
    pub removed: usize,
}

/// One line of a comparison of two texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffLine {
    Same(String),
    /// Only in the new text.
    Added(String),
    /// Only in the old text.
    Removed(String),
}

impl NoteContent {
    /// The SHA-256 of the encoded content: two equal contents have the same hash.
    pub fn hash(&self) -> Vec<u8> {
        Sha256::digest(self.encode()).to_vec()
    }

    /// The note as Markdown, to read and compare: the text of the note, then the items as a
    /// list, indented by depth, with a box for each task.
    pub fn markdown(&self) -> String {
        let mut out = String::new();
        let mut depth: HashMap<ItemId, usize> = HashMap::new();
        for (i, item) in self.items.iter().enumerate() {
            if i == 0 {
                out.push_str(&item.text);
                depth.insert(item.id, 0);
                continue;
            }
            let d = depth.get(&item.parent).copied().unwrap_or(0) + 1;
            depth.insert(item.id, d);
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if i == 1 && !self.items[0].text.is_empty() {
                out.push('\n');
            }
            let mark = match item.state {
                State::None => "",
                State::Open => "[ ] ",
                State::Done => "[x] ",
            };
            let pad = "  ".repeat(d - 1);
            let mut lines = item.text.lines();
            out.push_str(&format!("{pad}- {mark}{}", lines.next().unwrap_or("")));
            for l in lines {
                out.push_str(&format!("\n{pad}  {l}"));
            }
        }
        out
    }

    /// A short summary of the change from `before` to this content.
    pub fn summary(&self, before: Option<&NoteContent>) -> String {
        let Some(before) = before else {
            return "first version".into();
        };
        let words = |c: &NoteContent| -> HashMap<String, i64> {
            let mut m = HashMap::new();
            for item in &c.items {
                for w in item.text.split_whitespace() {
                    *m.entry(w.to_string()).or_insert(0) += 1;
                }
            }
            m
        };
        let (old, new) = (words(before), words(self));
        let mut added = 0;
        let mut removed = 0;
        for (w, n) in &new {
            added += (n - old.get(w).copied().unwrap_or(0)).max(0);
        }
        for (w, n) in &old {
            removed += (n - new.get(w).copied().unwrap_or(0)).max(0);
        }
        let old_items: HashMap<ItemId, &VersionItem> = before.items.iter().map(|i| (i.id, i)).collect();
        let new_ids: HashSet<ItemId> = self.items.iter().map(|i| i.id).collect();
        let (mut items_added, mut moved, mut states) = (0, 0, 0);
        for item in &self.items {
            match old_items.get(&item.id) {
                None => items_added += 1,
                Some(o) => {
                    moved += usize::from(o.parent != item.parent || o.key != item.key);
                    states += usize::from(o.state != item.state);
                }
            }
        }
        let items_removed = before.items.iter().filter(|i| !new_ids.contains(&i.id)).count();
        let mut parts = Vec::new();
        if added > 0 {
            parts.push(format!("+{added} {}", plural(added as usize, "word")));
        }
        if removed > 0 {
            parts.push(format!("−{removed} {}", plural(removed as usize, "word")));
        }
        for (n, what) in [(items_added, "added"), (items_removed, "removed"), (moved, "moved")] {
            if n > 0 {
                parts.push(format!("{n} {} {what}", plural(n, "item")));
            }
        }
        if states > 0 {
            parts.push(format!("{states} {} changed", plural(states, "task")));
        }
        if parts.is_empty() { "no change of the text".into() } else { parts.join(", ") }
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 { word.to_string() } else { format!("{word}s") }
}

/// The lines of two texts, compared: the lines that stay, the lines that the new text adds, and
/// the lines that it removes, in the order of the texts. A longest common subsequence of the
/// lines, after the equal lines at the start and the end.
pub fn diff_lines(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<DiffLine> = a[..head].iter().map(|l| DiffLine::Same(l.to_string())).collect();
    // A table of the lengths of the common subsequences of the rest. Each cell is a u32, so
    // two texts of 4,000 changed lines each take 64 MB: past that, the rest is removed and added.
    if am.len().saturating_mul(bm.len()) > 16_000_000 {
        out.extend(am.iter().map(|l| DiffLine::Removed(l.to_string())));
        out.extend(bm.iter().map(|l| DiffLine::Added(l.to_string())));
    } else {
        let w = bm.len() + 1;
        let mut t = vec![0u32; (am.len() + 1) * w];
        for i in (0..am.len()).rev() {
            for j in (0..bm.len()).rev() {
                t[i * w + j] = if am[i] == bm[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < am.len() || j < bm.len() {
            if i < am.len() && j < bm.len() && am[i] == bm[j] {
                out.push(DiffLine::Same(am[i].to_string()));
                i += 1;
                j += 1;
            } else if i < am.len() && (j == bm.len() || t[(i + 1) * w + j] >= t[i * w + j + 1]) {
                // A removed line comes before the line that replaces it.
                out.push(DiffLine::Removed(am[i].to_string()));
                i += 1;
            } else {
                out.push(DiffLine::Added(bm[j].to_string()));
                j += 1;
            }
        }
    }
    out.extend(a[a.len() - tail..].iter().map(|l| DiffLine::Same(l.to_string())));
    out
}

fn version_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<VersionInfo> {
    Ok(VersionInfo {
        seq: r.get::<_, i64>(0)? as u64,
        at_ms: r.get::<_, i64>(1)? as u64,
        author: Author { name: r.get(2)?, id: r.get(3)?, agent: r.get(4)? },
        summary: r.get(5)?,
    })
}

impl Store {
    /// The note as it is now, as the content of a version.
    pub fn note_content(&self, note: ItemId) -> Result<NoteContent> {
        let top = self.get(note)?;
        let mut items = vec![VersionItem { id: note, parent: ItemId::ROOT, key: top.key, text: top.text, state: top.state }];
        let mut keys = self.db.prepare_cached("SELECT key FROM items WHERE id=?1")?;
        for (id, parent, text, state) in self.subtree(note)? {
            let key: String = keys.query_row([id], |r| r.get(0))?;
            items.push(VersionItem { id, parent, key, text, state });
        }
        Ok(NoteContent { note, items })
    }

    /// Makes the note equal to the content with new local changes: the note leaves the trash,
    /// each item of the content goes to its parent and key and gets its text and task state, and
    /// each item that is not in the content goes to the trash. The changes sync as each other
    /// change, so a different device can undo the restore with one more restore.
    pub fn restore_note(&mut self, content: &NoteContent) -> Result<RestoreReport> {
        let note = content.note;
        if content.items.first().map(|i| i.id) != Some(note) {
            return Err(Error::Position("the content does not start with its note"));
        }
        self.batch(|s| {
            let mut report = RestoreReport::default();
            // The new id of each item of the content that the store does not have.
            let mut ids: HashMap<ItemId, ItemId> = HashMap::new();
            for (i, item) in content.items.iter().enumerate() {
                let parent = ids.get(&item.parent).copied().unwrap_or(item.parent);
                let id = if i == 0 {
                    if s.get(note)?.parent != Some(ItemId::ROOT) {
                        s.move_to(note, crate::Position::LastIn(ItemId::ROOT))?;
                        report.moved += 1;
                    }
                    note
                } else if s.rowid(item.id).is_ok() {
                    let now = s.get(item.id)?;
                    if now.parent != Some(parent) || now.key != item.key {
                        s.move_exact(item.id, parent, &item.key)?;
                        report.moved += 1;
                    }
                    item.id
                } else {
                    let id = s.create(crate::Position::LastIn(parent), &item.text)?;
                    s.move_exact(id, parent, &item.key)?;
                    ids.insert(item.id, id);
                    report.created += 1;
                    id
                };
                let now = s.get(id)?;
                if now.text != item.text {
                    s.save_text(id, crate::TextChange::Replace(&item.text))?;
                    report.texts += 1;
                }
                if now.state != item.state {
                    s.set_state(id, item.state)?;
                    report.states += 1;
                }
            }
            let keep: HashSet<ItemId> = content.items.iter().map(|i| ids.get(&i.id).copied().unwrap_or(i.id)).collect();
            // The highest item of each branch that is not in the content: its items go with it.
            for (id, parent, _, _) in s.subtree(note)? {
                if !keep.contains(&id) && keep.contains(&parent) {
                    s.delete(id)?;
                    report.removed += 1;
                }
            }
            Ok(report)
        })
    }

    // ---------- the versions that the server keeps ----------

    /// Saves the note as it is now as a version, unless it is equal to the last version of the
    /// note. Gives the number of the new version.
    pub fn save_version(&mut self, note: ItemId, author: &Author, at_ms: u64) -> Result<Option<u64>> {
        self.batch(|s| {
            let content = s.note_content(note)?;
            let hash = content.hash();
            let last: Option<(i64, Vec<u8>, Vec<u8>)> = s
                .db
                .prepare_cached("SELECT seq, hash, content FROM versions WHERE note=?1 ORDER BY seq DESC LIMIT 1")?
                .query_row([note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()?;
            if last.as_ref().is_some_and(|l| l.1 == hash) {
                return Ok(None);
            }
            let before = match &last {
                Some((_, _, bytes)) => Some(NoteContent::decode(bytes, usize::MAX)?),
                None => None,
            };
            let seq = last.map_or(1, |l| l.0 + 1);
            s.db.prepare_cached(
                "INSERT INTO versions(note, seq, at_ms, author, author_id, agent, summary, hash, content)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?
            .execute(params![note, seq, at_ms as i64, author.name, author.id, author.agent, content.summary(before.as_ref()), hash, content.encode()])?;
            Ok(Some(seq as u64))
        })
    }

    /// The versions of a note, the newest first.
    pub fn versions(&self, note: ItemId) -> Result<Vec<VersionInfo>> {
        let v = self
            .db
            .prepare_cached("SELECT seq, at_ms, author, author_id, agent, summary FROM versions WHERE note=?1 ORDER BY seq DESC")?
            .query_map([note], version_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// The content of one version, or None if the note has no such version.
    pub fn version_content(&self, note: ItemId, seq: u64) -> Result<Option<NoteContent>> {
        let bytes: Option<Vec<u8>> = self
            .db
            .prepare_cached("SELECT content FROM versions WHERE note=?1 AND seq=?2")?
            .query_row(params![note, seq as i64], |r| r.get(0))
            .optional()?;
        bytes.map(|b| NoteContent::decode(&b, usize::MAX)).transpose()
    }

    /// Tells the history that an author changes the note now, before the store merges the change.
    /// The run of edits of a different author, of an agent, or with a pause longer than
    /// `pause_ms` ends: the note as it is now becomes a version. Before the first change of an
    /// agent, the note as it is now becomes a version too. Call `edited` after the merge.
    pub fn before_edit(&mut self, note: ItemId, author: &Author, now_ms: u64, pause_ms: u64) -> Result<()> {
        if self.rowid(note).is_err() {
            return Ok(());
        }
        self.batch(|s| {
            let run = s.version_run(note)?;
            match run {
                Some((ref by, last)) if by.id != author.id || by.agent || author.agent || now_ms.saturating_sub(last) > pause_ms => {
                    s.save_version(note, by, last)?;
                    s.db.prepare_cached("DELETE FROM version_runs WHERE note=?1")?.execute([note])?;
                }
                Some(_) => {}
                None => {
                    // The note as it was before the history, or before the agent.
                    let has = s.db.prepare_cached("SELECT 1 FROM versions WHERE note=?1")?.exists([note])?;
                    if !has || author.agent {
                        let by = if has { s.versions(note)?.remove(0).author } else { Author { id: String::new(), name: String::new(), agent: false } };
                        s.save_version(note, &by, now_ms)?;
                    }
                }
            }
            Ok(())
        })
    }

    /// Tells the history that an author changed the note, after the merge. The change of an
    /// agent becomes a version at once. The change of a person continues the run of edits.
    pub fn edited(&mut self, note: ItemId, author: &Author, now_ms: u64) -> Result<()> {
        if author.agent {
            self.save_version(note, author, now_ms)?;
            return Ok(());
        }
        self.db
            .prepare_cached("INSERT OR REPLACE INTO version_runs(note, author, author_id, agent, last_ms) VALUES(?1, ?2, ?3, ?4, ?5)")?
            .execute(params![note, author.name, author.id, author.agent, now_ms as i64])?;
        Ok(())
    }

    /// Ends the run of edits of the note, if any: as at a pause, the note becomes a version.
    /// With `older_than_ms`, only a run with no edit for that time ends. For Save Version and
    /// before the history shows.
    pub fn end_run(&mut self, note: ItemId, now_ms: u64, older_than_ms: Option<u64>) -> Result<Option<u64>> {
        self.batch(|s| {
            let Some((by, last)) = s.version_run(note)? else { return Ok(None) };
            if older_than_ms.is_some_and(|p| now_ms.saturating_sub(last) <= p) {
                return Ok(None);
            }
            s.db.prepare_cached("DELETE FROM version_runs WHERE note=?1")?.execute([note])?;
            if s.rowid(note).is_err() {
                return Ok(None);
            }
            s.save_version(note, &by, last)
        })
    }

    // ---------- the changes of a local agent (F037) ----------

    /// Runs a change of a local agent as one transaction, with a version of the note before and
    /// after it, so that `undo_agent_change` takes it back, also after a restart. A version that
    /// is equal to the last version is not kept.
    pub fn agent_change<T>(&mut self, note: ItemId, agent: &Author, now_ms: u64, f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        self.batch(|s| {
            let you = Author { id: String::new(), name: String::new(), agent: false };
            s.save_version(note, &you, now_ms)?;
            let r = f(s)?;
            if s.rowid(note).is_ok() {
                s.save_version(note, agent, now_ms)?;
            }
            Ok(r)
        })
    }

    /// The last change of an agent that `undo_agent_change` takes back: the newest version of the
    /// note, if an agent made it, the note did not change after it, and a version before it exists.
    pub fn last_agent_change(&mut self, note: ItemId) -> Result<Option<VersionInfo>> {
        let v = self.versions(note)?;
        let Some(last) = v.first() else { return Ok(None) };
        if !last.author.agent || v.len() < 2 || self.rowid(note).is_err() {
            return Ok(None);
        }
        let hash: Vec<u8> =
            self.db.prepare_cached("SELECT hash FROM versions WHERE note=?1 AND seq=?2")?.query_row(params![note, last.seq as i64], |r| r.get(0))?;
        Ok((self.note_content(note)?.hash() == hash).then(|| last.clone()))
    }

    /// Edit › Undo AI Change: makes the note equal to the version before the last change of an
    /// agent, with new changes that sync, and removes the version of the agent. A second undo
    /// takes back the change of the agent before it. False if `last_agent_change` gives none.
    pub fn undo_agent_change(&mut self, note: ItemId) -> Result<bool> {
        self.batch(|s| {
            let Some(last) = s.last_agent_change(note)? else { return Ok(false) };
            let Some(before) = s.versions(note)?.into_iter().find(|v| v.seq < last.seq) else { return Ok(false) };
            let Some(content) = s.version_content(note, before.seq)? else { return Ok(false) };
            s.restore_note(&content)?;
            s.db.prepare_cached("DELETE FROM versions WHERE note=?1 AND seq=?2")?.execute(params![note, last.seq as i64])?;
            Ok(true)
        })
    }

    fn version_run(&self, note: ItemId) -> Result<Option<(Author, u64)>> {
        Ok(self
            .db
            .prepare_cached("SELECT author, author_id, agent, last_ms FROM version_runs WHERE note=?1")?
            .query_row([note], |r| Ok((Author { name: r.get(0)?, id: r.get(1)?, agent: r.get(2)? }, r.get::<_, i64>(3)? as u64)))
            .optional()?)
    }

    /// Keeps each version of the note of the last `keep_all_ms`, and of older versions the last
    /// one of each day (UTC). The newest version always stays. Gives the number of versions that
    /// went.
    pub fn prune_versions(&mut self, note: ItemId, now_ms: u64, keep_all_ms: u64) -> Result<usize> {
        let cut = now_ms.saturating_sub(keep_all_ms);
        let old: Vec<(i64, u64)> = self
            .db
            .prepare_cached("SELECT seq, at_ms FROM versions WHERE note=?1 AND at_ms < ?2 ORDER BY seq DESC")?
            .query_map(params![note, cut as i64], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))?
            .collect::<rusqlite::Result<_>>()?;
        let newest: Option<i64> = self.db.prepare_cached("SELECT max(seq) FROM versions WHERE note=?1")?.query_row([note], |r| r.get(0))?;
        let mut days = HashSet::new();
        let mut gone = 0;
        for (seq, at) in old {
            if !days.insert(at / DAY_MS) && Some(seq) != newest {
                gone += self.db.prepare_cached("DELETE FROM versions WHERE note=?1 AND seq=?2")?.execute(params![note, seq])?;
            }
        }
        Ok(gone)
    }
}
