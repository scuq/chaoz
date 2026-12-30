//! The store: items, the tree with its move log, fields, and text in one SQLite file.

use crate::hlc::{Clock, Hlc, Stamp, wall_ms};
use crate::{Error, ItemId, Result, chunks, keys, notes};
use loro::{ExportMode, LoroDoc, UpdateOptions, VersionVector, ID};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc;
use std::thread::JoinHandle;

/// The number of Loro documents that stay loaded in memory.
const DOC_CACHE: usize = 64;
/// `maintain` writes one snapshot of a document that has this number of saved updates or more.
const COMPACT_AFTER: u32 = 32;
/// A save writes the snapshot itself only after this number of updates, if `maintain` did not run.
const COMPACT_INLINE: u32 = 512;
/// The longest time that one call of `maintain` merges the full-text index.
const MAINTAIN_TIME: std::time::Duration = std::time::Duration::from_millis(50);
/// The time between two checkpoints of the write-ahead log in the background.
const CHECKPOINT_EVERY: std::time::Duration = std::time::Duration::from_millis(500);
/// The name of the text container in each Loro document.
const TEXT: &str = "t";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS items(
    rowid INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    parent BLOB,
    key TEXT NOT NULL DEFAULT '',
    state INTEGER NOT NULL DEFAULT 0,
    state_ts INTEGER NOT NULL DEFAULT 0,
    state_dev INTEGER NOT NULL DEFAULT 0,
    created INTEGER NOT NULL,
    changed INTEGER NOT NULL,
    state_seq INTEGER NOT NULL DEFAULT 0,
    text_seq INTEGER NOT NULL DEFAULT 0,
    text_own INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS items_parent ON items(parent, key, id);
CREATE INDEX IF NOT EXISTS items_changed ON items(changed);
-- The notes (the items under the root) by their last change, for the note list.
CREATE INDEX IF NOT EXISTS items_notes ON items(changed) WHERE parent = x'00000000000000000000000000000000';
-- Only items with a task state. Open reads the clock from it, not from a scan of each item.
CREATE INDEX IF NOT EXISTS items_state_ts ON items(state_ts) WHERE state_ts > 0;
CREATE TABLE IF NOT EXISTS moves(
    ts INTEGER NOT NULL, dev INTEGER NOT NULL, item BLOB NOT NULL,
    old_parent BLOB, old_key TEXT NOT NULL, new_parent BLOB NOT NULL, new_key TEXT NOT NULL,
    applied INTEGER NOT NULL,
    seq INTEGER NOT NULL DEFAULT 1, note_from BLOB, note_to BLOB,
    PRIMARY KEY(ts, dev)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS moves_item ON moves(item, ts);
CREATE TABLE IF NOT EXISTS docs(item INTEGER PRIMARY KEY, snapshot BLOB NOT NULL);
-- The version of the text of an item at a version of the store, so that an export sends only the
-- text changes after it.
CREATE TABLE IF NOT EXISTS text_marks(item INTEGER NOT NULL, seq INTEGER NOT NULL, vv BLOB NOT NULL,
    PRIMARY KEY(item, seq)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS doc_updates(item INTEGER NOT NULL, seq INTEGER NOT NULL, data BLOB NOT NULL,
    PRIMARY KEY(item, seq)) WITHOUT ROWID;
-- The text of each item, in chunks for the search index (the only copy of the plain text).
-- `ord` orders the chunks of an item, and `len16` is the length of the text in UTF-16 units: the
-- start of a chunk in the text is the sum of the lengths before it (F052). A chunk of schema 2
-- has no length.
CREATE TABLE IF NOT EXISTS chunks(rowid INTEGER PRIMARY KEY, item INTEGER NOT NULL, ord INTEGER NOT NULL, text TEXT NOT NULL, len16 INTEGER);
CREATE INDEX IF NOT EXISTS chunks_item ON chunks(item, ord);
CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(text, content='chunks', content_rowid='rowid',
    prefix='2 3', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER IF NOT EXISTS chunks_ai AFTER INSERT ON chunks BEGIN
    INSERT INTO search(rowid, text) VALUES (new.rowid, new.text); END;
CREATE TRIGGER IF NOT EXISTS chunks_ad AFTER DELETE ON chunks BEGIN
    INSERT INTO search(search, rowid, text) VALUES ('delete', old.rowid, old.text); END;
";

/// The indexes on the columns of schema 2. An old store gets the columns first (`migrate`).
const INDEXES: &str = "
CREATE INDEX IF NOT EXISTS moves_seq ON moves(seq);
CREATE INDEX IF NOT EXISTS items_text_seq ON items(text_seq);
CREATE INDEX IF NOT EXISTS items_state_seq ON items(state_seq) WHERE state_seq > 0;
";

/// The schema of this build. Schema 2 gives each change a version of the store and each move
/// the notes that it changes (ADR-029).
const SCHEMA_VERSION: i64 = 3;
/// The pages of merge work of the full-text index in a save that changed it (F052).
const MERGE_PAGES: i64 = 8;
/// The chunks of schema 2 that one call of maintain gives a length (F052).
const LENGTHS_PER_MAINTAIN: usize = 2_000;

/// Brings the chunks of a store of schema 2 to schema 3, before the schema runs: the start of
/// a chunk becomes its order key, which keeps the order, and each chunk gets a length.
fn migrate_chunks(db: &Connection) -> Result<()> {
    let old: i64 = db.query_row("SELECT count(*) FROM pragma_table_info('chunks') WHERE name='start'", [], |r| r.get(0))?;
    if old > 0 {
        db.execute_batch(
            "BEGIN IMMEDIATE;
             ALTER TABLE chunks RENAME COLUMN start TO ord;
             ALTER TABLE chunks ADD COLUMN len16 INTEGER;
             COMMIT;",
        )?;
    }
    Ok(())
}

/// Brings a store of schema 1 to schema 2, once: the new columns, the version 1 for each change
/// that is there, and the notes of each move, from a replay of the move log in memory.
fn migrate(db: &Connection) -> Result<()> {
    let has = |table: &str, column: &str| -> Result<bool> {
        Ok(db.query_row("SELECT count(*) FROM pragma_table_info(?1) WHERE name=?2", [table, column], |r| r.get::<_, i64>(0))? > 0)
    };
    if has("moves", "seq")? && has("flags", "seq")? {
        return Ok(());
    }
    db.execute_batch("BEGIN IMMEDIATE")?;
    let r = (|| -> Result<()> {
        if !has("moves", "seq")? {
            db.execute_batch(
                "ALTER TABLE moves ADD COLUMN seq INTEGER NOT NULL DEFAULT 1;
                 ALTER TABLE moves ADD COLUMN note_from BLOB;
                 ALTER TABLE moves ADD COLUMN note_to BLOB;
                 ALTER TABLE items ADD COLUMN state_seq INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE items ADD COLUMN text_seq INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE items ADD COLUMN text_own INTEGER NOT NULL DEFAULT 0;
                 UPDATE items SET state_seq = 1 WHERE state_ts > 0;
                 UPDATE items SET text_seq = 1, text_own = 1 WHERE rowid IN (SELECT item FROM docs);",
            )?;
            let moves: Vec<(i64, i64, ItemId, ItemId, bool)> = db
                .prepare("SELECT ts, dev, item, new_parent, applied FROM moves ORDER BY ts, dev")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut parent: HashMap<ItemId, ItemId> = HashMap::new();
            // The note that an item directly in the trash came from.
            let mut came_from: HashMap<ItemId, Option<ItemId>> = HashMap::new();
            let home = |parent: &HashMap<ItemId, ItemId>, came_from: &HashMap<ItemId, Option<ItemId>>, id: ItemId| {
                let mut cur = id;
                loop {
                    match parent.get(&cur) {
                        Some(&ItemId::ROOT) => return Some(cur),
                        Some(&ItemId::TRASH) => return came_from.get(&cur).copied().flatten(),
                        Some(&p) => cur = p,
                        None => return None,
                    }
                }
            };
            let mut tag = db.prepare("UPDATE moves SET note_from=?1, note_to=?2 WHERE ts=?3 AND dev=?4")?;
            for (ts, dev, item, new_parent, applied) in moves {
                let from = home(&parent, &came_from, item);
                let to = match new_parent {
                    ItemId::ROOT => Some(item),
                    ItemId::TRASH => None,
                    p => home(&parent, &came_from, p),
                };
                tag.execute(params![from, to, ts, dev])?;
                if applied {
                    parent.insert(item, new_parent);
                    if new_parent == ItemId::TRASH {
                        came_from.insert(item, from);
                    }
                }
            }
        }
        if !has("flags", "seq")? {
            db.execute_batch("ALTER TABLE flags ADD COLUMN seq INTEGER NOT NULL DEFAULT 1;")?;
        }
        db.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('schema', ?1)", [SCHEMA_VERSION])?;
        db.execute("INSERT OR IGNORE INTO meta(key, value) VALUES('seq', 1)", [])?;
        Ok(())
    })();
    db.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
    r
}

/// Settings to open a store.
#[derive(Default)]
pub struct Options {
    /// The device id of a new store. The default is a random id. An existing store keeps its id.
    pub device: Option<u64>,
    /// The wall clock. The default is the system clock.
    pub clock: Option<Clock>,
    /// The key that encrypts the file as a whole. Only a build with the feature `sqlcipher`
    /// takes a key: a build with no encryption gives `Error::Key`.
    pub key: Option<[u8; 32]>,
    /// No thread of the store copies the write-ahead log: each commit that makes the log longer
    /// than 1,000 pages copies it. For a process with many open stores, such as the server.
    pub no_checkpoint_thread: bool,
    /// Where the store keeps the bytes of its attachments. The default is the directory
    /// `<store file>.files/` next to the store.
    pub attachment_files: Option<Box<dyn crate::attach::AttachmentFiles>>,
}

/// The task state of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    /// The item is not a task.
    None = 0,
    Open = 1,
    Done = 2,
}

impl State {
    fn from_i64(v: i64) -> State {
        match v {
            1 => State::Open,
            2 => State::Done,
            _ => State::None,
        }
    }
}

/// An item as the store holds it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    /// None for the root, the trash, and an item that no move has put in the tree.
    pub parent: Option<ItemId>,
    /// The fractional order key among the siblings.
    pub key: String,
    pub text: String,
    pub state: State,
    pub created_ms: u64,
    pub changed_ms: u64,
}

/// Where a create or a move puts an item. The core reads at most the two neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// The first child of the item.
    FirstIn(ItemId),
    /// The last child of the item.
    LastIn(ItemId),
    /// The next sibling after the item.
    After(ItemId),
    /// The sibling before the item.
    Before(ItemId),
}

/// A change of the text of an item.
#[derive(Clone, Copy, Debug)]
pub enum TextChange<'a> {
    /// The new full text. The core finds the change.
    Replace(&'a str),
    /// Replace `delete` UTF-16 units at the UTF-16 offset `at` with `insert`.
    Splice { at: usize, delete: usize, insert: &'a str },
}

/// One move operation: create, move, and delete are all moves (ADR-004).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveOp {
    pub stamp: Stamp,
    pub item: ItemId,
    pub parent: ItemId,
    pub key: String,
    /// The note that the item leaves, as the device of the move saw it. None for a new item.
    pub from: Option<ItemId>,
    /// The note that the item goes into. None for a move to the trash. A move between two
    /// notes names both, so that a server can check the right to write each of them (ADR-029).
    pub to: Option<ItemId>,
}

/// The result of a merge of remote move operations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    /// New operations, after the operations that the store had already were removed.
    pub received: usize,
    /// Local operations that the merge undid and applied again.
    pub redone: usize,
    /// Operations that were skipped because they made a cycle.
    pub skipped: usize,
}

