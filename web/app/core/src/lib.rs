//! The core of chaoz for the web client (ADR-034).
//!
//! The module runs in a dedicated worker. SQLite keeps the store in the origin private file
//! system (OPFS) through a pool of synchronous access handles, so the page thread never touches
//! the store. One worker of the origin can hold the pool.

use chaoz_core::{AttachmentFiles, ItemId, NoteFilter, Options, Position, Search, SearchOptions, State, Store, TextChange};
use js_sys::{Array, Object, Reflect, Uint8Array};
use std::collections::HashSet;
use rsqlite_vfs::VfsFilesManager;
use sqlite_wasm_rs::WasmOsCallback;
use sqlite_wasm_vfs::sahpool::{OpfsSAHPoolCfgBuilder, OpfsSAHPoolUtil, install};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use wasm_bindgen::prelude::*;

#[cfg(feature = "bench")]
mod bench;
mod sync;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    pub(crate) fn now() -> f64;
}

thread_local! {
    pub(crate) static POOL: RefCell<Option<&'static OpfsSAHPoolUtil>> = const { RefCell::new(None) };
    /// The store. The steps of the sync take it with a lock, as in the app: in a worker the lock
    /// is always free, and no step keeps it while it waits for the server.
    pub(crate) static STORE: RefCell<Option<Rc<Mutex<Store>>>> = const { RefCell::new(None) };
    /// The hashes of the attachments that have a file on OPFS, or wait in STAGED for it.
    static KNOWN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// New attachments that the worker must write to OPFS.
    static STAGED: RefCell<Vec<(String, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
}

/// The attachments of the store in a browser (F051). The files are on OPFS, outside the file
/// pool of SQLite, so that each tab can read them. A browser opens such a file only in steps
/// that wait, which the core cannot do. So the core gives new bytes to the worker
/// (`take_staged`), which writes the files before it answers the call, and the worker tells the
/// core at its start which files are there (`known_attachments`). The page reads the files.
struct StagedFiles;

impl AttachmentFiles for StagedFiles {
    fn has(&self, hash: &str) -> bool {
        KNOWN.with(|k| k.borrow().contains(hash))
    }

    fn write(&self, hash: &str, bytes: &[u8]) -> chaoz_core::Result<()> {
        STAGED.with(|s| s.borrow_mut().push((hash.to_string(), bytes.to_vec())));
        KNOWN.with(|k| k.borrow_mut().insert(hash.to_string()));
        Ok(())
    }

    fn read(&self, hash: &str) -> chaoz_core::Result<Option<Vec<u8>>> {
        Ok(STAGED.with(|s| s.borrow().iter().find(|(h, _)| h == hash).map(|(_, b)| b.clone())))
    }
}

pub(crate) fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

pub(crate) fn pool() -> Result<&'static OpfsSAHPoolUtil, JsValue> {
    POOL.with(|p| *p.borrow()).ok_or_else(|| err("call init first"))
}

pub(crate) fn options() -> Options {
    Options {
        clock: Some(Box::new(|| js_sys::Date::now() as u64)),
        // A worker has no threads, and the file system of the pool has no write-ahead log.
        no_checkpoint_thread: true,
        attachment_files: Some(Box::new(StagedFiles)),
        ..Default::default()
    }
}

pub(crate) fn store() -> Result<Rc<Mutex<Store>>, JsValue> {
    STORE.with(|s| s.borrow().clone()).ok_or_else(|| err("open the store first"))
}

fn with_store<T>(f: impl FnOnce(&mut Store) -> chaoz_core::Result<T>) -> Result<T, JsValue> {
    let store = store()?;
    let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut s).map_err(err)
}

fn id(text: &str) -> Result<ItemId, JsValue> {
    text.parse().map_err(|_| err("not an item id"))
}

fn set(o: &Object, key: &str, value: impl Into<JsValue>) {
    let _ = Reflect::set(o, &key.into(), &value.into());
}

