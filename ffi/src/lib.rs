//! The interface of the chaoz core for the native apps (ADR-003).
//!
//! UniFFI generates the Swift code from the marks in this file. An item id crosses the
//! interface as a string (a UUID). Text positions are in UTF-16 units, as in the editor.
//! No call is made for each key press: the editor saves in the background.

use chaoz_core as core;
use chaoz_core::Search;
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};

uniffi::setup_scaffolding!();

/// An error of the core.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ChaozError {
    #[error("the item {id} does not exist")]
    NotFound { id: String },
    #[error("the move puts the item {id} inside itself")]
    Cycle { id: String },
    #[error("the root and the trash cannot change")]
    Fixed { id: String },
    #[error("incorrect position: {message}")]
    Position { message: String },
    #[error("incorrect item id: {id}")]
    BadId { id: String },
    #[error("{message}")]
    Storage { message: String },
    /// A help request cannot change, for example an agent took it (F036).
    #[error("{message}")]
    Request { message: String },
    /// The sign-in at the server is not valid: the user must sign in again.
    #[error("{message}")]
    SignIn { message: String },
    /// No connection to the server, or an error of the server: the app tries again later.
    #[error("{message}")]
    Network { message: String },
}

fn outline_state_name(s: core::State) -> &'static str {
    match s {
        core::State::None => "",
        core::State::Open => "open",
        core::State::Done => "done",
    }
}

fn outline_state(name: &str) -> core::State {
    match name {
        "open" => core::State::Open,
        "done" => core::State::Done,
        _ => core::State::None,
    }
}

/// An item id, or "$n": the n-th item that the steps of `outline_edit` made.
fn made_or_id(text: &str, made: &[core::ItemId]) -> Result<core::ItemId> {
    match text.strip_prefix('$') {
        Some(n) => n.parse::<usize>().ok().and_then(|n| made.get(n).copied()).ok_or_else(|| ChaozError::Position { message: "no such step".into() }),
        None => id(text),
    }
}

fn outline_position(kind: &str, at: &str, made: &[core::ItemId]) -> Result<core::Position> {
    let at = made_or_id(at, made)?;
    Ok(match kind {
        "first" => core::Position::FirstIn(at),
        "last" => core::Position::LastIn(at),
        "after" => core::Position::After(at),
        "before" => core::Position::Before(at),
        _ => return Err(ChaozError::Position { message: "not a position".into() }),
    })
}

impl From<chaoz_sync::Error> for ChaozError {
    fn from(e: chaoz_sync::Error) -> Self {
        match e {
            chaoz_sync::Error::Core(c) => c.into(),
            chaoz_sync::Error::SignIn(_) => ChaozError::SignIn { message: e.to_string() },
            chaoz_sync::Error::Vault(_) | chaoz_sync::Error::Io(_) => ChaozError::Storage { message: e.to_string() },
            _ => ChaozError::Network { message: e.to_string() },
        }
    }
}

impl From<core::Error> for ChaozError {
    fn from(e: core::Error) -> Self {
        match e {
            core::Error::NotFound(id) => ChaozError::NotFound { id: id.to_string() },
            core::Error::Cycle(id) => ChaozError::Cycle { id: id.to_string() },
            core::Error::Fixed(id) => ChaozError::Fixed { id: id.to_string() },
            core::Error::Position(m) => ChaozError::Position { message: m.to_string() },
            core::Error::Request(m) => ChaozError::Request { message: m },
            other => ChaozError::Storage { message: other.to_string() },
        }
    }
}

type Result<T> = std::result::Result<T, ChaozError>;

fn id(s: &str) -> Result<core::ItemId> {
    core::ItemId::from_str(s).map_err(|_| ChaozError::BadId { id: s.to_string() })
}

/// The id of the root. Each visible item is below it.
/// The version of the client core (ADR-032): the crates core, ffi, sync, mcp, and cli.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[uniffi::export]
pub fn root_id() -> String {
    core::ItemId::ROOT.to_string()
}

/// The id of the trash. A deleted item is below it.
#[uniffi::export]
pub fn trash_id() -> String {
    core::ItemId::TRASH.to_string()
}

/// The task state of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum TaskState {
    None,
    Open,
    Done,
}

impl From<core::State> for TaskState {
    fn from(s: core::State) -> Self {
        match s {
            core::State::None => TaskState::None,
            core::State::Open => TaskState::Open,
            core::State::Done => TaskState::Done,
        }
    }
}

impl From<TaskState> for core::State {
    fn from(s: TaskState) -> Self {
        match s {
            TaskState::None => core::State::None,
            TaskState::Open => core::State::Open,
            TaskState::Done => core::State::Done,
        }
    }
}

/// A view of the notes for the sidebar (F024).
#[derive(Clone, Debug, uniffi::Enum)]
pub enum NoteFilter {
    /// The notes that are not archived.
    All,
    Untagged,
    /// Notes with an open task of the user: a task item or a "- [ ]" line without @ai.
    Todo,
    /// Notes with an open task of an agent, which starts with @ai (ADR-047).
    AiTodo,
    /// Notes changed at or after this wall time in milliseconds.
    ChangedSince { ms: u64 },
    Pinned,
    Archived,
    Trash,
    /// Notes with this tag or a tag below it; case is ignored.
    Tag { tag: String },
    /// Notes that the user shares or that other users share with the user (F033).
    Shared,
    /// AI memory notes: the notes with the tag ai-memory (ADR-044).
    Memory,
    /// Game data notes of nyx24: the notes with the tag nyx24 (ADR-050).
    GameData,
}

impl From<NoteFilter> for core::NoteFilter {
    fn from(f: NoteFilter) -> Self {
        match f {
            NoteFilter::All => core::NoteFilter::All,
            NoteFilter::Untagged => core::NoteFilter::Untagged,
            NoteFilter::Todo => core::NoteFilter::Todo,
            NoteFilter::AiTodo => core::NoteFilter::AiTodo,
            NoteFilter::ChangedSince { ms } => core::NoteFilter::ChangedSince(ms),
            NoteFilter::Pinned => core::NoteFilter::Pinned,
            NoteFilter::Archived => core::NoteFilter::Archived,
            NoteFilter::Trash => core::NoteFilter::Trash,
            NoteFilter::Tag { tag } => core::NoteFilter::Tag(tag),
            NoteFilter::Shared => core::NoteFilter::Shared,
            NoteFilter::Memory => core::NoteFilter::Memory,
            NoteFilter::GameData => core::NoteFilter::GameData,
        }
    }
}

/// A reminder of an open task (ADR-047).
#[derive(Clone, Debug, uniffi::Record)]
pub struct Reminder {
    pub note: String,
    /// The item with the task: the note for a task line of a text note.
    pub item: String,
    /// "YYYY-MM-DD HH:MM" in local time.
    pub at: String,
    pub text: String,
}