pub(crate) struct Cached {
    pub(crate) doc: LoroDoc,
    saved: VersionVector,
    updates: u32,
    tick: u64,
    /// The chunks of the text in the index, after the first save of this document.
    chunks: Option<chunks::Chunks>,
}

/// One store of items in one SQLite file.
pub struct Store {
    pub(crate) db: Connection,
    pub(crate) hlc: Hlc,
    pub(crate) docs: HashMap<i64, Cached>,
    tick: u64,
    depth: u32,
    /// The `data_version` of SQLite at the last check: a different value means that a different
    /// connection wrote, for example `chaoz mcp` or `chaoz sync --watch` next to the app.
    seen: u64,
    checkpointer: Option<(mpsc::Sender<()>, JoinHandle<()>)>,
    /// The store file. The attachments are in a directory next to it.
    pub(crate) path: std::path::PathBuf,
    pub(crate) files: Box<dyn crate::attach::AttachmentFiles>,
}

impl Drop for Store {
    fn drop(&mut self) {
        if let Some((stop, handle)) = self.checkpointer.take() {
            drop(stop);
            let _ = handle.join();
        }
    }
}

/// Copies the write-ahead log into the database in a second connection, so that no commit
/// of the store waits for a checkpoint. A passive checkpoint does not take the write lock.
/// The thread does no other writes: a save that waits for a lock waits in steps of milliseconds.
fn start_checkpointer(path: &Path, key: Option<&[u8; 32]>) -> Result<(mpsc::Sender<()>, JoinHandle<()>)> {
    let c = Connection::open(path)?;
    if let Some(key) = key {
        unlock(&c, key)?;
    }
    let (tx, rx) = mpsc::channel::<()>();
    let h = std::thread::spawn(move || {
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(CHECKPOINT_EVERY) {
            let _ = c.execute_batch("PRAGMA wal_checkpoint(PASSIVE)");
        }
        let _ = c.execute_batch("PRAGMA wal_checkpoint(PASSIVE)");
    });
    Ok((tx, h))
}

/// Gives the key to SQLCipher. It must come before each other statement of the connection.
fn unlock(db: &Connection, key: &[u8; 32]) -> Result<()> {
    // SQLite with no encryption ignores `PRAGMA key` and writes plain text.
    let cipher: Option<String> = db.query_row("PRAGMA cipher_version", [], |r| r.get(0)).optional()?;
    if cipher.is_none() {
        return Err(Error::Key("this build has no encryption: build the core with the feature sqlcipher"));
    }
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    db.pragma_update(None, "key", format!("x'{hex}'"))?;
    db.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| Error::Key("cannot open the store: wrong key, or a damaged file"))?;
    Ok(())
}

impl Store {
    /// Opens or creates the store at the path, with the system clock.
    pub fn open(path: impl AsRef<Path>) -> Result<Store> {
        Self::open_with(path, Options::default())
    }