/// Makes OPFS the file system of SQLite, with the files of the pool in the directory `dir` of
/// the origin. Returns the milliseconds that this took. Fails if a different worker of the
/// origin holds the files.
#[wasm_bindgen]
pub async fn init(dir: &str) -> Result<f64, JsValue> {
    console_error_panic_hook::set_once();
    let t = now();
    let cfg = OpfsSAHPoolCfgBuilder::new().directory(dir).build();
    let util = install::<WasmOsCallback>(&cfg, true).await.map_err(err)?;
    POOL.with(|p| *p.borrow_mut() = Some(Box::leak(Box::new(util))));
    Ok(now() - t)
}

/// The version of the client core.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Opens or creates the store `name`. Returns the milliseconds that this took.
#[wasm_bindgen]
pub fn open(name: &str) -> Result<f64, JsValue> {
    close();
    let t = now();
    let s = Store::open_with(name, options()).map_err(err)?;
    STORE.with(|c| *c.borrow_mut() = Some(Rc::new(Mutex::new(s))));
    Ok(now() - t)
}

/// Closes the store, so that SQLite writes all its data to the files.
#[wasm_bindgen]
pub fn close() {
    STORE.with(|s| s.borrow_mut().take());
}

/// True if the origin has the store `name`.
#[wasm_bindgen]
pub fn has_store(name: &str) -> Result<bool, JsValue> {
    pool()?.contains(name).map_err(err)
}

/// The notes of a view of the sidebar, pinned notes first, then the newest change first.
/// `filter` is all, untagged, todo, today, pinned, shared, archived, trash, or tag. `tag` is the
/// tag of the filter tag, and `since` the wall time in milliseconds of the filter today.
/// Each row has the id, the first `head` characters of the text, and the time of the change.
#[wasm_bindgen]
pub fn notes(filter: &str, tag: &str, since: f64, limit: usize, head: usize) -> Result<Array, JsValue> {
    let filter = view(filter, tag, since)?;
    with_store(|s| {
        let out = Array::new();
        for id in s.notes(&filter, limit)? {
            let r = row(s, id, head)?;
            out.push(&r);
        }
        Ok(out)
    })
}

/// One row of a list: the id, the first `head` characters of the text, and the time of the change.
fn row(s: &Store, id: ItemId, head: usize) -> chaoz_core::Result<Object> {
    let item = s.get(id)?;
    let end = item.text.char_indices().nth(head).map_or(item.text.len(), |(i, _)| i);
    let row = Object::new();
    set(&row, "id", id.to_string());
    set(&row, "text", &item.text[..end]);
    set(&row, "changed", item.changed_ms as f64);
    set(&row, "pinned", s.flag(id, chaoz_core::Flag::Pinned)?.0);
    set(&row, "archived", s.flag(id, chaoz_core::Flag::Archived)?.0);
    // A note that users share (F057): who shares it, and the role of the user.
    if let Some(m) = s.share_mark(id)? {
        let share = Object::new();
        set(&share, "owner", m.owner);
        set(&share, "role", match m.role {
            chaoz_core::ShareRole::Owner => "owner",
            chaoz_core::ShareRole::Read => "read",
            chaoz_core::ShareRole::Write => "write",
        });
        set(&share, "members", m.members);
        set(&row, "share", share);
    }
    Ok(row)
}

/// True if the user can only read the note: a different user shares it read-only.
#[wasm_bindgen]
pub fn read_only(item: &str) -> Result<bool, JsValue> {
    let item = id(item)?;
    with_store(|s| s.is_read_only(item))
}

/// The ids of the notes of a view, in the order of `notes`. A list with many notes asks for the
/// rows only near the screen (`rows`).
#[wasm_bindgen]
pub fn note_ids(filter: &str, tag: &str, since: f64, limit: usize) -> Result<Array, JsValue> {
    let filter = view(filter, tag, since)?;
    with_store(|s| Ok(s.notes(&filter, limit)?.into_iter().map(|i| JsValue::from(i.to_string())).collect()))
}