/// A tag of the notes and the number of notes with it.
#[derive(Clone, Debug, uniffi::Record)]
pub struct TagCount {
    pub tag: String,
    pub notes: u32,
}

/// What a backup holds (F079).
#[derive(Clone, Debug, uniffi::Record)]
pub struct BackupInfo {
    pub notes: u64,
    pub attachments: u64,
    /// Attachments that the notes refer to, with no bytes on this device.
    pub missing: u64,
    pub bytes: u64,
}

/// The fields of a note that are on or off.
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct NoteFlags {
    pub pinned: bool,
    pub archived: bool,
}

/// Where a create or a move puts an item.
#[derive(Clone, Debug, uniffi::Enum)]
pub enum Position {
    FirstIn { parent: String },
    LastIn { parent: String },
    After { sibling: String },
    Before { sibling: String },
}

impl TryFrom<Position> for core::Position {
    type Error = ChaozError;
    fn try_from(p: Position) -> Result<Self> {
        Ok(match p {
            Position::FirstIn { parent } => core::Position::FirstIn(id(&parent)?),
            Position::LastIn { parent } => core::Position::LastIn(id(&parent)?),
            Position::After { sibling } => core::Position::After(id(&sibling)?),
            Position::Before { sibling } => core::Position::Before(id(&sibling)?),
        })
    }
}

/// A change of the text of an item. Offsets and lengths are in UTF-16 units.
#[derive(Clone, Debug, uniffi::Enum)]
pub enum TextChange {
    /// The new full text. The core finds the change.
    Replace { text: String },
    /// Replace `delete` units at `at` with `insert`.
    Splice { at: u32, delete: u32, insert: String },
}

/// An item as the store holds it now.
/// An item of a subtree: its id, its parent, and its text.
#[derive(Clone, Debug, uniffi::Record)]
pub struct TreeItem {
    pub id: String,
    pub parent: String,
    pub text: String,
    pub state: TaskState,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct Item {
    pub id: String,
    pub parent: Option<String>,
    pub text: String,
    pub state: TaskState,
    pub created_ms: u64,
    pub changed_ms: u64,
}

/// One item that matches a search. Positions are in UTF-16 units.
#[derive(Clone, Debug, uniffi::Record)]
pub struct SearchHit {
    pub item: String,
    /// The first match in the text of the item.
    pub position: u32,
    pub length: u32,
    /// Text around the first match, on one line.
    pub snippet: String,
    /// The first match in the snippet.
    pub snippet_start: u32,
    pub snippet_length: u32,
}

/// The kind of a Markdown span of the core parser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SpanKind {
    Heading { level: u8 },
    Emphasis,
    Strong,
    Strikethrough,
    Code,
    CodeBlock,
    Link,
    Quote,
    ListItem,
    Task { done: bool },
    Table,
}

/// One span of the structure of a Markdown text. Positions are in UTF-16 units.
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct MarkdownSpan {
    pub start: u32,
    pub length: u32,
    pub kind: SpanKind,
}

/// The structure of a Markdown text, from the parser of the core (ADR-012). The editor styler
/// is for the display; this is the truth for tasks and named subitems.
#[uniffi::export]
pub fn markdown_spans(text: String) -> Vec<MarkdownSpan> {
    use core::markdown::SpanKind as K;
    core::markdown::spans(&text)
        .into_iter()
        .map(|s| MarkdownSpan {
            start: s.start as u32,
            length: s.len as u32,
            kind: match s.kind {
                K::Heading(level) => SpanKind::Heading { level },
                K::Emphasis => SpanKind::Emphasis,
                K::Strong => SpanKind::Strong,
                K::Strikethrough => SpanKind::Strikethrough,
                K::Code => SpanKind::Code,
                K::CodeBlock => SpanKind::CodeBlock,
                K::Link => SpanKind::Link,
                K::Quote => SpanKind::Quote,
                K::ListItem => SpanKind::ListItem,
                K::Task { done } => SpanKind::Task { done },
                K::Table => SpanKind::Table,
            },
        })
        .collect()
}

/// The app implements this to know when items change, also by a change from another device later.
#[uniffi::export(with_foreign)]
pub trait StoreObserver: Send + Sync {
    /// The items with a changed text, state, or position.
    fn items_changed(&self, ids: Vec<String>);
}

/// One open store. All methods are safe from any thread; calls run one after the other.
#[derive(uniffi::Object)]
pub struct ChaozStore {
    store: Mutex<core::Store>,
    observer: Mutex<Option<Arc<dyn StoreObserver>>>,
}

impl ChaozStore {
    fn lock(&self) -> MutexGuard<'_, core::Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Tells the observer after the lock of the store is released.
    fn notify(&self, ids: Vec<String>) {
        let o = self.observer.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(o) = o {
            o.items_changed(ids);
        }
    }

    fn parent_of(&self, s: &core::Store, item: core::ItemId) -> Option<String> {
        s.get(item).ok().and_then(|i| i.parent).map(|p| p.to_string())
    }
}

#[uniffi::export]
impl ChaozStore {
    /// Opens or creates the store at the path.
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>> {
        let store = core::Store::open(path)?;
        Ok(Arc::new(ChaozStore { store: Mutex::new(store), observer: Mutex::new(None) }))
    }

    /// Sets or removes the observer of changes.
    pub fn set_observer(&self, observer: Option<Arc<dyn StoreObserver>>) {
        *self.observer.lock().unwrap_or_else(|e| e.into_inner()) = observer;
    }

    pub fn device(&self) -> u64 {
        self.lock().device()
    }

    pub fn get(&self, id: String) -> Result<Item> {
        let it = self.lock().get(self::id(&id)?)?;
        Ok(Item {
            id: it.id.to_string(),
            parent: it.parent.map(|p| p.to_string()),
            text: it.text,
            state: it.state.into(),
            created_ms: it.created_ms,
            changed_ms: it.changed_ms,
        })
    }

    /// Each item below `id`, depth first in the order of the outline (F018).
    pub fn subtree(&self, id: String) -> Result<Vec<TreeItem>> {
        Ok(self
            .lock()
            .subtree(self::id(&id)?)?
            .into_iter()
            .map(|(i, p, text, state)| TreeItem { id: i.to_string(), parent: p.to_string(), text, state: state.into() })
            .collect())
    }

    /// The children of an item, in order.
    pub fn children(&self, parent: String) -> Result<Vec<String>> {
        Ok(self.lock().children(id(&parent)?)?.into_iter().map(|i| i.to_string()).collect())
    }

    pub fn in_trash(&self, id: String) -> Result<bool> {
        Ok(self.lock().in_trash(self::id(&id)?)?)
    }

    /// Creates an item and gives its id.
    pub fn create(&self, position: Position, text: String) -> Result<String> {
        let (new, parent) = {
            let mut s = self.lock();
            let new = s.create(position.try_into()?, &text)?;
            (new, self.parent_of(&s, new))
        };
        self.notify([Some(new.to_string()), parent].into_iter().flatten().collect());
        Ok(new.to_string())
    }

