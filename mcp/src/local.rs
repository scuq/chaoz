//! The backend of one store on this device, for `chaoz mcp` (F037). The scope is each note of
//! the store that is not in the trash. It needs no server and no account.

use crate::{Backend, Error, Hit, NoteRef, Result, Rights, StoreFn, title};
use chaoz_core::{ItemId, NoteFilter, Position, Search, SearchOptions, Store, VersionInfo};
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct LocalBackend {
    store: Arc<Mutex<Store>>,
    rights: Rights,
}

impl LocalBackend {
    pub fn new(store: Arc<Mutex<Store>>, rights: Rights) -> Self {
        LocalBackend { store, rights }
    }

    fn lock(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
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
        s.notes(&filter, limit)?
            .into_iter()
            .map(|id| {
                let i = s.get(id)?;
                Ok(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: None })
            })
            .collect()
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<Hit>> {
        let s = self.lock();
        let hits = s.search(query, SearchOptions { limit, ..SearchOptions::default() })?;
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
        let mut s = self.lock();
        is_note(&s, note)?;
        crate::in_batch(&mut s, f)
    }

    fn create(&self, text: &str) -> Result<ItemId> {
        if !self.rights.create {
            return Err(Error::Denied("the connection cannot create notes".into()));
        }
        Ok(self.lock().create(Position::LastIn(ItemId::ROOT), text)?)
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

    fn requests(&self, limit: usize) -> Result<Vec<NoteRef>> {
        let s = self.lock();
        s.open_requests(limit)?
            .into_iter()
            .map(|id| {
                let i = s.get(id)?;
                Ok(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: None })
            })
            .collect()
    }

    fn versions(&self, note: ItemId) -> Result<Vec<VersionInfo>> {
        let s = self.lock();
        is_note(&s, note)?;
        Ok(s.versions(note)?)
    }
}