/// The rows of these notes, in their order. A note that is not there any more gives no row.
#[wasm_bindgen]
pub fn rows(ids: Vec<String>, head: usize) -> Result<Array, JsValue> {
    with_store(|s| {
        let out = Array::new();
        for text in &ids {
            if let Ok(id) = text.parse::<ItemId>()
                && let Ok(r) = row(s, id, head)
            {
                out.push(&r);
            }
        }
        Ok(out)
    })
}

/// The notes that match a query, the best first, each once. A row has the fields of `row`, the
/// text around the match, and the place of the match in the text of the note: `position` and
/// `length` in UTF-16 units, or -1 if the match is in an item of the outline of the note.
/// With `game`, the search of the view Game Builds: only game data notes (ADR-050).
#[wasm_bindgen]
pub fn search(query: &str, limit: usize, head: usize, game: bool) -> Result<Array, JsValue> {
    with_store(|s| {
        let out = Array::new();
        let mut seen = std::collections::HashSet::new();
        let games = if game { Some(s.game_notes()?) } else { None };
        for hit in s.search(query, SearchOptions { limit, include_game: game, ..Default::default() })? {
            let Some(note) = s.note_of(hit.item)? else { continue };
            if games.as_ref().is_some_and(|g| !g.contains(&note)) || !seen.insert(note) {
                continue;
            }
            let r = row(s, note, head)?;
            set(&r, "snippet", hit.snippet);
            let here = hit.item == note;
            set(&r, "position", if here { hit.position as f64 } else { -1.0 });
            set(&r, "length", if here { hit.length as f64 } else { 0.0 });
            out.push(&r);
        }
        Ok(out)
    })
}

fn view(filter: &str, tag: &str, since: f64) -> Result<NoteFilter, JsValue> {
    Ok(match filter {
        "all" => NoteFilter::All,
        "untagged" => NoteFilter::Untagged,
        "todo" => NoteFilter::Todo,
        "aitodo" => NoteFilter::AiTodo,
        "today" => NoteFilter::ChangedSince(since as u64),
        "pinned" => NoteFilter::Pinned,
        "shared" => NoteFilter::Shared,
        "archived" => NoteFilter::Archived,
        "memory" => NoteFilter::Memory,
        "game" => NoteFilter::GameData,
        "trash" => NoteFilter::Trash,
        "tag" => NoteFilter::Tag(tag.to_string()),
        _ => return Err(err("not a filter")),
    })
}

/// The tags of the store with the count of notes of each: an array of [name, count].
#[wasm_bindgen]
pub fn tags() -> Result<Array, JsValue> {
    with_store(|s| {
        let out = Array::new();
        for (name, count) in s.tags()? {
            out.push(&Array::of2(&name.into(), &count.into()));
        }
        Ok(out)
    })
}

/// The reminders of the open tasks, the earliest first (ADR-047): an array of [note, item, at,
/// text], with at as "YYYY-MM-DD HH:MM" in local time.
#[wasm_bindgen]
pub fn reminders() -> Result<Array, JsValue> {
    with_store(|s| {
        let out = Array::new();
        for r in s.reminders()? {
            let row = Array::new();
            row.push(&r.note.to_string().into());
            row.push(&r.item.to_string().into());
            row.push(&r.at.into());
            row.push(&r.text.into());
            out.push(&row);
        }
        Ok(out)
    })
}

/// The text of an item.
#[wasm_bindgen]
pub fn text(item: &str) -> Result<String, JsValue> {
    let item = id(item)?;
    with_store(|s| Ok(s.get(item)?.text))
}

/// Makes a note with this text as the last note and gives its id.
#[wasm_bindgen]
pub fn create(text: &str) -> Result<String, JsValue> {
    with_store(|s| Ok(s.create(Position::LastIn(ItemId::ROOT), text)?.to_string()))
}