    /// Moves an item, with its children.
    pub fn move_item(&self, id: String, position: Position) -> Result<()> {
        let ids = {
            let mut s = self.lock();
            let item = self::id(&id)?;
            let old = self.parent_of(&s, item);
            s.move_to(item, position.try_into()?)?;
            [Some(id), old, self.parent_of(&s, item)].into_iter().flatten().collect()
        };
        self.notify(ids);
        Ok(())
    }

    /// Moves an item, with its children, to the trash.
    pub fn delete(&self, id: String) -> Result<()> {
        let ids = {
            let mut s = self.lock();
            let item = self::id(&id)?;
            let old = self.parent_of(&s, item);
            s.delete(item)?;
            [Some(id), old].into_iter().flatten().collect()
        };
        self.notify(ids);
        Ok(())
    }

    /// Moves an item from the trash back to its old position.
    pub fn restore(&self, id: String) -> Result<()> {
        let ids = {
            let mut s = self.lock();
            let item = self::id(&id)?;
            s.restore(item)?;
            [Some(id), self.parent_of(&s, item)].into_iter().flatten().collect()
        };
        self.notify(ids);
        Ok(())
    }

    /// Saves a change of the text of an item.
    pub fn save_text(&self, id: String, change: TextChange) -> Result<()> {
        {
            let mut s = self.lock();
            let item = self::id(&id)?;
            match &change {
                TextChange::Replace { text } => s.save_text(item, core::TextChange::Replace(text))?,
                TextChange::Splice { at, delete, insert } => s.save_text(
                    item,
                    core::TextChange::Splice { at: *at as usize, delete: *delete as usize, insert },
                )?,
            }
        }
        self.notify(vec![id]);
        Ok(())
    }

    pub fn set_state(&self, id: String, state: TaskState) -> Result<()> {
        self.lock().set_state(self::id(&id)?, state.into())?;
        self.notify(vec![id]);
        Ok(())
    }

