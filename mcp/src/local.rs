//! The backend of one store on this device, for `chaoz mcp` (F037). The scope is each note of
//! the store that is not in the trash. It needs no server and no account.
//! Each change of a note is one transaction with a version before and after it, so that Edit ›
//! Undo AI Change of the app takes it back. The app can write the store file at the same time:
//! the store catches up with those writes before each use.

use crate::{Backend, Error, Hit, NoteRef, Result, Rights, StoreFn, title};
use chaoz_core::{Author, ItemId, NoteFilter, OutlineLine, Position, Search, SearchOptions, Store, VersionInfo};
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct LocalBackend {
    store: Arc<Mutex<Store>>,
    rights: Rights,
    /// The name of the client, which the versions and the help requests show.
    agent: Mutex<String>,
}

impl LocalBackend {
    pub fn new(store: Arc<Mutex<Store>>, rights: Rights) -> Self {
        LocalBackend { store, rights, agent: Mutex::new("AI agent".into()) }
    }

    fn lock(&self) -> MutexGuard<'_, Store> {
        let mut s = self.store.lock().unwrap_or_else(|e| e.into_inner());
        // A failed check leaves the cache: the next batch checks again with the write lock.
        let _ = s.catch_up();
        s
    }

    fn author(&self) -> Author {
        let name = self.agent.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Author { id: format!("local:{name}"), name, agent: true }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The note is a note of the list: an item right under the root.
fn is_note(s: &Store, note: ItemId) -> Result<()> {
    match s.get(note) {
        Ok(i) if i.parent == Some(ItemId::ROOT) => Ok(()),
        _ => Err(Error::Denied(format!("no note {note}"))),
    }
}

impl Backend for LocalBackend {
    fn rights(&self) -> Rights {
        self.rights
    }

    fn name(&self) -> String {
        "the notes on this device".into()
    }

    fn list(&self, tag: Option<&str>, limit: usize) -> Result<Vec<NoteRef>> {
        let s = self.lock();
        let filter = tag.map_or(NoteFilter::All, |t| NoteFilter::Tag(t.to_string()));
        s.notes_with(&filter, limit, true)?
            .into_iter()
            .map(|id| {
                let i = s.get(id)?;
                Ok(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: None, memory: s.is_memory(id)?, game: s.is_game(id)? })
            })
            .collect()
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<Hit>> {
        let s = self.lock();
        let hits = s.search(query, SearchOptions { limit, include_memory: true, include_game: true, ..SearchOptions::default() })?;
        let mut out = Vec::new();
        for h in hits {
            if let Some(note) = s.note_of(h.item)? {
                out.push(Hit { note, item: h.item, snippet: h.snippet });
            }
        }
        Ok(out)
    }

    fn read(&self, note: ItemId, f: StoreFn<'_>) -> Result<Value> {
        let mut s = self.lock();
        is_note(&s, note)?;
        f(&mut s)
    }

    fn change(&self, note: ItemId, _tool: &str, f: StoreFn<'_>) -> Result<Value> {
        if !self.rights.write {
            return Err(Error::Denied("the connection cannot write".into()));
        }
        let author = self.author();
        let mut s = self.lock();
        is_note(&s, note)?;
        let mut failed = None;
        let r = s.agent_change(note, &author, now_ms(), |s| match f(s) {
            Ok(v) => Ok(v),
            Err(Error::Core(e)) => Err(e),
            Err(e) => {
                failed = Some(e);
                Err(chaoz_core::Error::Position("the call failed"))
            }
        });
        match (r, failed) {
            (_, Some(e)) => Err(e),
            (r, None) => r.map_err(Error::from),
        }
    }

    fn create(&self, text: &str, outline: &[OutlineLine]) -> Result<ItemId> {
        if !self.rights.create {
            return Err(Error::Denied("the connection cannot create notes".into()));
        }
        Ok(self.lock().batch(|s| {
            let id = s.create(Position::LastIn(ItemId::ROOT), text)?;
            s.add_outline(id, None, outline)?;
            Ok(id)
        })?)
    }

    fn attachment(&self, note: ItemId, hash: &str) -> Result<Option<(Vec<u8>, String)>> {
        let s = self.lock();
        is_note(&s, note)?;
        if !s.attachments_of(note)?.iter().any(|h| h == hash) {
            return Ok(None);
        }
        let (Some(path), Some(a)) = (s.attachment_path(hash), s.attachment(hash)?) else { return Ok(None) };
        let bytes = std::fs::read(path).map_err(|e| Error::Other(e.to_string()))?;
        Ok(Some((bytes, a.mime)))
    }

    fn put_attachment(&self, note: ItemId, bytes: &[u8]) -> Result<String> {
        if !self.rights.write {
            return Err(Error::Denied("the connection cannot write".into()));
        }
        let mut s = self.lock();
        is_note(&s, note)?;
        Ok(s.put_attachment(bytes)?.hash)
    }

    /// With no server, the files of `add_file` expire here, at the next call of an agent (F101).
    fn sweep(&self) {
        if self.rights.write {
            let _ = self.lock().expire_files(now_ms());
        }
    }

    fn agent(&self) -> String {
        self.author().name
    }

    fn author_id(&self) -> Option<String> {
        Some(self.author().id)
    }

    fn hello(&self, client: &str) {
        *self.agent.lock().unwrap_or_else(|e| e.into_inner()) = client.to_string();
    }

    fn requests(&self, limit: usize) -> Result<Vec<NoteRef>> {
        let s = self.lock();
        s.open_requests(limit)?
            .into_iter()
            .map(|id| {
                let i = s.get(id)?;
                Ok(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: None, memory: s.is_memory(id)?, game: s.is_game(id)? })
            })
            .collect()
    }

    fn versions(&self, note: ItemId) -> Result<Vec<VersionInfo>> {
        let s = self.lock();
        is_note(&s, note)?;
        Ok(s.versions(note)?)
    }
}