/// Tells the core which attachments have a file on OPFS: the worker calls this at its start.
#[wasm_bindgen]
pub fn known_attachments(hashes: Vec<String>) {
    KNOWN.with(|k| *k.borrow_mut() = hashes.into_iter().collect());
}

/// Keeps the bytes as an attachment and gives its hash, size, and media type. The worker must
/// write the bytes of `take_staged` to OPFS before it answers the call.
#[wasm_bindgen]
pub fn attach(bytes: &[u8]) -> Result<Object, JsValue> {
    with_store(|s| {
        let a = s.put_attachment(bytes)?;
        let o = Object::new();
        set(&o, "hash", a.hash);
        set(&o, "size", a.size as f64);
        set(&o, "mime", a.mime);
        Ok(o)
    })
}

/// The hashes of the attachments that a backup of all notes holds (F079).
#[wasm_bindgen]
pub fn backup_attachments() -> Result<Vec<String>, JsValue> {
    with_store(|s| s.backup_attachments())
}

/// A backup of all notes as a zip file (F079): an object with `zip` (the bytes), `notes`,
/// `attachments`, and `missing`. `hashes` and `bytes` are the attachments that the worker found;
/// the others are missing.
#[wasm_bindgen]
pub fn backup(hashes: Vec<String>, bytes: Vec<Uint8Array>, now_ms: f64) -> Result<Object, JsValue> {
    let mut found: std::collections::HashMap<String, Uint8Array> = hashes.into_iter().zip(bytes).collect();
    let mut out = Vec::new();
    let b = with_store(|s| s.backup(&mut out, now_ms as u64, &mut |h| Ok(found.remove(h).map(|a| a.to_vec()))))?;
    let o = Object::new();
    Reflect::set(&o, &"zip".into(), &Uint8Array::from(out.as_slice()))?;
    set(&o, "notes", b.notes as f64);
    set(&o, "attachments", b.attachments as f64);
    set(&o, "missing", b.missing as f64);
    Ok(o)
}

/// The new attachments with no file yet: an array of [hash, bytes]. The core forgets them.
#[wasm_bindgen]
pub fn take_staged() -> Array {
    let out = Array::new();
    for (hash, bytes) in STAGED.with(|s| std::mem::take(&mut *s.borrow_mut())) {
        out.push(&Array::of2(&hash.into(), &Uint8Array::from(bytes.as_slice())));
    }
    out
}

/// An attachment could not get its file: the core must not say that it has it.
#[wasm_bindgen]
pub fn forget_attachment(hash: &str) {
    KNOWN.with(|k| k.borrow_mut().remove(hash));
}

/// The size and the media type of an attachment, if the store has its bytes.
#[wasm_bindgen]
pub fn attachment(hash: &str) -> Result<JsValue, JsValue> {
    with_store(|s| {
        Ok(match s.attachment(hash)? {
            Some(a) => {
                let o = Object::new();
                set(&o, "hash", a.hash);
                set(&o, "size", a.size as f64);
                set(&o, "mime", a.mime);
                o.into()
            }
            None => JsValue::UNDEFINED,
        })
    })
}

/// Saves one change of the text of an item: `delete` UTF-16 units at the UTF-16 offset `at`
/// become `insert`. The editor sends each change of the user this way.
#[wasm_bindgen]
pub fn save(item: &str, at: usize, delete: usize, insert: &str) -> Result<(), JsValue> {
    let item = id(item)?;
    with_store(|s| s.save_text(item, TextChange::Splice { at, delete, insert }))
}

/// Saves the full text of an item. The core finds the change, so the same call twice changes
/// the text once.
#[wasm_bindgen]
pub fn set_text(item: &str, text: &str) -> Result<(), JsValue> {
    let item = id(item)?;
    with_store(|s| s.save_text(item, TextChange::Replace(text)))
}