    /// The outline of a note in one call, as the outline of the web client reads it (F068,
    /// web/app/core `outline`): JSON `[[id, parent, text, state], ...]`, the note first with the
    /// parent "", the state "", "open", or "done".
    pub fn outline_json(&self, id: String) -> Result<String> {
        let s = self.lock();
        let note = self::id(&id)?;
        let item = s.get(note)?;
        let items = s.subtree(note)?;
        // Written by hand: a JSON value for each row costs more than the rest of the call.
        let mut out = String::with_capacity(96 * (items.len() + 1) + item.text.len());
        let row = |out: &mut String, id: &str, parent: &str, text: &str, state: core::State| {
            out.push_str("[\"");
            out.push_str(id);
            out.push_str("\",\"");
            out.push_str(parent);
            out.push_str("\",");
            out.push_str(&serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into()));
            out.push_str(",\"");
            out.push_str(outline_state_name(state));
            out.push_str("\"]");
        };
        out.push('[');
        row(&mut out, &note.to_string(), "", &item.text, item.state);
        for (i, p, text, state) in &items {
            out.push(',');
            row(&mut out, &i.to_string(), &p.to_string(), text, *state);
        }
        out.push(']');
        Ok(out)
    }

    /// The steps of one command of the outline in one batch, as `outline_edit` of web/app/core
    /// (F068): `steps` is JSON. Gives the ids of the items that the steps made, in their order;
    /// a step refers to the n-th of them as "$n". If a step fails, no step stays.
    /// - ["create", position, at, text, state]: position is first, last, after, or before
    /// - ["move", item, position, at], ["trash", item], ["restore", item], ["state", item, state]
    /// - ["splice", item, at, delete, insert] in UTF-16 units, ["text", item, text]
    /// - ["check", item], ["settle", note, time], ["purge", item]: the game data of nyx24 (F124)
    pub fn outline_edit(&self, steps: String) -> Result<Vec<String>> {
        let steps: Vec<Vec<serde_json::Value>> =
            serde_json::from_str(&steps).map_err(|e| ChaozError::Position { message: e.to_string() })?;
        let mut made: Vec<core::ItemId> = Vec::new();
        let mut touched: Vec<String> = Vec::new();
        let mut failed: Option<ChaozError> = None;
        let done = {
            let mut s = self.lock();
            s.batch(|s| {
                for step in &steps {
                    let text = |i: usize| step.get(i).and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    let num = |i: usize| step.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0) as usize;
                    let r: Result<()> = (|| {
                        let item = |i: usize| made_or_id(&text(i), &made);
                        match text(0).as_str() {
                            "create" => {
                                let pos = outline_position(&text(1), &text(2), &made)?;
                                let new = s.create(pos, &text(3))?;
                                let state = outline_state(&text(4));
                                if state != core::State::None {
                                    s.set_state(new, state)?;
                                }
                                made.push(new);
                                touched.push(new.to_string());
                            }
                            "move" => {
                                let it = item(1)?;
                                s.move_to(it, outline_position(&text(2), &text(3), &made)?)?;
                                touched.push(it.to_string());
                            }
                            "trash" => s.delete(item(1)?)?,
                            "restore" => s.restore(item(1)?)?,
                            "state" => s.set_state(item(1)?, outline_state(&text(2)))?,
                            "splice" => {
                                let it = item(1)?;
                                s.save_text(it, core::TextChange::Splice { at: num(2), delete: num(3), insert: &text(4) })?;
                                touched.push(it.to_string());
                            }
                            "text" => {
                                let it = item(1)?;
                                s.save_text(it, core::TextChange::Replace(&text(2)))?;
                                touched.push(it.to_string());
                            }
                            // The game data of nyx24 (F124): the check of a block, the slots of a
                            // profile, and a capture that goes for good.
                            "check" => {
                                let it = item(1)?;
                                core::gamedata::check_text(&s.get(it)?.text).map_err(|message| ChaozError::Position { message })?;
                            }
                            "settle" => {
                                let note = item(1)?;
                                for moved in s.settle_slots(note, &text(2))? {
                                    touched.push(moved.to_string());
                                }
                            }
                            "purge" => {
                                s.purge_items(&[item(1)?])?;
                            }
                            _ => return Err(ChaozError::Position { message: "not a step".into() }),
                        }
                        if let Some(id) = step.get(1).and_then(|v| v.as_str()).filter(|t| !t.starts_with('$')) {
                            touched.push(id.to_string());
                        }
                        Ok(())
                    })();
                    if let Err(e) = r {
                        failed = Some(e);
                        // The batch rolls back.
                        return Err(core::Error::Position("a step of the outline failed"));
                    }
                }
                Ok(())
            })
        };
        if let Some(e) = failed {
            return Err(e);
        }
        done?;
        self.notify(touched);
        Ok(made.into_iter().map(|i| i.to_string()).collect())
    }

    /// The items that contain each word of the query, see Search::search of the core.
    pub fn search(&self, query: String, limit: u32, include_trash: bool) -> Result<Vec<SearchHit>> {
        let opts = core::SearchOptions { limit: limit as usize, include_trash, ..Default::default() };
        let hits = self.lock().search(&query, opts)?;
        Ok(hits.into_iter().map(search_hit).collect())
    }

    /// The search of the view Game Builds: the items of the game data notes that contain each
    /// word of the query (ADR-050).
    pub fn search_game(&self, query: String, limit: u32) -> Result<Vec<SearchHit>> {
        let s = self.lock();
        let games = s.game_notes()?;
        let opts = core::SearchOptions { limit: limit as usize, include_game: true, ..Default::default() };
        let mut out = Vec::new();
        for h in s.search(&query, opts)? {
            if s.note_of(h.item)?.is_some_and(|n| games.contains(&n)) {
                out.push(search_hit(h));
            }
        }
        Ok(out)
    }

    /// Changes when another process, for example the command-line tool, changed the store.
    /// Compare it after the app becomes active or when the store file changes, then read again.
    pub fn data_version(&self) -> Result<u64> {
        Ok(self.lock().data_version()?)
    }

    /// The items with the most recent changes.
    pub fn recent(&self, limit: u32) -> Result<Vec<String>> {
        Ok(self.lock().recent(limit as usize)?.into_iter().map(|i| i.to_string()).collect())
    }

    /// The note of an item: its ancestor right under the root, or the item if it is a note.
    pub fn note_of(&self, id: String) -> Result<Option<String>> {
        Ok(self.lock().note_of(self::id(&id)?)?.map(|i| i.to_string()))
    }

    /// The notes with the most recent changes, also of their items; for the note list.
    pub fn recent_notes(&self, limit: u32) -> Result<Vec<String>> {
        Ok(self.lock().recent_notes(limit as usize)?.into_iter().map(|i| i.to_string()).collect())
    }

    /// The notes of a filter of the sidebar: pinned notes first, then the newest change first.
    pub fn notes(&self, filter: NoteFilter, limit: u32) -> Result<Vec<String>> {
        Ok(self.lock().notes(&filter.into(), limit as usize)?.into_iter().map(|i| i.to_string()).collect())
    }

    /// The reminders of the open tasks of the notes that are not in the trash, the earliest first.
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        Ok(self
            .lock()
            .reminders()?
            .into_iter()
            .map(|r| Reminder { note: r.note.to_string(), item: r.item.to_string(), at: r.at, text: r.text })
            .collect())
    }

    /// The tags of the notes that are not archived or in the trash, sorted by name.
    pub fn tags(&self) -> Result<Vec<TagCount>> {
        Ok(self.lock().tags()?.into_iter().map(|(tag, notes)| TagCount { tag, notes }).collect())
    }

    pub fn flags(&self, id: String) -> Result<NoteFlags> {
        let s = self.lock();
        let i = self::id(&id)?;
        Ok(NoteFlags { pinned: s.flag(i, core::Flag::Pinned)?.0, archived: s.flag(i, core::Flag::Archived)?.0 })
    }

    pub fn set_pinned(&self, id: String, on: bool) -> Result<()> {
        self.lock().set_flag(self::id(&id)?, core::Flag::Pinned, on)?;
        self.notify(vec![id]);
        Ok(())
    }

    pub fn set_archived(&self, id: String, on: bool) -> Result<()> {
        self.lock().set_flag(self::id(&id)?, core::Flag::Archived, on)?;
        self.notify(vec![id]);
        Ok(())
    }

    /// Call when the user is idle, for example after 2 seconds with no typing (ADR-013).
    pub fn maintain(&self) -> Result<()> {
        Ok(self.lock().maintain()?)
    }

    /// Call at the end of a bulk import (ADR-013). This can take seconds.
    pub fn optimize(&self) -> Result<()> {
        Ok(self.lock().optimize()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as M;

    struct Seen(M<Vec<String>>);
    impl StoreObserver for Seen {
        fn items_changed(&self, ids: Vec<String>) {
            self.0.lock().unwrap().extend(ids);
        }
    }

    #[test]
    fn the_interface_changes_and_finds_items_and_tells_the_observer() {
        let dir = tempfile::tempdir().unwrap();
        let s = ChaozStore::open(dir.path().join("s.db").to_string_lossy().into()).unwrap();
        let seen = Arc::new(Seen(M::new(vec![])));
        s.set_observer(Some(seen.clone()));
        let a = s.create(Position::LastIn { parent: root_id() }, "buy milk".into()).unwrap();
        assert!(seen.0.lock().unwrap().contains(&a));
        s.save_text(a.clone(), TextChange::Splice { at: 4, delete: 4, insert: "oat milk".into() }).unwrap();
        assert_eq!(s.get(a.clone()).unwrap().text, "buy oat milk");
        let hits = s.search("oat".into(), 10, false).unwrap();
        assert_eq!(hits[0].item, a);
        assert_eq!(hits[0].position, 4);
        assert!(matches!(s.get("nonsense".into()), Err(ChaozError::BadId { .. })));
        s.delete(a.clone()).unwrap();
        assert!(s.in_trash(a.clone()).unwrap());
        assert!(matches!(s.move_item(root_id(), Position::LastIn { parent: a }), Err(ChaozError::Fixed { .. })));
    }
}

// ---------- sync (F031) ----------

#[uniffi::export]
impl ChaozStore {
    /// True if the note is an inbox note of nyx24: its images come only on request (F127).
    pub fn is_inbox(&self, note: String) -> Result<bool> {
        Ok(self.lock().is_inbox(id(&note)?)?)
    }

    /// True if the server refused a change of the note: the app does not let the user edit it.
    pub fn is_read_only(&self, id: String) -> Result<bool> {
        Ok(self.lock().is_read_only(self::id(&id)?)?)
    }

    /// Keeps the bytes of a pasted or dropped file as an attachment (F032).
    pub fn put_attachment(&self, data: Vec<u8>) -> Result<AttachmentInfo> {
        let a = self.lock().put_attachment(&data)?;
        Ok(AttachmentInfo { hash: a.hash, size: a.size, mime: a.mime })
    }

    /// The file of an attachment, if this device has it.
    pub fn attachment_path(&self, hash: String) -> Option<String> {
        self.lock().attachment_path(&hash).map(|p| p.to_string_lossy().to_string())
    }

    /// Writes a backup of all notes and their attachments as a zip file to `path` (F079). The
    /// file appears only when it is complete.
    pub fn backup(&self, path: String) -> Result<BackupInfo> {
        let path = std::path::PathBuf::from(path);
        let part = path.with_extension("zip.part");
        let io = |e: std::io::Error| ChaozError::from(core::Error::Text(format!("backup: {e}")));
        let mut file = std::io::BufWriter::new(std::fs::File::create(&part).map_err(io)?);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let done = {
            let s = self.lock();
            s.backup(&mut file, now, &mut |h| s.attachment_bytes(h))
        };
        drop(file);
        match done {
            Ok(b) => {
                std::fs::rename(&part, &path).map_err(io)?;
                Ok(BackupInfo { notes: b.notes as u64, attachments: b.attachments as u64, missing: b.missing as u64, bytes: b.bytes })
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                Err(e.into())
            }
        }
    }

    /// Writes a note as a typeset PDF to the path (F095): A4, a table of contents with links, PDF
    /// bookmarks, and page numbers. Gives the number of bytes.
    pub fn export_pdf(&self, note: String, path: String) -> Result<u64> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let pdf_error = |e| match e {
            chaoz_pdf::Error::Store(e) => ChaozError::from(e),
            e => ChaozError::from(core::Error::Text(e.to_string())),
        };
        // The store is locked only to read the note: the layout runs with no lock, so that the
        // app can save and sync meanwhile.
        let prepared = {
            let s = self.lock();
            let note = id(&note)?;
            let note = s.note_of(note)?.unwrap_or(note);
            chaoz_pdf::prepare(&s, note, &mut |h| s.attachment_bytes(h).ok().flatten(), now).map_err(pdf_error)?
        };
        let bytes = prepared.render().map_err(pdf_error)?;
        std::fs::write(&path, &bytes).map_err(|e| ChaozError::from(core::Error::Text(format!("PDF: {e}"))))?;
        Ok(bytes.len() as u64)
    }

    /// The hashes of the attachments of a note and its items.
    pub fn attachments_of(&self, note: String) -> Result<Vec<String>> {
        Ok(self.lock().attachments_of(id(&note)?)?)
    }

    /// The owner and the role of a shared note, or none for a note that is not shared (F033).
    pub fn share_mark(&self, note: String) -> Result<Option<ShareMark>> {
        Ok(self.lock().share_mark(id(&note)?)?.map(|m| ShareMark {
            owner: m.owner,
            role: match m.role {
                core::ShareRole::Owner => ShareRole::Owner,
                core::ShareRole::Read => ShareRole::Read,
                core::ShareRole::Write => ShareRole::Write,
            },
            members: m.members,
        }))
    }

    /// The help request of a note, or none if the note never had one (F036).
    pub fn help_request(&self, note: String) -> Result<Option<HelpRequest>> {
        Ok(self.lock().help_request(id(&note)?)?.map(|r| HelpRequest {
            text: r.text,
            asked_by: r.asked_by,
            asked_ms: r.asked_ms,
            state: r.state.into(),
            agent: r.agent,
            changed_ms: r.changed_ms,
            answer: r.answer,
            versions: r.versions,
        }))
    }

    /// The state of the request of a note, for the note list: a read with no text.
    pub fn request_state(&self, note: String) -> Result<Option<RequestState>> {
        Ok(self.lock().request_state(id(&note)?)?.map(Into::into))
    }

    /// Note › Ask AI: a new open request replaces the request before it. The next sync sends it.
    pub fn ask_help(&self, note: String, text: String, asked_by: String) -> Result<()> {
        self.lock().ask_help(id(&note)?, &text, &asked_by)?;
        self.notify(vec![note]);
        Ok(())
    }

    /// The name of the agent whose change Edit › Undo AI Change takes back, or none (F037).
    pub fn last_agent_change(&self, note: String) -> Result<Option<String>> {
        Ok(self.lock().last_agent_change(id(&note)?)?.map(|v| v.author.name))
    }

    /// Edit › Undo AI Change: the note as it was before the last change of a local agent. False
    /// if there is none, or the note changed after it.
    pub fn undo_agent_change(&self, note: String) -> Result<bool> {
        let ids = {
            let mut s = self.lock();
            let n = id(&note)?;
            if !s.undo_agent_change(n)? {
                return Ok(false);
            }
            let mut ids: Vec<String> = s.subtree(n)?.into_iter().map(|(i, ..)| i.to_string()).collect();
            ids.push(note);
            ids
        };
        self.notify(ids);
        Ok(true)
    }

    /// Cancels the request of a note.
    pub fn cancel_help(&self, note: String) -> Result<()> {
        self.lock().cancel_help(id(&note)?)?;
        self.notify(vec![note]);
        Ok(())
    }

    /// The note as it is now, as the content of a version: for Undo of a restore, and to compare
    /// a version with the note (F034).
    pub fn note_version(&self, note: String) -> Result<Arc<NoteVersion>> {
        Ok(Arc::new(NoteVersion(self.lock().note_content(id(&note)?)?)))
    }

    /// Makes the note equal to a version with new changes, which the next sync sends.
    pub fn restore_note(&self, version: Arc<NoteVersion>) -> Result<()> {
        let ids = {
            let mut s = self.lock();
            s.restore_note(&version.0)?;
            let note = version.0.note;
            let mut ids: Vec<String> = s.subtree(note)?.into_iter().map(|(i, ..)| i.to_string()).collect();
            ids.push(note.to_string());
            ids
        };
        self.notify(ids);
        Ok(())
    }
}