    /// Opens or creates the store at the path.
    pub fn open_with(path: impl AsRef<Path>, opts: Options) -> Result<Store> {
        let path = path.as_ref();
        let db = Connection::open(path)?;
        if let Some(key) = &opts.key {
            unlock(&db, key)?;
        }
        // No memory map: with a cold cache, each page of a map is one page fault with no
        // read-ahead. The first search after a cold start of the 1,000,000-item benchmark took
        // 71 ms with the map and 41 ms without it.
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA cache_size=-65536;
             PRAGMA mmap_size=0; PRAGMA wal_autocheckpoint=0; PRAGMA journal_size_limit=67108864;",
        )?;
        // A browser has no write-ahead log for SQLite on OPFS. A journal that keeps its file and
        // only truncates it saves the change of the file pool at each commit (F052).
        #[cfg(target_family = "wasm")]
        db.execute_batch("PRAGMA journal_mode=TRUNCATE;")?;
        migrate_chunks(&db)?;
        db.execute_batch(SCHEMA)?;
        db.execute_batch(notes::SCHEMA)?;
        db.execute_batch(crate::peer::SCHEMA)?;
        db.execute_batch(crate::attach::SCHEMA)?;
        db.execute_batch(crate::version::SCHEMA)?;
        db.execute_batch(crate::help::SCHEMA)?;
        migrate(&db)?;
        // Written only if an index is missing: a write at each open shows as a change in each
        // other process.
        let indexes: i64 = db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='index' AND name IN ('moves_seq', 'items_text_seq', 'items_state_seq')",
            [],
            |r| r.get(0),
        )?;
        if indexes < 3 {
            db.execute_batch(INDEXES)?;
        }
        // `maintain` merges the segments of the full-text index, not a save (principle 1). Only when
        // 16 segments collect on one level does a save merge them.
        // Written only once: a write at each open would show as a change in each other process.
        let set: i64 = db.query_row(
            "SELECT count(*) FROM search_config WHERE (k='automerge' AND v=0) OR (k='crisismerge' AND v=16)",
            [],
            |r| r.get(0),
        )?;
        if set < 2 {
            db.execute_batch(
                "INSERT INTO search(search, rank) VALUES('automerge', 0);
                 INSERT INTO search(search, rank) VALUES('crisismerge', 16);",
            )?;
        }
        // The command-line tool can write to the same store while the app is open.
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let stored: Option<i64> =
            db.query_row("SELECT value FROM meta WHERE key='device'", [], |r| r.get(0)).optional()?;
        let dev = match stored {
            Some(d) => d as u64,
            None => {
                // Below 2^63, so that SQLite and Rust sort device ids the same way.
                let d = opts.device.unwrap_or_else(|| u64::from_le_bytes(ItemId::new().0[8..].try_into().unwrap())) >> 1;
                let d = d.max(1);
                // A new store derives tags and open tasks on each save: no backfill (F024).
                db.execute(
                    "INSERT INTO meta(key, value) VALUES('device', ?1), ('schema', ?2), ('derived', ?3), ('seq', 1)",
                    params![d as i64, SCHEMA_VERSION, crate::notes::DERIVED],
                )?;
                d
            }
        };
        notes::backfill(&db)?;
        for fixed in [ItemId::ROOT, ItemId::TRASH] {
            db.execute("INSERT OR IGNORE INTO items(id, created, changed) VALUES(?1, 0, 0)", [fixed])?;
        }
        let last = last_stamp(&db)?;
        let seen = db.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))? as u64;
        let clock = opts.clock.unwrap_or_else(|| {
            Box::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64)
        });
        let checkpointer = if opts.no_checkpoint_thread {
            db.execute_batch("PRAGMA wal_autocheckpoint=1000")?;
            None
        } else {
            Some(start_checkpointer(path, opts.key.as_ref())?)
        };
        let mut store = Store {
            db,
            hlc: Hlc::new(dev, last, clock),
            docs: HashMap::new(),
            tick: 0,
            depth: 0,
            seen,
            checkpointer,
            path: path.to_path_buf(),
            files: Box::new(crate::attach::DirectoryFiles::new("")),
        };
        store.files = opts.attachment_files.unwrap_or_else(|| Box::new(crate::attach::DirectoryFiles::new(store.attachment_dir())));
        Ok(store)
    }

    /// The device id of this store.
    pub fn device(&self) -> u64 {
        self.hlc.dev
    }

    /// A number that changes when another connection, for example the command-line tool,
    /// commits a change to the store file. Changes of this store do not change it.
    pub fn data_version(&self) -> Result<u64> {
        Ok(self.db.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))? as u64)
    }

    /// The largest timestamp that this store gave or received.
    pub fn last_ts(&self) -> u64 {
        self.hlc.last()
    }

    /// The version of the store: a number that grows with each change that sync sends. A local
    /// change and a change from a different device both get the next version.
    pub fn version(&self) -> Result<u64> {
        Ok(self.db.prepare_cached("SELECT value FROM meta WHERE key='seq'")?.query_row([], |r| r.get::<_, i64>(0))? as u64)
    }

    /// The next version, for one change.
    pub(crate) fn next_seq(&self) -> Result<i64> {
        Ok(self.db.prepare_cached("UPDATE meta SET value=value+1 WHERE key='seq' RETURNING value")?.query_row([], |r| r.get(0))?)
    }

    /// Runs `f` in one transaction. Each change of `f` stays, or none does.
    pub fn batch<T>(&mut self, f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        // The outer transaction takes the write lock at its start. A deferred transaction that
        // read first fails at once if the background connection wrote in between.
        let outer = self.depth == 0;
        self.depth += 1;
        let name = format!("s{}", self.depth);
        let begin = if outer { "BEGIN IMMEDIATE".to_string() } else { format!("SAVEPOINT {name}") };
        let r = match self.db.execute_batch(&begin) {
            Ok(()) => if outer { self.catch_up() } else { Ok(()) }.and_then(|()| f(self)),
            Err(e) => {
                self.depth -= 1;
                return Err(e.into());
            }
        };
        let end = match (&r, outer) {
            (Ok(_), true) => self.db.execute_batch("COMMIT"),
            (Ok(_), false) => self.db.execute_batch(&format!("RELEASE {name}")),
            (Err(_), _) => {
                // The documents in memory can have changes that the rollback removed.
                self.docs.clear();
                if outer {
                    self.db.execute_batch("ROLLBACK")
                } else {
                    self.db.execute_batch(&format!("ROLLBACK TO {name}; RELEASE {name}"))
                }
            }
        };
        self.depth -= 1;
        end?;
        r
    }

    /// After a write of a different process to the store file: the documents in memory can miss
    /// its text changes, and the clock can be behind its stamps. Both processes have the device id
    /// of the store, so a stale document or clock gives an operation id twice. Each batch calls it
    /// with the write lock, so no other write comes until the commit. A long-running reader, for
    /// example `chaoz mcp`, calls it before a read of a document.
    pub fn catch_up(&mut self) -> Result<()> {
        let v = self.data_version()?;
        if v != self.seen {
            self.docs.clear();
            self.hlc.observe(last_stamp(&self.db)?);
            self.seen = v;
        }
        Ok(())
    }

    /// Gives up to `max` chunks of schema 2 their length in UTF-16 units. Gives the number that
    /// it did: 0 if each chunk has its length. `maintain` does a part at each call.
    pub fn fill_lengths(&mut self, max: usize) -> Result<usize> {
        self.batch(|s| {
            let rows: Vec<(i64, String)> = s
                .db
                .prepare_cached("SELECT rowid, text FROM chunks WHERE len16 IS NULL LIMIT ?1")?
                .query_map([max as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut set = s.db.prepare_cached("UPDATE chunks SET len16=?1 WHERE rowid=?2")?;
            for (rowid, text) in &rows {
                set.execute(params![chunks::utf16_len(text) as i64, rowid])?;
            }
            Ok(rows.len())
        })
    }

    /// Work for a quiet moment, for example after two seconds with no typing: merges the
    /// segments of the full-text index, and writes one snapshot for each text document with
    /// many saved updates, so that saves, loads, and searches stay fast.
    pub fn maintain(&mut self) -> Result<()> {
        let many: Vec<i64> = self
            .db
            .prepare("SELECT item FROM doc_updates GROUP BY item HAVING count(*) >= ?1")?
            .query_map([COMPACT_AFTER], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        // The lengths of chunks of schema 2, a part at each call: the search reads the text of a
        // chunk with no length (F052).
        self.fill_lengths(LENGTHS_PER_MAINTAIN)?;
        // Merge steps of the full-text index until no work is left or the time is used.
        // A browser has no monotonic clock for WebAssembly: the clock of the store measures there.
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        let start = std::time::Instant::now();
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        let elapsed = |_: &Store| start.elapsed();
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        let start = self.hlc.wall_now();
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        let elapsed = |s: &Store| std::time::Duration::from_millis(s.hlc.wall_now().saturating_sub(start));
        while elapsed(self) < MAINTAIN_TIME {
            let before = self.db.total_changes();
            self.batch(|s| Ok(s.db.execute("INSERT INTO search(search, rank) VALUES('merge', 500)", [])?))?;
            if self.db.total_changes() == before {
                break;
            }
        }
        for rowid in many {
            self.batch(|s| {
                s.doc(rowid)?;
                let Store { db, docs, .. } = s;
                compact(db, docs.get_mut(&rowid).expect("doc loaded it"), rowid)
            })?;
        }
        Ok(())
    }

    /// Work after a bulk import: merges the full-text index into one segment and writes one
    /// snapshot for each text document with saved updates. This can take seconds.
    pub fn optimize(&mut self) -> Result<()> {
        self.batch(|s| Ok(s.db.execute("INSERT INTO search(search) VALUES('optimize')", [])?))?;
        let all: Vec<i64> = self
            .db
            .prepare("SELECT DISTINCT item FROM doc_updates")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for rowid in all {
            self.batch(|s| {
                s.doc(rowid)?;
                let Store { db, docs, .. } = s;
                compact(db, docs.get_mut(&rowid).expect("doc loaded it"), rowid)
            })?;
        }
        // The import wrote much to the write-ahead log: copy it now and make the file small.
        self.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
        Ok(())
    }

    // ---------- read ----------

    /// The item with this id.
    pub fn get(&self, id: ItemId) -> Result<Item> {
        self.db
            .prepare_cached(
                "SELECT parent, key, (SELECT group_concat(text, '' ORDER BY ord) FROM chunks WHERE item=items.rowid),
                        state, created, changed FROM items WHERE id=?1",
            )?
            .query_row([id], |r| {
                Ok(Item {
                    id,
                    parent: r.get(0)?,
                    key: r.get(1)?,
                    text: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    state: State::from_i64(r.get(3)?),
                    created_ms: r.get::<_, i64>(4)? as u64,
                    changed_ms: r.get::<_, i64>(5)? as u64,
                })
            })
            .optional()?
            .ok_or(Error::NotFound(id))
    }

    /// The children of an item, in order.
    pub fn children(&self, parent: ItemId) -> Result<Vec<ItemId>> {
        let mut st = self.db.prepare_cached("SELECT id FROM items WHERE parent=?1 ORDER BY key, id")?;
        let v = st.query_map([parent], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Each item below `id`, depth first in the order of the outline, with its parent and its text.
    /// One call for the outline of a note (F018). One recursive query gives the items with the
    /// children of each parent in their order; the walk puts each branch after its item. An
    /// outline of 10,000 items takes about 15 ms in a browser, against 120 ms with one query for
    /// each item (F058).
    pub fn subtree(&self, id: ItemId) -> Result<Vec<(ItemId, ItemId, String, State)>> {
        let mut st = self.db.prepare_cached(
            "WITH RECURSIVE t(id) AS (
                 SELECT id FROM items WHERE parent=?1
                 UNION ALL SELECT i.id FROM items i JOIN t ON i.parent=t.id
             )
             SELECT i.id, i.parent, (SELECT group_concat(text, '' ORDER BY ord) FROM chunks WHERE item=i.rowid), i.state
             FROM t JOIN items i ON i.id=t.id ORDER BY i.parent, i.key, i.id",
        )?;
        let all = st
            .query_map([id], |r| {
                Ok((
                    r.get::<_, ItemId>(0)?,
                    r.get::<_, ItemId>(1)?,
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    State::from_i64(r.get(3)?),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // The children of each parent are one run of `all`, in their order.
        let mut runs: HashMap<ItemId, (usize, usize)> = HashMap::new();
        for (i, e) in all.iter().enumerate() {
            runs.entry(e.1).and_modify(|r| r.1 = i + 1).or_insert((i, i + 1));
        }
        let mut slots: Vec<Option<(ItemId, ItemId, String, State)>> = all.into_iter().map(Some).collect();
        let mut out = Vec::with_capacity(slots.len());
        // A stack of the runs that the walk is in, with the next index of each.
        let mut stack: Vec<(usize, usize)> = runs.get(&id).copied().into_iter().collect();
        while let Some(top) = stack.last_mut() {
            if top.0 == top.1 {
                stack.pop();
                continue;
            }
            let i = top.0;
            top.0 += 1;
            let e = slots[i].take().expect("each item once");
            let kids = runs.get(&e.0).copied();
            out.push(e);
            if let Some(r) = kids {
                stack.push(r);
            }
        }
        Ok(out)
    }

    /// True if the item is in the trash, also below a deleted item.
    pub fn in_trash(&self, id: ItemId) -> Result<bool> {
        Ok(id != ItemId::TRASH && self.is_ancestor(ItemId::TRASH, id)?)
    }

    /// Each item with its parent and key, sorted by id. For tests and checks.
    #[doc(hidden)]
    pub fn tree_dump(&self) -> Result<Vec<(ItemId, Option<ItemId>, String)>> {
        let mut st = self.db.prepare("SELECT id, parent, key FROM items ORDER BY id")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    // ---------- tree ----------

    /// Creates an item with a text at a position.
    pub fn create(&mut self, pos: Position, text: &str) -> Result<ItemId> {
        self.batch(|s| {
            let id = ItemId::new();
            let (parent, key) = s.key_for(pos, id)?;
            s.writable(parent)?;
            let stamp = s.hlc.now();
            let w = wall_ms(stamp.ts) as i64;
            let seq = s.next_seq()?;
            s.db.prepare_cached("INSERT INTO items(id, created, changed, text_seq, text_own) VALUES(?1, ?2, ?2, ?3, ?3)")?
                .execute(params![id, w, seq])?;
            let rowid = s.db.last_insert_rowid();
            let doc = LoroDoc::new();
            doc.set_peer_id(s.hlc.dev)?;
            doc.set_change_merge_interval(MERGE_S);
            if !text.is_empty() {
                doc.get_text(TEXT).insert(0, text)?;
            }
            doc.set_next_commit_timestamp(w / 1000);
            doc.commit();
            s.db.prepare_cached("INSERT INTO docs(item, snapshot) VALUES(?1, ?2)")?
                .execute(params![rowid, doc.export(ExportMode::Snapshot)?])?;
            s.cache(rowid, doc, 0);
            reindex(&s.db, rowid, text)?;
            let (from, to) = s.notes_of_move(id, parent)?;
            s.apply_move(&MoveOp { stamp, item: id, parent, key, from, to }, None)?;
            s.touch_note(s.note_of(id)?, w)?;
            Ok(id)
        })
    }

    /// Moves an item to a position, with its children.
    pub fn move_to(&mut self, id: ItemId, pos: Position) -> Result<()> {
        self.batch(|s| {
            if id.is_fixed() {
                return Err(Error::Fixed(id));
            }
            s.rowid(id)?;
            let (parent, key) = s.key_for(pos, id)?;
            if s.is_ancestor(id, parent)? {
                return Err(Error::Cycle(id));
            }
            s.writable(id)?;
            s.writable(parent)?;
            let stamp = s.hlc.now();
            let before = s.note_of(id)?;
            let (from, to) = s.notes_of_move(id, parent)?;
            s.apply_move(&MoveOp { stamp, item: id, parent, key, from, to }, None)?;
            let w = wall_ms(stamp.ts) as i64;
            s.touch_note(before, w)?;
            s.touch_note(s.note_of(id)?, w)?;
            Ok(())
        })
    }

    /// Moves an item, with its children, below a parent with an exact order key, for a restore
    /// of a version. The key can be equal to the key of a sibling: the id orders them.
    pub(crate) fn move_exact(&mut self, id: ItemId, parent: ItemId, key: &str) -> Result<()> {
        self.batch(|s| {
            if id.is_fixed() {
                return Err(Error::Fixed(id));
            }
            s.rowid(id)?;
            s.rowid(parent)?;
            if s.is_ancestor(id, parent)? {
                return Err(Error::Cycle(id));
            }
            s.writable(id)?;
            s.writable(parent)?;
            let stamp = s.hlc.now();
            let before = s.note_of(id)?;
            let (from, to) = s.notes_of_move(id, parent)?;
            s.apply_move(&MoveOp { stamp, item: id, parent, key: key.to_string(), from, to }, None)?;
            let w = wall_ms(stamp.ts) as i64;
            s.touch_note(before, w)?;
            s.touch_note(s.note_of(id)?, w)?;
            Ok(())
        })
    }

    /// Moves an item, with its children, to the end of the trash.
    pub fn delete(&mut self, id: ItemId) -> Result<()> {
        if self.get(id)?.parent == Some(ItemId::TRASH) {
            return Ok(());
        }
        self.move_to(id, Position::LastIn(ItemId::TRASH))
    }

    /// Moves an item from the trash back to its old position. If its old parent is in the trash
    /// or does not exist, the item goes to the end of the root.
    pub fn restore(&mut self, id: ItemId) -> Result<()> {
        self.batch(|s| {
            if s.get(id)?.parent != Some(ItemId::TRASH) {
                return Err(Error::Position("the item is not directly in the trash"));
            }
            s.writable(id)?;
            let prev: Option<(Option<ItemId>, String)> = s
                .db
                .prepare_cached(
                    "SELECT old_parent, old_key FROM moves WHERE item=?1 AND new_parent=?2 AND applied=1 ORDER BY ts DESC LIMIT 1",
                )?
                .query_row(params![id, ItemId::TRASH], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let (parent, key) = match prev {
                Some((Some(p), k))
                    if p != ItemId::TRASH && s.rowid(p).is_ok() && !s.in_trash(p)? && s.is_ancestor(ItemId::ROOT, p)? =>
                {
                    let next = s.neighbour_key(p, &k, id, true)?;
                    (p, keys::between(Some(&k), next.as_deref())?)
                }
                _ => s.key_for(Position::LastIn(ItemId::ROOT), id)?,
            };
            let stamp = s.hlc.now();
            let (from, to) = s.notes_of_move(id, parent)?;
            s.apply_move(&MoveOp { stamp, item: id, parent, key, from, to }, None)?;
            Ok(())
        })
    }

    /// The move operations with a timestamp at or after `since`, in order. Sync sends these.
    pub fn moves_since(&self, since: u64) -> Result<Vec<MoveOp>> {
        let mut st = self
            .db
            .prepare_cached(&format!("SELECT {MOVE_COLUMNS} FROM moves WHERE ts>=?1 ORDER BY ts, dev"))?;
        let v = st
            .query_map([since as i64], move_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Merges move operations from other devices (Kleppmann et al., 2021): undo the local moves
    /// at or after the oldest new operation, then apply all of them in timestamp order.
    /// A move that makes a cycle is skipped. Operations that the store has already are ignored.
    pub fn apply_moves(&mut self, ops: &[MoveOp]) -> Result<MergeReport> {
        for op in ops {
            self.hlc.check(op.stamp.ts)?;
        }
        let mut seen = HashSet::new();
        let mut new = Vec::new();
        {
            let mut st = self.db.prepare_cached("SELECT 1 FROM moves WHERE ts=?1 AND dev=?2")?;
            for op in ops {
                if seen.insert(op.stamp)
                    && !st.exists(params![op.stamp.ts as i64, op.stamp.dev as i64])?
                {
                    new.push(op.clone());
                }
            }
        }
        let Some(tmin) = new.iter().map(|o| o.stamp.ts).min() else {
            return Ok(MergeReport::default());
        };
        let tmax = new.iter().map(|o| o.stamp.ts).max().unwrap();
        let report = self.batch(|s| {
            let (redone, skipped) = s.replay(tmin, &new, &HashSet::new())?;
            Ok(MergeReport { received: new.len(), redone, skipped })
        })?;
        self.hlc.observe(tmax);
        Ok(report)
    }

    /// Writes the move log again from the timestamp `tmin`: takes back each move at or after
    /// it, then applies in timestamp order the moves that were there, without those of `remove`,
    /// and the moves of `new`. A move that was there keeps its version. Gives the number of
    /// moves that were there and the number of moves that a cycle skipped. Call it in a batch.
    pub(crate) fn replay(&mut self, tmin: u64, new: &[MoveOp], remove: &HashSet<Stamp>) -> Result<(usize, usize)> {
        let local: Vec<(MoveOp, bool, Option<ItemId>, String, i64)> = self
            .db
            .prepare_cached(&format!(
                "SELECT {MOVE_COLUMNS}, applied, old_parent, old_key, seq FROM moves WHERE ts>=?1 ORDER BY ts DESC, dev DESC"
            ))?
            .query_map([tmin as i64], |r| Ok((move_row(r)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        {
            let mut undo = self.db.prepare_cached("UPDATE items SET parent=?1, key=?2 WHERE id=?3")?;
            for (op, applied, old_parent, old_key, _) in &local {
                if *applied {
                    undo.execute(params![old_parent, old_key, op.item])?;
                }
            }
        }
        self.db.execute("DELETE FROM moves WHERE ts>=?1", [tmin as i64])?;
        let redone = local.len();
        let mut all: Vec<(MoveOp, Option<i64>)> =
            local.into_iter().filter(|x| !remove.contains(&x.0.stamp)).map(|x| (x.0, Some(x.4))).collect();
        all.extend(new.iter().cloned().map(|op| (op, None)));
        all.sort_by_key(|o| o.0.stamp);
        let mut skipped = 0;
        for (op, seq) in &all {
            if !self.apply_move(op, *seq)? {
                skipped += 1;
            }
        }
        Ok((redone, skipped))
    }

    // ---------- text ----------

    /// Saves a change of the text of an item: the Loro document, the text, and the search index.
    pub fn save_text(&mut self, id: ItemId, change: TextChange<'_>) -> Result<()> {
        self.batch(|s| {
            s.writable(id)?;
            let rowid = s.rowid(id)?;
            let wall = (s.hlc.wall_now() / 1000) as i64;
            let c = s.doc(rowid)?;
            let t = c.doc.get_text(TEXT);
            match change {
                TextChange::Replace(new) => {
                    t.update(new, UpdateOptions::default()).map_err(|e| Error::Text(format!("{e:?}")))?
                }
                TextChange::Splice { at, delete, insert } => {
                    let len = t.len_utf16();
                    if at > len || delete > len - at {
                        return Err(Error::Position("the text range is outside the text"));
                    }
                    t.splice_utf16(at, delete, insert)?;
                }
            }
            // The change carries its time: a device that merges it later knows when it was (F120).
            c.doc.set_next_commit_timestamp(wall);
            c.doc.commit();
            s.persist(rowid, true)?;
            // The note gets the changed time of the item, which persist set if the text changed.
            let w: i64 = s.db.prepare_cached("SELECT changed FROM items WHERE rowid=?1")?.query_row([rowid], |r| r.get(0))?;
            s.touch_note(s.note_of(id)?, w)
        })
    }

    /// The version of the text of an item, for `text_updates` of another device.
    pub fn text_version(&mut self, id: ItemId) -> Result<Vec<u8>> {
        let rowid = self.rowid(id)?;
        Ok(self.doc(rowid)?.doc.oplog_vv().encode())
    }

    /// The text changes of an item after a version. An empty version gives all changes.
    pub fn text_updates(&mut self, id: ItemId, since: &[u8]) -> Result<Vec<u8>> {
        let rowid = self.rowid(id)?;
        let vv = if since.is_empty() { VersionVector::default() } else { VersionVector::decode(since)? };
        Ok(self.doc(rowid)?.doc.export(ExportMode::updates(&vv))?)
    }

    /// Merges text changes from another device into the text of an item.
    pub fn import_text(&mut self, id: ItemId, updates: &[u8]) -> Result<()> {
        self.import_text_changed(id, updates).map(|_| ())
    }

    /// As `import_text`. True if the updates had a change that the store did not have.
    pub(crate) fn import_text_changed(&mut self, id: ItemId, updates: &[u8]) -> Result<bool> {
        self.batch(|s| {
            let w = s.hlc.wall_now() as i64;
            s.ensure_row(id, w)?;
            let rowid = s.rowid(id)?;
            s.doc(rowid)?.doc.import(updates)?;
            s.persist(rowid, false)
        })
    }

    // ---------- fields ----------

    /// Sets the task state of an item.
    pub fn set_state(&mut self, id: ItemId, state: State) -> Result<()> {
        self.batch(|s| {
            s.rowid(id)?;
            s.writable(id)?;
            let stamp = s.hlc.now();
            let seq = s.next_seq()?;
            s.db.prepare_cached(
                "UPDATE items SET state=?1, state_ts=?2, state_dev=?3, changed=max(changed, ?4), state_seq=?6 WHERE id=?5",
            )?
            .execute(params![state as u8, stamp.ts as i64, stamp.dev as i64, wall_ms(stamp.ts) as i64, id, seq])?;
            s.touch_note(s.note_of(id)?, wall_ms(stamp.ts) as i64)?;
            Ok(())
        })
    }

    /// The task state of an item and the stamp of its last change.
    pub fn state_of(&self, id: ItemId) -> Result<(State, Stamp)> {
        self.db
            .prepare_cached("SELECT state, state_ts, state_dev FROM items WHERE id=?1")?
            .query_row([id], |r| {
                Ok((
                    State::from_i64(r.get(0)?),
                    Stamp { ts: r.get::<_, i64>(1)? as u64, dev: r.get::<_, i64>(2)? as u64 },
                ))
            })
            .optional()?
            .ok_or(Error::NotFound(id))
    }

    /// Merges a task state from another device: the newest write wins. True if it changed the item.
    pub fn merge_state(&mut self, id: ItemId, state: State, stamp: Stamp) -> Result<bool> {
        self.hlc.check(stamp.ts)?;
        let n = self.batch(|s| {
            s.ensure_row(id, wall_ms(stamp.ts) as i64)?;
            let n = s
                .db
                .prepare_cached(
                    "UPDATE items SET state=?1, state_ts=?2, state_dev=?3, changed=max(changed, ?4)
                     WHERE id=?5 AND (state_ts < ?2 OR (state_ts = ?2 AND state_dev < ?3))",
                )?
                .execute(params![state as u8, stamp.ts as i64, stamp.dev as i64, wall_ms(stamp.ts) as i64, id])?;
            if n > 0 {
                let seq = s.next_seq()?;
                s.db.prepare_cached("UPDATE items SET state_seq=?1 WHERE id=?2")?.execute(params![seq, id])?;
            }
            Ok(n)
        })?;
        self.hlc.observe(stamp.ts);
        Ok(n > 0)
    }

    // ---------- inside ----------

    /// The note of an item: its ancestor right under the root, or the item if it is a note. None
    /// for an item that is not below the root, for example in the trash.
    pub fn note_of(&self, id: ItemId) -> Result<Option<ItemId>> {
        let mut st = self.db.prepare_cached("SELECT parent FROM items WHERE id=?1")?;
        let mut cur = id;
        loop {
            match st.query_row([cur], |r| r.get::<_, Option<ItemId>>(0)).optional()?.flatten() {
                Some(p) if p == ItemId::ROOT => return Ok(Some(cur)),
                Some(p) => cur = p,
                None => return Ok(None),
            }
        }
    }

    /// The note that a change of an item belongs to: the note of the item, or for an item in the
    /// trash the note that it came from, so that each move goes to the devices that have the
    /// note. None for an item that was never in a note.
    pub fn home(&self, id: ItemId) -> Result<Option<ItemId>> {
        let mut st = self.db.prepare_cached("SELECT parent FROM items WHERE id=?1")?;
        let mut cur = id;
        loop {
            match st.query_row([cur], |r| r.get::<_, Option<ItemId>>(0)).optional()?.flatten() {
                Some(ItemId::ROOT) => return Ok(Some(cur)),
                Some(ItemId::TRASH) => {
                    return Ok(self
                        .db
                        .prepare_cached("SELECT note_from FROM moves WHERE item=?1 AND new_parent=?2 AND applied=1 ORDER BY ts DESC LIMIT 1")?
                        .query_row(params![cur, ItemId::TRASH], |r| r.get::<_, Option<ItemId>>(0))
                        .optional()?
                        .flatten());
                }
                Some(p) => cur = p,
                None => return Ok(None),
            }
        }
    }

    /// The note that an item leaves and the note that it goes into, for a move below `parent`.
    fn notes_of_move(&self, item: ItemId, parent: ItemId) -> Result<(Option<ItemId>, Option<ItemId>)> {
        let to = match parent {
            ItemId::ROOT => Some(item),
            ItemId::TRASH => None,
            p => self.home(p)?,
        };
        Ok((self.home(item)?, to))
    }

    /// A local change of an item is a change of its note too, for the list of recent notes. A
    /// merge does not do this: it would walk the tree for each operation.
    fn touch_note(&self, note: Option<ItemId>, wall: i64) -> Result<()> {
        if let Some(n) = note {
            self.db.prepare_cached("UPDATE items SET changed=max(changed, ?1) WHERE id=?2")?.execute(params![wall, n])?;
        }
        Ok(())
    }

    pub(crate) fn rowid(&self, id: ItemId) -> Result<i64> {
        self.db
            .prepare_cached("SELECT rowid FROM items WHERE id=?1")?
            .query_row([id], |r| r.get(0))
            .optional()?
            .ok_or(Error::NotFound(id))
    }

    /// Adds an empty row for an item that a remote operation names before the store knows it.
    pub(crate) fn ensure_row(&self, id: ItemId, wall: i64) -> Result<()> {
        self.db
            .prepare_cached("INSERT OR IGNORE INTO items(id, created, changed) VALUES(?1, ?2, ?2)")?
            .execute(params![id, wall])?;
        Ok(())
    }

    /// True if `anc` is `node` or an ancestor of `node`.
    pub(crate) fn is_ancestor(&self, anc: ItemId, node: ItemId) -> Result<bool> {
        let mut st = self.db.prepare_cached("SELECT parent FROM items WHERE id=?1")?;
        let mut cur = Some(node);
        while let Some(c) = cur {
            if c == anc {
                return Ok(true);
            }
            cur = st.query_row([c], |r| r.get::<_, Option<ItemId>>(0)).optional()?.flatten();
        }
        Ok(false)
    }

    /// The key of the next (or previous) sibling after (or before) `key`, without `skip`.
    fn neighbour_key(&self, parent: ItemId, key: &str, skip: ItemId, next: bool) -> Result<Option<String>> {
        let sql = if next {
            "SELECT key FROM items WHERE parent=?1 AND key>?2 AND id<>?3 ORDER BY key, id LIMIT 1"
        } else {
            "SELECT key FROM items WHERE parent=?1 AND key<?2 AND id<>?3 ORDER BY key DESC, id DESC LIMIT 1"
        };
        Ok(self.db.prepare_cached(sql)?.query_row(params![parent, key, skip], |r| r.get(0)).optional()?)
    }

    /// The parent and the new order key for a position. `moving` is not a neighbour of itself.
    fn key_for(&self, pos: Position, moving: ItemId) -> Result<(ItemId, String)> {
        let end = |parent: ItemId, last: bool| -> Result<Option<String>> {
            let sql = if last {
                "SELECT key FROM items WHERE parent=?1 AND id<>?2 ORDER BY key DESC, id DESC LIMIT 1"
            } else {
                "SELECT key FROM items WHERE parent=?1 AND id<>?2 ORDER BY key, id LIMIT 1"
            };
            Ok(self.db.prepare_cached(sql)?.query_row(params![parent, moving], |r| r.get(0)).optional()?)
        };
        let sibling = |x: ItemId| -> Result<(ItemId, String)> {
            if x == moving {
                return Err(Error::Position("an item cannot be its own neighbour"));
            }
            let it = self.get(x)?;
            let p = it.parent.ok_or(Error::Position("the neighbour is not in the tree"))?;
            Ok((p, it.key))
        };
        match pos {
            Position::FirstIn(p) => {
                self.rowid(p)?;
                Ok((p, keys::between(None, end(p, false)?.as_deref())?))
            }
            Position::LastIn(p) => {
                self.rowid(p)?;
                Ok((p, keys::between(end(p, true)?.as_deref(), None)?))
            }
            Position::After(x) => {
                let (p, a) = sibling(x)?;
                let b = self.neighbour_key(p, &a, moving, true)?;
                Ok((p, keys::between(Some(&a), b.as_deref())?))
            }
            Position::Before(x) => {
                let (p, b) = sibling(x)?;
                let a = self.neighbour_key(p, &b, moving, false)?;
                Ok((p, keys::between(a.as_deref(), Some(&b))?))
            }
        }
    }

    /// Applies one move and writes it to the log. False if it was skipped because of a cycle.
    /// `seq` is the version of a move that was in the log before. A new move gets the next one.
    fn apply_move(&mut self, op: &MoveOp, seq: Option<i64>) -> Result<bool> {
        let seq = match seq {
            Some(s) => s,
            None => self.next_seq()?,
        };
        let w = wall_ms(op.stamp.ts) as i64;
        self.ensure_row(op.item, w)?;
        self.ensure_row(op.parent, w)?;
        let (old_parent, old_key): (Option<ItemId>, String) = self
            .db
            .prepare_cached("SELECT parent, key FROM items WHERE id=?1")?
            .query_row([op.item], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let skip = op.item.is_fixed() || self.is_ancestor(op.item, op.parent)?;
        if !skip {
            self.db
                .prepare_cached("UPDATE items SET parent=?1, key=?2, changed=max(changed, ?3) WHERE id=?4")?
                .execute(params![op.parent, op.key, w, op.item])?;
        }
        self.db
            .prepare_cached(
                "INSERT INTO moves(ts, dev, item, old_parent, old_key, new_parent, new_key, applied, seq, note_from, note_to)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?
            .execute(params![
                op.stamp.ts as i64,
                op.stamp.dev as i64,
                op.item,
                old_parent,
                old_key,
                op.parent,
                op.key,
                !skip,
                seq,
                op.from,
                op.to
            ])?;
        Ok(!skip)
    }

    fn cache(&mut self, rowid: i64, doc: LoroDoc, updates: u32) {
        if self.docs.len() >= DOC_CACHE
            && let Some(&old) = self.docs.iter().min_by_key(|(_, c)| c.tick).map(|(k, _)| k)
        {
            self.docs.remove(&old);
        }
        self.tick += 1;
        let saved = doc.oplog_vv();
        self.docs.insert(rowid, Cached { doc, saved, updates, tick: self.tick, chunks: None });
    }

    /// The Loro document of an item, from the cache or from the store.
    pub(crate) fn doc(&mut self, rowid: i64) -> Result<&mut Cached> {
        if !self.docs.contains_key(&rowid) {
            let doc = LoroDoc::new();
            let snap: Option<Vec<u8>> = self
                .db
                .prepare_cached("SELECT snapshot FROM docs WHERE item=?1")?
                .query_row([rowid], |r| r.get(0))
                .optional()?;
            if let Some(s) = snap {
                doc.import(&s)?;
            }
            let updates: Vec<Vec<u8>> = self
                .db
                .prepare_cached("SELECT data FROM doc_updates WHERE item=?1 ORDER BY seq")?
                .query_map([rowid], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if !updates.is_empty() {
                doc.import_batch(&updates)?;
            }
            doc.set_peer_id(self.hlc.dev)?;
            doc.set_change_merge_interval(MERGE_S);
            self.cache(rowid, doc, updates.len() as u32);
        }
        self.tick += 1;
        let c = self.docs.get_mut(&rowid).expect("the document was put in the cache");
        c.tick = self.tick;
        Ok(c)
    }

    /// Writes the new changes of a document, its text, and the changed search chunks. `own` is
    /// true for a change of this device. True if the document had a new change.
    pub(crate) fn persist(&mut self, rowid: i64, own: bool) -> Result<bool> {
        let now = self.hlc.wall_now() as i64;
        let new = self.docs.get(&rowid).expect("persist follows doc").doc.oplog_vv() != self.docs[&rowid].saved;
        // The changed time: now for a change of this device; for a merge, the time of the newest
        // merged change, so that a synced note is not "changed today" (F120). A change without a
        // time, from before F120, keeps the time that the moves and states gave.
        let when = if own {
            Some(now)
        } else {
            let c = &self.docs[&rowid];
            newest_change_ms(&c.doc, &c.saved).map(|t| t.min(now))
        };
        if new {
            let seq = self.next_seq()?;
            let sql = if own { "UPDATE items SET text_seq=?1, text_own=?1 WHERE rowid=?2" } else { "UPDATE items SET text_seq=?1 WHERE rowid=?2" };
            self.db.prepare_cached(sql)?.execute(params![seq, rowid])?;
        }
        let Store { db, docs, .. } = self;
        let c = docs.get_mut(&rowid).expect("persist follows doc");
        let vv = c.doc.oplog_vv();
        if vv != c.saved {
            c.updates += 1;
            if c.updates >= COMPACT_INLINE {
                compact(db, c, rowid)?;
            } else {
                db.prepare_cached(
                    "INSERT INTO doc_updates(item, seq, data)
                     VALUES(?1, (SELECT coalesce(max(seq), 0) + 1 FROM doc_updates WHERE item=?1), ?2)",
                )?
                .execute(params![rowid, c.doc.export(ExportMode::updates(&c.saved))?])?;
            }
            c.saved = vv;
        }
        let text = c.doc.get_text(TEXT).to_string();
        if new {
            crate::help::index(db, rowid, &c.doc)?;
        }
        let mut cached = match c.chunks.take() {
            Some(x) => x,
            None => chunks::Chunks::load(db, rowid)?,
        };
        let changed = index_text(db, rowid, &mut cached, text)?;
        c.chunks = Some(cached);
        // A small step of merge work in each save that changed the index, so that the segments
        // do not collect until a save must merge 16 of them at once (F052).
        if changed {
            db.prepare_cached("INSERT INTO search(search, rank) VALUES('merge', ?1)")?.execute([MERGE_PAGES])?;
        }
        if let (true, Some(when)) = (changed, when) {
            db.prepare_cached("UPDATE items SET changed=max(changed, ?1) WHERE rowid=?2")?.execute(params![when, rowid])?;
        }
        Ok(new)
    }
}

/// The local text changes within this many seconds are one change of Loro, with the time of the
/// first (F120). The default of Loro, 1000 s, made the time up to 16 minutes too early.
const MERGE_S: i64 = 60;

/// The time in milliseconds of the newest change of `doc` that is not in `since`, or None if
/// these changes have no time.
fn newest_change_ms(doc: &LoroDoc, since: &VersionVector) -> Option<i64> {
    let mut newest = 0;
    for span in doc.oplog_vv().sub_iter(since) {
        let mut at = span.counter.start;
        while at < span.counter.end {
            let Some(m) = doc.get_change(ID::new(span.peer, at)) else { break };
            newest = newest.max(m.timestamp);
            at = m.id.counter + m.len as i32;
        }
    }
    (newest > 0).then_some(newest * 1000)
}

/// The newest stamp of a move, a task state, a flag, or a place in the store.
fn last_stamp(db: &Connection) -> Result<u64> {
    let last: i64 = db.query_row(
        "SELECT max(coalesce((SELECT max(ts) FROM moves), 0), coalesce((SELECT max(state_ts) FROM items WHERE state_ts > 0), 0),
                    coalesce((SELECT max(ts) FROM flags), 0), coalesce((SELECT max(ts) FROM places), 0))",
        [],
        |r| r.get(0),
    )?;
    Ok(last as u64)
}

/// The columns of a move operation, for `move_row`.
pub(crate) const MOVE_COLUMNS: &str = "ts, dev, item, new_parent, new_key, note_from, note_to";

pub(crate) fn move_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<MoveOp> {
    Ok(MoveOp {
        stamp: Stamp { ts: r.get::<_, i64>(0)? as u64, dev: r.get::<_, i64>(1)? as u64 },
        item: r.get(2)?,
        parent: r.get(3)?,
        key: r.get(4)?,
        from: r.get(5)?,
        to: r.get(6)?,
    })
}

/// Replaces the saved updates of a document with one snapshot.
fn compact(db: &Connection, c: &mut Cached, rowid: i64) -> Result<()> {
    db.prepare_cached("INSERT OR REPLACE INTO docs(item, snapshot) VALUES(?1, ?2)")?
        .execute(params![rowid, c.doc.export(ExportMode::Snapshot)?])?;
    db.prepare_cached("DELETE FROM doc_updates WHERE item=?1")?.execute([rowid])?;
    c.updates = 0;
    c.saved = c.doc.oplog_vv();
    Ok(())
}

/// Makes the chunks of an item equal to the chunks of its text. Only changed chunks are
/// written and go through the full-text index. If a changed chunk has a character of a tag, a
/// task, or code, the tags and the open-task mark of the item are derived again (F024). True if
/// a chunk changed.
pub(crate) fn reindex(db: &Connection, rowid: i64, text: &str) -> Result<bool> {
    let mut c = chunks::Chunks::load(db, rowid)?;
    index_text(db, rowid, &mut c, text.to_string())
}

/// Makes the chunks of an item in `c` and in the store equal to the chunks of its text, and
/// derives the tags and the open tasks again if a changed chunk can have one. True if the text
/// changed.
fn index_text(db: &Connection, rowid: i64, c: &mut chunks::Chunks, text: String) -> Result<bool> {
    let u = chunks::update(db, rowid, c, text)?;
    if u.marks {
        notes::derive(db, rowid, c.text())?;
    }
    Ok(u.changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The item and the start of each chunk that matches, in UTF-16 units.
    fn hits(s: &Store, q: &str) -> Vec<(i64, i64)> {
        let mut st = s
            .db
            .prepare("SELECT c.item, c.ord FROM search JOIN chunks c ON c.rowid = search.rowid WHERE search MATCH ?1")
            .unwrap();
        let found: Vec<(i64, i64)> = st.query_map([q], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
        found.into_iter().map(|(item, ord)| (item, s.chunk_start(item, ord).unwrap() as i64)).collect()
    }

    #[test]
    fn maintain_replaces_many_updates_with_one_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.db");
        let mut s = Store::open(&path).unwrap();
        let id = s.create(Position::LastIn(ItemId::ROOT), "x").unwrap();
        for i in 0..100 {
            s.save_text(id, TextChange::Splice { at: 0, delete: 0, insert: &format!("{i} ") }).unwrap();
        }
        let count = |s: &Store| -> i64 { s.db.query_row("SELECT count(*) FROM doc_updates", [], |r| r.get(0)).unwrap() };
        assert_eq!(count(&s), 100);
        s.maintain().unwrap();
        assert_eq!(count(&s), 0);
        let text = s.get(id).unwrap().text;
        drop(s);
        let mut s = Store::open(&path).unwrap();
        s.save_text(id, TextChange::Splice { at: 0, delete: 0, insert: "y" }).unwrap();
        assert_eq!(s.get(id).unwrap().text, format!("y{text}"));
    }

    #[test]
    fn a_save_updates_the_search_index() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("s.db")).unwrap();
        let id = s.create(Position::LastIn(ItemId::ROOT), "hello world").unwrap();
        assert_eq!(hits(&s, "hello").len(), 1);
        s.save_text(id, TextChange::Replace("goodbye world")).unwrap();
        assert!(hits(&s, "hello").is_empty());
        assert_eq!(hits(&s, "goodbye").len(), 1);
        assert_eq!(hits(&s, "goo*").len(), 1);
    }

    #[test]
    fn a_save_of_a_long_note_reindexes_only_the_changed_chunk() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("s.db")).unwrap();
        let text: String = (0..20_000).map(|i| format!("line {i} alpha beta gamma\n")).collect();
        let id = s.create(Position::LastIn(ItemId::ROOT), &text).unwrap();
        let before: Vec<i64> =
            s.db.prepare("SELECT rowid FROM chunks ORDER BY rowid").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        assert!(before.len() > 50);
        let at = text.find("line 10000 ").unwrap();
        s.save_text(id, TextChange::Splice { at, delete: 0, insert: "zebra " }).unwrap();
        let after: Vec<i64> =
            s.db.prepare("SELECT rowid FROM chunks ORDER BY rowid").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        let new = after.iter().filter(|r| !before.contains(r)).count();
        assert!(new <= 2, "{new} chunks were indexed again");
        // The chunks after the edit keep their rows: the save writes no row of them (F052).
        // The changes count the rows of the search index and of the document too.
        let changes = s.db.total_changes();
        s.save_text(id, TextChange::Splice { at: at + 6, delete: 0, insert: "y " }).unwrap();
        let rows = s.db.total_changes() - changes;
        assert!((rows as usize) < before.len() / 8, "{rows} rows changed for one character, with {} chunks", before.len());
        let h = hits(&s, "zebra");
        assert_eq!(h.len(), 1);
        assert!(h[0].1 <= at as i64);
        let line9999 = text.find("line 9999 ").unwrap() as i64;
        let start_of_later_chunk = hits(&s, "\"line 19999\"")[0].1;
        assert!(start_of_later_chunk > line9999);
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;
    use crate::Search;

    /// A store of schema 2: the chunks have a start and no length. The open brings it to schema 3,
    /// and the text, the search, and the places of the matches stay.
    #[test]
    fn a_store_of_schema_2_gets_order_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.db");
        let text: String = (0..3_000).map(|i| format!("line {i} 😀 alpha\n")).collect();
        let id = {
            let mut s = Store::open(&path).unwrap();
            let id = s.create(Position::LastIn(ItemId::ROOT), &text).unwrap();
            // Back to schema 2: the start of each chunk as the order, with no length.
            let rows: Vec<(i64, i64, String)> = s.db.prepare("SELECT rowid, item, text FROM chunks ORDER BY item, ord").unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|x| x.unwrap()).collect();
            let mut starts = HashMap::new();
            for (rowid, item, t) in rows {
                let at = starts.entry(item).or_insert(0usize);
                s.db.execute("UPDATE chunks SET ord=?1, len16=NULL WHERE rowid=?2", params![*at as i64, rowid]).unwrap();
                *at += t.encode_utf16().count();
            }
            s.db.execute_batch("ALTER TABLE chunks RENAME COLUMN ord TO start; ALTER TABLE chunks DROP COLUMN len16;").unwrap();
            id
        };
        let mut s = Store::open(&path).unwrap();
        assert_eq!(s.get(id).unwrap().text, text);
        let at = text.find("line 2000 ").unwrap();
        let hit = s.search("\"line 2000\"", Default::default()).unwrap();
        assert_eq!(hit[0].position, text[..at].encode_utf16().count());
        s.save_text(id, TextChange::Splice { at: 0, delete: 0, insert: "new " }).unwrap();
        assert_eq!(s.get(id).unwrap().text, format!("new {text}"));
        let hit = s.search("\"line 2000\"", Default::default()).unwrap();
        assert_eq!(hit[0].position, text[..at].encode_utf16().count() + 4);
    }
}