/// The index work for a quiet moment (ADR-013): the worker calls this when the user pauses.
#[wasm_bindgen]
pub fn maintain() -> Result<(), JsValue> {
    with_store(|s| s.maintain())
}

/// Moves an item, with its children, to the trash.
#[wasm_bindgen]
pub fn trash(item: &str) -> Result<(), JsValue> {
    let item = id(item)?;
    with_store(|s| s.delete(item))
}

/// Puts a note in the trash back where it was (F080).
#[wasm_bindgen]
pub fn put_back(item: &str) -> Result<(), JsValue> {
    let item = id(item)?;
    with_store(|s| s.restore(item))
}

/// Pins a note or takes the pin away (F080). It syncs as personal data of the user.
#[wasm_bindgen]
pub fn set_pinned(item: &str, on: bool) -> Result<(), JsValue> {
    let item = id(item)?;
    with_store(|s| s.set_flag(item, chaoz_core::Flag::Pinned, on))
}

/// Puts a note in the archive or takes it out (F080). Search does not find an archived note.
#[wasm_bindgen]
pub fn set_archived(item: &str, on: bool) -> Result<(), JsValue> {
    let item = id(item)?;
    with_store(|s| s.set_flag(item, chaoz_core::Flag::Archived, on))
}

fn state_name(s: State) -> &'static str {
    match s {
        State::None => "",
        State::Open => "open",
        State::Done => "done",
    }
}

fn state_of(name: &str) -> State {
    match name {
        "open" => State::Open,
        "done" => State::Done,
        _ => State::None,
    }
}

/// The outline of a note in one call (F058, ADR-038): the note first, then each item below it
/// depth first in the order of the outline. Each entry is [id, parent, text, state], with the
/// state "", "open", or "done". The parent of the note is "".
///
/// The answer is one JSON text, not an array of arrays: an outline of 10,000 items crosses from
/// the core to the page as one string, which is about three times faster in a browser.
#[wasm_bindgen]
pub fn outline(note: &str) -> Result<String, JsValue> {
    let note = id(note)?;
    with_store(|s| {
        let item = s.get(note)?;
        let items = s.subtree(note)?;
        let mut out = String::with_capacity(64 * (items.len() + 1) + item.text.len());
        out.push('[');
        entry(&mut out, &note.to_string(), "", &item.text, item.state);
        for (i, p, text, state) in &items {
            out.push(',');
            entry(&mut out, &i.to_string(), &p.to_string(), text, *state);
        }
        out.push(']');
        Ok(out)
    })
}

fn entry(out: &mut String, id: &str, parent: &str, text: &str, state: State) {
    out.push_str("[\"");
    out.push_str(id);
    out.push_str("\",\"");
    out.push_str(parent);
    out.push_str("\",");
    json_string(out, text);
    out.push_str(",\"");
    out.push_str(state_name(state));
    out.push_str("\"]");
}