/// The state of a help request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RequestState {
    Open,
    Taken,
    Done,
    Canceled,
}

impl From<core::RequestState> for RequestState {
    fn from(s: core::RequestState) -> Self {
        match s {
            core::RequestState::Open => RequestState::Open,
            core::RequestState::Taken => RequestState::Taken,
            core::RequestState::Done => RequestState::Done,
            core::RequestState::Canceled => RequestState::Canceled,
        }
    }
}

/// A help request of a note (F036).
#[derive(Clone, Debug, uniffi::Record)]
pub struct HelpRequest {
    pub text: String,
    /// The name of the user who asked.
    pub asked_by: String,
    pub asked_ms: u64,
    pub state: RequestState,
    /// The name of the agent that took or finished the request.
    pub agent: String,
    pub changed_ms: u64,
    pub answer: String,
    /// The versions of the note that the agent made, the oldest first.
    pub versions: Vec<u64>,
}

/// One attachment of the store.
#[derive(Clone, Debug, uniffi::Record)]
pub struct AttachmentInfo {
    /// The SHA-256 of the bytes: the address `att:<hash>` in a text refers to it.
    pub hash: String,
    pub size: u64,
    pub mime: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ShareRole {
    /// The note of the user, with members.
    Owner,
    Read,
    Write,
}

/// What the device knows of a shared note (F033).
#[derive(Clone, Debug, uniffi::Record)]
pub struct ShareMark {
    /// The name of the owner. Empty for a note of the user.
    pub owner: String,
    pub role: ShareRole,
    /// The members of a note of the user.
    pub members: u32,
}

/// One member of a note.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ShareMember {
    pub name: String,
    /// `read` or `write`.
    pub role: String,
}

/// The owner, the role of the user, and the members of a note, from the server.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ShareInfo {
    pub owner: String,
    /// `owner`, `read`, or `write`.
    pub role: String,
    pub members: Vec<ShareMember>,
}

/// What an MCP endpoint gives an agent (F035).
#[derive(Clone, Debug, uniffi::Record)]
pub struct EndpointSpec {
    pub name: String,
    /// `all`, `tag`, or `notes`.
    pub scope: String,
    pub tag: String,
    pub notes: Vec<String>,
    /// The notes that other users share are in the scope too.
    pub shared: bool,
    pub write: bool,
    pub create: bool,
    /// The end date in milliseconds, or 0 for none.
    pub ends_ms: u64,
    /// The tag that the server puts on each note that the agent creates or changes, or "" for none (F083).
    pub mark: String,
}

/// One MCP endpoint of the user.
#[derive(Clone, Debug, uniffi::Record)]
pub struct EndpointInfo {
    pub id: String,
    /// The address that the agent connects to.
    pub url: String,
    pub spec: EndpointSpec,
    pub enabled: bool,
    pub has_token: bool,
}

/// One call of an agent at an endpoint.
#[derive(Clone, Debug, uniffi::Record)]
pub struct EndpointCall {
    pub at_ms: u64,
    pub tool: String,
    /// The note of the call, or empty.
    pub note: String,
}

/// The body of a new or a changed endpoint, as the server takes it.
fn endpoint_body(spec: &EndpointSpec) -> serde_json::Value {
    serde_json::json!({
        "name": spec.name, "scope": spec.scope, "tag": spec.tag, "notes": spec.notes,
        "shared": spec.shared, "write": spec.write, "create": spec.create, "ends_ms": spec.ends_ms,
        "mark": spec.mark,
    })
}

fn endpoint_info(v: &serde_json::Value) -> EndpointInfo {
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    EndpointInfo {
        id: text("id"),
        url: text("url"),
        spec: EndpointSpec {
            name: text("name"),
            scope: text("scope"),
            tag: text("tag"),
            notes: v["notes"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default(),
            shared: v["shared"].as_bool().unwrap_or(false),
            write: v["write"].as_bool().unwrap_or(false),
            create: v["create"].as_bool().unwrap_or(false),
            ends_ms: v["ends_ms"].as_u64().unwrap_or(0),
            mark: text("mark"),
        },
        enabled: v["enabled"].as_bool().unwrap_or(false),
        has_token: v["has_token"].as_bool().unwrap_or(false),
    }
}

/// The content of one version of a note (F034).
#[derive(uniffi::Object)]
pub struct NoteVersion(core::NoteContent);

#[uniffi::export]
impl NoteVersion {
    /// The note as Markdown: its text, then its items as a list.
    pub fn markdown(&self) -> String {
        self.0.markdown()
    }

    pub fn note(&self) -> String {
        self.0.note.to_string()
    }
}

/// One version of a note on the server.
#[derive(Clone, Debug, uniffi::Record)]
pub struct VersionEntry {
    pub seq: u64,
    pub at_ms: u64,
    /// The user and the device, or the agent.
    pub author: String,
    pub agent: bool,
    pub summary: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum DiffKind {
    Same,
    Added,
    Removed,
}

/// One line of a comparison.
#[derive(Clone, Debug, uniffi::Record)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
}

/// The lines of two texts, compared: the lines that stay, that the new text adds, and that it removes.
#[uniffi::export]
pub fn diff_lines(old: String, new: String) -> Vec<DiffLine> {
    core::diff_lines(&old, &new)
        .into_iter()
        .map(|l| match l {
            core::DiffLine::Same(text) => DiffLine { kind: DiffKind::Same, text },
            core::DiffLine::Added(text) => DiffLine { kind: DiffKind::Added, text },
            core::DiffLine::Removed(text) => DiffLine { kind: DiffKind::Removed, text },
        })
        .collect()
}

/// What one push did.
#[derive(Clone, Debug, uniffi::Record)]
pub struct SyncReport {
    /// The batches that the server took.
    pub sent: u32,
    /// The notes that the server refused: they are read-only now.
    pub refused: Vec<String>,
    /// Why some changes wait for the next sync.
    pub waiting: Vec<String>,
    /// True if the storage of the account or of the server is full: the changes wait.
    pub full: bool,
    /// The storage of the account after the push, if the server gave it.
    pub usage: Option<SyncUsage>,
}

/// The storage of the account on the server (F042).
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct SyncUsage {
    /// The bytes that the notes and attachments of the account use.
    pub used: u64,
    /// The limit of the account in bytes.
    pub limit: u64,
    /// The bytes that the account can add now.
    pub room: u64,
    /// True if the room is less than a tenth of the limit.
    pub near: bool,
}

impl From<chaoz_sync::Usage> for SyncUsage {
    fn from(u: chaoz_sync::Usage) -> Self {
        SyncUsage { used: u.used, limit: u.limit, room: u.room, near: u.near() }
    }
}

#[uniffi::export]
impl SyncFetched {
    /// The storage of the account that the server gave with the changes.
    pub fn usage(&self) -> Option<SyncUsage> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|f| f.usage).map(SyncUsage::from)
    }
}

/// The keychain access group that the iOS app and its extensions share (ADR-048).
#[cfg(target_os = "ios")]
const IOS_ACCESS_GROUP: &str = "6X9SR4MVJ7.at.73c.chaoz.shared";

fn vault() -> Arc<dyn chaoz_sync::Vault> {
    #[cfg(target_os = "macos")]
    return Arc::new(chaoz_sync::vault::Keychain::new("app"));
    #[cfg(target_os = "ios")]
    return Arc::new(chaoz_sync::vault::Keychain::shared("app", IOS_ACCESS_GROUP));
    #[cfg(not(target_vendor = "apple"))]
    Arc::new(chaoz_sync::MemoryVault::default())
}

/// A sign-in that waits for the browser.
#[derive(uniffi::Object)]
pub struct SyncLogin {
    url: String,
    login: Mutex<Option<chaoz_sync::Login>>,
}

/// Registers this device at the server. The app opens `url()` in the browser, then calls
/// `finish` off the main thread.
#[uniffi::export]
pub fn sync_begin_login(server: String, device: String) -> Result<Arc<SyncLogin>> {
    let login = chaoz_sync::begin_login(&server, &device, &chaoz_sync::Tls::default())?;
    Ok(Arc::new(SyncLogin { url: login.url.clone(), login: Mutex::new(Some(login)) }))
}

/// As `sync_begin_login`, for an app that receives the redirect itself (iOS, ADR-048): the
/// app opens `url()` in ASWebAuthenticationSession and gives the address that the browser came
/// back to to `finish_callback`.
#[uniffi::export]
pub fn sync_begin_app_login(server: String, device: String, redirect: String) -> Result<Arc<SyncLogin>> {
    let login = chaoz_sync::begin_app_login(&server, &device, &redirect, &chaoz_sync::Tls::default())?;
    Ok(Arc::new(SyncLogin { url: login.url.clone(), login: Mutex::new(Some(login)) }))
}