/// A JSON string with the quotes.
fn json_string(out: &mut String, s: &str) {
    use std::fmt::Write;
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The position of a step of `outline_edit`: "first", "last", "after", or "before" the item
/// `at`. `at` is an id, or "$n" for the item that the step n made.
fn position(kind: &str, at: &str, made: &[ItemId]) -> Result<Position, JsValue> {
    let at = made_or_id(at, made)?;
    Ok(match kind {
        "first" => Position::FirstIn(at),
        "last" => Position::LastIn(at),
        "after" => Position::After(at),
        "before" => Position::Before(at),
        _ => return Err(err("not a position")),
    })
}

fn made_or_id(text: &str, made: &[ItemId]) -> Result<ItemId, JsValue> {
    match text.strip_prefix('$') {
        Some(n) => n.parse::<usize>().ok().and_then(|n| made.get(n).copied()).ok_or_else(|| err("no such step")),
        None => id(text),
    }
}

fn arg(step: &Array, i: u32) -> String {
    step.get(i).as_string().unwrap_or_default()
}

/// Changes an outline with a list of steps in one batch of the store (F058, ADR-038), so that
/// one command of the outline is one call. Gives the ids of the items that the steps made, in
/// their order; a step refers to the n-th of them as "$n". The steps:
/// - ["create", position, at, text, state]
/// - ["move", item, position, at]
/// - ["trash", item], ["restore", item]
/// - ["state", item, state]
/// - ["splice", item, at, delete, insert] in UTF-16 units, ["text", item, text]
/// - ["check", item]: the blocks ```nyx24 of the text fit the schema (F124)
/// - ["settle", note, time]: an item of Equipped that a newer one of its slot replaced moves
///   under History
/// - ["purge", item]: a capture goes for good (ADR-050)
///
/// If a step fails, no step stays.
#[wasm_bindgen]
pub fn outline_edit(steps: Array) -> Result<Array, JsValue> {
    let store = store()?;
    let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
    let mut made: Vec<ItemId> = Vec::new();
    let mut failed: Option<JsValue> = None;
    let done = s.batch(|s| {
        for step in steps.iter() {
            let step: Array = step.into();
            let r: Result<(), JsValue> = (|| {
                match arg(&step, 0).as_str() {
                    "create" => {
                        let pos = position(&arg(&step, 1), &arg(&step, 2), &made)?;
                        let new = s.create(pos, &arg(&step, 3)).map_err(err)?;
                        let state = state_of(&arg(&step, 4));
                        if state != State::None {
                            s.set_state(new, state).map_err(err)?;
                        }
                        made.push(new);
                    }
                    "move" => {
                        let item = made_or_id(&arg(&step, 1), &made)?;
                        let pos = position(&arg(&step, 2), &arg(&step, 3), &made)?;
                        s.move_to(item, pos).map_err(err)?;
                    }
                    "trash" => s.delete(made_or_id(&arg(&step, 1), &made)?).map_err(err)?,
                    "restore" => s.restore(made_or_id(&arg(&step, 1), &made)?).map_err(err)?,
                    "state" => s.set_state(made_or_id(&arg(&step, 1), &made)?, state_of(&arg(&step, 2))).map_err(err)?,
                    "splice" => {
                        let item = made_or_id(&arg(&step, 1), &made)?;
                        let at = step.get(2).as_f64().unwrap_or(0.0) as usize;
                        let delete = step.get(3).as_f64().unwrap_or(0.0) as usize;
                        s.save_text(item, TextChange::Splice { at, delete, insert: &arg(&step, 4) }).map_err(err)?;
                    }
                    "text" => s.save_text(made_or_id(&arg(&step, 1), &made)?, TextChange::Replace(&arg(&step, 2))).map_err(err)?,
                    // The game data of nyx24 (F124): the check of a block, the slots of a profile,
                    // and a capture that goes for good.
                    "check" => {
                        let item = made_or_id(&arg(&step, 1), &made)?;
                        chaoz_core::gamedata::check_text(&s.get(item).map_err(err)?.text).map_err(|m| err(&m))?;
                    }
                    "settle" => {
                        s.settle_slots(made_or_id(&arg(&step, 1), &made)?, &arg(&step, 2)).map_err(err)?;
                    }
                    "purge" => {
                        s.purge_items(&[made_or_id(&arg(&step, 1), &made)?]).map_err(err)?;
                    }
                    _ => return Err(err("not a step")),
                }
                Ok(())
            })();
            if let Err(e) = r {
                failed = Some(e);
                // The batch rolls back.
                return Err(chaoz_core::Error::Position("a step of the outline failed"));
            }
        }
        Ok(())
    });
    if let Some(e) = failed {
        return Err(e);
    }
    done.map_err(err)?;
    Ok(made.into_iter().map(|i| JsValue::from(i.to_string())).collect())
}