impl SyncLogin {
    /// Keeps the account in the keychain and gives its client.
    fn connect(account: chaoz_sync::Account) -> Result<Arc<SyncClient>> {
        let v = vault();
        v.save(&account).map_err(ChaozError::from)?;
        Ok(Arc::new(SyncClient::new(chaoz_sync::Client::new(account, v, chaoz_sync::Tls::default())?)))
    }

    fn take(&self) -> Result<chaoz_sync::Login> {
        self.login.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or(ChaozError::SignIn { message: "the sign-in ended".into() })
    }
}

#[uniffi::export]
impl SyncLogin {
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// Finishes a sign-in of `sync_begin_app_login` with the callback address, and keeps the
    /// sign-in in the keychain. Call it off the main thread: it asks the server for the tokens.
    pub fn finish_callback(&self, url: String) -> Result<Arc<SyncClient>> {
        let account = self.take()?.finish_callback(&url)?;
        Self::connect(account)
    }

    /// Waits for the browser and keeps the sign-in in the keychain.
    pub fn finish(&self, timeout_seconds: u32) -> Result<Arc<SyncClient>> {
        let account = self.take()?.finish(std::time::Duration::from_secs(timeout_seconds.into()))?;
        Self::connect(account)
    }
}

/// The client of the account in the keychain, or none with no sign-in.
#[uniffi::export]
pub fn sync_restore() -> Result<Option<Arc<SyncClient>>> {
    Ok(chaoz_sync::Client::restore(vault(), chaoz_sync::Tls::default())?.map(|client| Arc::new(SyncClient::new(client))))
}

/// The changes that `fetch` got, for `apply`.
#[derive(uniffi::Object)]
pub struct SyncFetched(Mutex<Option<chaoz_sync::Fetched>>);

/// The connection of this device to its server. The methods block: call them off the main
/// thread, except `apply`, which only merges.
#[derive(uniffi::Object)]
pub struct SyncClient {
    client: Arc<chaoz_sync::Client>,
    /// The listener of the live channel, from the first `wait_change` on (F088).
    live: Mutex<Option<Listener>>,
    /// True after the first listener started.
    started: std::sync::atomic::AtomicBool,
}

/// A message of the listener thread to `wait_change`.
enum Heard {
    Change,
    /// An AI agent changed this note (F103).
    Editing { note: String, by: String },
    Failed(chaoz_sync::Error),
}

/// An AI agent that changed a note just now (F103).
#[derive(Clone, Debug, uniffi::Record)]
pub struct AgentEdit {
    pub note: String,
    /// The name of the connection of the agent, for example "Claude".
    pub by: String,
}

/// What the live channel told in one `wait_live` (F103).
#[derive(Clone, Debug, uniffi::Record)]
pub struct LiveNews {
    /// True if a note changed on a different device: the app syncs.
    pub changed: bool,
    /// The agents that changed notes, one entry for each note.
    pub editing: Vec<AgentEdit>,
}

/// A thread that keeps one connection to the live channel open and gives each change to
/// `wait_change`. Before, each `wait_change` opened a new connection, and a change in the gap
/// between two connections waited for the next timer of the app.
struct Listener {
    heard: std::sync::mpsc::Receiver<Heard>,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl Listener {
    /// Starts the thread. After a connection that is not the first, it gives a change, so that
    /// the app syncs the changes that came while it had no connection.
    fn start(client: Arc<chaoz_sync::Client>, first: bool) -> Self {
        use std::sync::atomic::Ordering;
        let (tx, heard) = std::sync::mpsc::channel();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let mut again = !first;
            while !flag.load(Ordering::Relaxed) {
                if again && tx.send(Heard::Change).is_err() {
                    return;
                }
                again = true;
                // The server sends a sign of life at each heartbeat, so the thread sees the stop.
                let r = client.listen(&flag, std::time::Duration::from_secs(24 * 3600), |e| {
                    let _ = match e {
                        chaoz_sync::Event::Alive => Ok(()),
                        chaoz_sync::Event::Editing { note, by } => tx.send(Heard::Editing { note: note.to_string(), by }),
                        _ => tx.send(Heard::Change),
                    };
                });
                if let Err(e) = r {
                    let _ = tx.send(Heard::Failed(e));
                    return;
                }
            }
        });
        Listener { heard, stop }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl SyncClient {
    fn new(client: chaoz_sync::Client) -> Self {
        SyncClient { client: Arc::new(client), live: Mutex::new(None), started: Default::default() }
    }

    /// True if a listener started before. The first call gives false.
    fn started(&self) -> bool {
        self.started.swap(true, std::sync::atomic::Ordering::Relaxed)
    }
}

#[uniffi::export]
impl SyncClient {
    pub fn server(&self) -> String {
        self.client.server().to_string()
    }

    pub fn user(&self) -> String {
        self.client.user()
    }

    /// Sends the changes of this device.
    pub fn push(&self, store: Arc<ChaozStore>) -> Result<SyncReport> {
        let r = self.client.push(&store.store)?;
        Ok(SyncReport {
            sent: r.sent as u32,
            refused: r.refused.iter().map(|n| n.to_string()).collect(),
            waiting: r.waiting,
            full: r.full,
            usage: r.usage.map(SyncUsage::from),
        })
    }

    /// The storage of the account on the server.
    pub fn usage(&self) -> Result<SyncUsage> {
        Ok(self.client.usage()?.into())
    }

    /// Gets the changes of the server. The store does not change.
    pub fn fetch(&self, store: Arc<ChaozStore>) -> Result<Arc<SyncFetched>> {
        Ok(Arc::new(SyncFetched(Mutex::new(Some(self.client.fetch(&store.store)?)))))
    }

    /// Merges the changes of `fetch`. Gives the notes that changed.
    pub fn apply(&self, store: Arc<ChaozStore>, fetched: Arc<SyncFetched>) -> Result<Vec<String>> {
        let Some(f) = fetched.0.lock().unwrap_or_else(|e| e.into_inner()).take() else { return Ok(Vec::new()) };
        let changed: Vec<String> = self.client.apply(&store.store, f)?.iter().map(|n| n.to_string()).collect();
        if !changed.is_empty() {
            store.notify(changed.clone());
        }
        Ok(changed)
    }

    /// Waits on the live channel for a change of a different device. True after a change,
    /// false at the end of the time. The connection stays open between two calls (F088). After
    /// an error the next call opens a new connection and gives true at once, so that the app
    /// syncs the changes that it missed.
    pub fn wait_change(&self, timeout_seconds: u32) -> Result<bool> {
        Ok(self.wait_live(timeout_seconds)?.changed)
    }

    /// As `wait_change`, and tells which AI agents changed which notes (F103), so that the app
    /// can show "Claude is editing" on the open note.
    pub fn wait_live(&self, timeout_seconds: u32) -> Result<LiveNews> {
        use std::sync::mpsc::RecvTimeoutError;
        let mut live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let l = match live.take() {
            Some(l) => l,
            None => Listener::start(self.client.clone(), !self.started()),
        };
        let mut news = LiveNews { changed: false, editing: Vec::new() };
        let add = |news: &mut LiveNews, h: Heard| -> Option<chaoz_sync::Error> {
            match h {
                Heard::Change => news.changed = true,
                Heard::Editing { note, by } => {
                    news.editing.retain(|e| e.note != note);
                    news.editing.push(AgentEdit { note, by });
                }
                Heard::Failed(e) => return Some(e),
            }
            None
        };
        match l.heard.recv_timeout(std::time::Duration::from_secs(timeout_seconds.into())) {
            Ok(h) => {
                if let Some(e) = add(&mut news, h) {
                    return Err(e.into());
                }
                // Many changes in a row give one sync.
                while let Ok(h) = l.heard.try_recv() {
                    if let Some(e) = add(&mut news, h) {
                        return Err(e.into());
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                news.changed = true;
                return Ok(news);
            }
        }
        *live = Some(l);
        Ok(news)
    }

    /// Gets the attachments of the notes that this device does not have, up to 16 MB each.
    /// Gives their number.
    pub fn get_attachments(&self, store: Arc<ChaozStore>, notes: Vec<String>) -> Result<u32> {
        let notes = notes.iter().map(|n| id(n)).collect::<Result<Vec<_>>>()?;
        Ok(self.client.get_attachments(&store.store, &notes)?.0 as u32)
    }

    /// Gets one attachment of any size, for a note that the user opens.
    pub fn fetch_attachment(&self, store: Arc<ChaozStore>, note: String, hash: String) -> Result<bool> {
        Ok(self.client.fetch_attachment(&store.store, id(&note)?, &hash)?)
    }

    /// The owner, the role of the user, and the members of a note (F033).
    pub fn share_info(&self, note: String) -> Result<ShareInfo> {
        let i = self.client.share_info(id(&note)?)?;
        Ok(ShareInfo {
            owner: i.owner,
            role: i.role,
            members: i.members.into_iter().map(|m| ShareMember { name: m.name, role: m.role }).collect(),
        })
    }

    /// Shares a note of the user with a user, or changes the role: `read` or `write`.
    pub fn share(&self, note: String, user: String, role: String) -> Result<()> {
        Ok(self.client.share(id(&note)?, &user, &role)?)
    }

    /// Removes a member from a note of the user.
    pub fn unshare(&self, note: String, user: String) -> Result<()> {
        Ok(self.client.unshare(id(&note)?, &user)?)
    }

    /// Leaves a note of a different user: this store drops its copy.
    pub fn leave(&self, store: Arc<ChaozStore>, note: String) -> Result<()> {
        self.client.leave(&store.store, id(&note)?)?;
        store.notify(vec![note]);
        Ok(())
    }

    /// The MCP endpoints of the user (F035).
    pub fn endpoints(&self) -> Result<Vec<EndpointInfo>> {
        Ok(self.client.endpoints()?.iter().map(endpoint_info).collect())
    }

    pub fn create_endpoint(&self, spec: EndpointSpec) -> Result<EndpointInfo> {
        Ok(endpoint_info(&self.client.create_endpoint(endpoint_body(&spec))?))
    }

    /// Makes an endpoint from a preset of the server: "nyx24" gives the scope #nyx24, change and
    /// create, the mark nyx24, and no end date (F125).
    pub fn create_preset_endpoint(&self, preset: String) -> Result<EndpointInfo> {
        Ok(endpoint_info(&self.client.create_endpoint(serde_json::json!({ "preset": preset }))?))
    }

    /// Changes the name, scope, rights, end date, and mark tag of an endpoint (F083). The address,
    /// the token, and the OAuth connections stay.
    pub fn change_endpoint(&self, id: String, spec: EndpointSpec) -> Result<EndpointInfo> {
        Ok(endpoint_info(&self.client.update_endpoint(&id, endpoint_body(&spec))?))
    }

    /// Turns an endpoint on or off at once.
    pub fn set_endpoint_enabled(&self, id: String, enabled: bool) -> Result<()> {
        self.client.update_endpoint(&id, serde_json::json!({ "enabled": enabled }))?;
        Ok(())
    }

    pub fn delete_endpoint(&self, id: String) -> Result<()> {
        Ok(self.client.delete_endpoint(&id)?)
    }

    /// A new long token for an agent with no OAuth. The old token stops.
    pub fn endpoint_token(&self, id: String) -> Result<String> {
        Ok(self.client.endpoint_token(&id)?)
    }

    pub fn endpoint_log(&self, id: String) -> Result<Vec<EndpointCall>> {
        Ok(self
            .client
            .endpoint_log(&id)?
            .iter()
            .map(|c| EndpointCall {
                at_ms: c["at_ms"].as_u64().unwrap_or(0),
                tool: c["tool"].as_str().unwrap_or_default().to_string(),
                note: c["note"].as_str().unwrap_or_default().to_string(),
            })
            .collect())
    }

    /// The versions of a note on the server, the newest first.
    pub fn versions(&self, note: String) -> Result<Vec<VersionEntry>> {
        Ok(self
            .client
            .versions(id(&note)?)?
            .into_iter()
            .map(|v| VersionEntry { seq: v.seq, at_ms: v.at_ms, author: v.author, agent: v.agent, summary: v.summary })
            .collect())
    }

    /// The content of one version of a note.
    pub fn version(&self, note: String, seq: u64) -> Result<Arc<NoteVersion>> {
        Ok(Arc::new(NoteVersion(self.client.version(id(&note)?, seq)?)))
    }

    /// Save Version: the note as the server has it becomes a version. Push first. Gives the
    /// number of the new version, or none if the note did not change.
    pub fn save_version(&self, note: String) -> Result<Option<u64>> {
        Ok(self.client.save_version(id(&note)?)?)
    }

    /// Ends the connection and removes the sign-in from the keychain. With `remove_notes`, the
    /// store loses each note.
    pub fn sign_out(&self, store: Arc<ChaozStore>, remove_notes: bool) -> Result<()> {
        Ok(self.client.sign_out(&store.store, remove_notes)?)
    }
}

/// A hit of the core as a hit of the FFI.
fn search_hit(h: core::SearchHit) -> SearchHit {
    SearchHit {
        item: h.item.to_string(),
        position: h.position as u32,
        length: h.length as u32,
        snippet: h.snippet,
        snippet_start: h.snippet_match.0 as u32,
        snippet_length: h.snippet_match.1 as u32,
    }
}
