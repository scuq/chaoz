//! The steps of a sync that need no network: what a device sends, what an answer of the server
//! means, and how the changes of the server go into the store.
//!
//! The app and the command-line tool put these steps around blocking requests (`Client`). The
//! web client puts the same steps around the requests of a browser, which do not block (F054).
//! So both sync by the same rules.

use crate::{Error, Fetched, Result, SharedList, Usage};
use chaoz_core::{Batch, ItemId, PeerState, PersonalBatch, Source, Store};
use serde::Deserialize;
use std::str::FromStr;
use std::sync::{Mutex, MutexGuard};

/// The largest answer of the server that a client reads: a batch of one note or a list.
pub const MAX_ANSWER: u64 = 256 * 1024 * 1024;
/// The bytes of one part of an attachment in one request.
pub const PART: u64 = 4 * 1024 * 1024;
/// A sync gets an attachment of this size or less at once. A larger one waits until the user
/// opens its note.
pub const FETCH_AT_ONCE: u64 = 16 * 1024 * 1024;
/// The refusals for a full storage: of the account, or of the server.
const FULL: [&str; 2] = ["limit_store", "limit_server"];
/// HTTP 507 Insufficient Storage.
pub const STATUS_FULL: u16 = 507;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The reason of a refusal, as the server gives it.
#[derive(Deserialize, Default)]
struct Refusal {
    #[serde(default)]
    error: String,
    #[serde(default)]
    reason: String,
}

/// The part of an answer of the server with the storage of the account.
#[derive(Deserialize, Default)]
pub(crate) struct WithStorage {
    #[serde(default)]
    pub storage: Option<Usage>,
}

/// The error for an answer of the server that is no success.
pub fn server_error(status: u16, body: &[u8]) -> Error {
    let r: Refusal = serde_json::from_slice(body).unwrap_or_default();
    let message = if r.reason.is_empty() { String::from_utf8_lossy(&body[..body.len().min(200)]).to_string() } else { r.reason };
    Error::Server { status, message }
}

/// The name of the peer of a note that a different user shares: the version of the store of
/// its owner.
pub fn shared_peer(origin: &str, note: ItemId) -> String {
    format!("{origin} shared {note}")
}

/// What a push sends: the notes with changes of this device after the last push.
pub struct PushPlan {
    /// The version of the store now. After a push with nothing that waits, it is the new mark.
    pub version: u64,
    /// The version of the store at the last push.
    pub sent: u64,
    pub notes: Vec<ItemId>,
}

pub fn push_plan(store: &Mutex<Store>, origin: &str) -> Result<PushPlan> {
    let s = lock(store);
    let peer = s.peer(origin)?;
    Ok(PushPlan { version: s.version()?, sent: peer.sent, notes: s.changed_notes(peer.sent, Source::Own)? })
}

/// The batch of one note for `POST /v1/sync/notes/NOTE`, or None with no change.
pub fn push_batch(store: &Mutex<Store>, note: ItemId, sent: u64) -> Result<Option<Vec<u8>>> {
    let batch = lock(store).export_note(note, sent, Source::Own)?;
    Ok((!batch.is_empty()).then(|| batch.encode()))
}

/// What the answer of the server to the batch of a note means.
pub enum Pushed {
    /// The server took the batch. The client sends the attachments of the note next.
    Sent(Option<Usage>),
    /// The user cannot write the note. The client gets `/v1/sync/notes/NOTE/snapshot` and
    /// calls `take_back`.
    NoRight,
    /// The change waits for the next sync, for the reason. `full`: the storage is full.
    Waiting { full: bool, reason: String },
}

pub fn pushed(status: u16, body: &[u8]) -> Result<Pushed> {
    match status {
        200 => Ok(Pushed::Sent(serde_json::from_slice::<WithStorage>(body).ok().and_then(|w| w.storage))),
        STATUS_FULL | 400..=499 => {
            let r: Refusal = serde_json::from_slice(body).unwrap_or_default();
            if matches!(r.error.as_str(), "no_right" | "foreign_item" | "owner_only") {
                Ok(Pushed::NoRight)
            } else {
                Ok(Pushed::Waiting { full: FULL.contains(&r.error.as_str()), reason: if r.reason.is_empty() { format!("answer {status}") } else { r.reason } })
            }
        }
        _ => Err(server_error(status, body)),
    }
}

/// The server refused the changes of a note for a missing right: the store takes them back and
/// marks the note read-only. `snapshot` is the answer 200 of the snapshot of the note, or None.
pub fn take_back(store: &Mutex<Store>, note: ItemId, sent: u64, snapshot: Option<&[u8]>) -> Result<()> {
    let server = match snapshot {
        Some(bytes) => Batch::decode(bytes, MAX_ANSWER as usize)?,
        None => Batch { note, since: 0, version: 0, moves: vec![], states: vec![], texts: vec![] },
    };
    let mut s = lock(store);
    s.take_back(note, sent, &server)?;
    s.set_read_only(note, true)?;
    Ok(())
}

/// The personal data for `POST /v1/sync/personal`, or None with no change.
pub fn personal_batch(store: &Mutex<Store>, sent: u64) -> Result<Option<Vec<u8>>> {
    let personal = lock(store).export_personal(sent, Source::Own)?;
    Ok((!personal.ops.is_empty()).then(|| personal.encode()))
}

/// The answer to the personal data: None if the server took it, or why it waits.
pub fn personal_pushed(status: u16, body: &[u8]) -> Result<Option<String>> {
    match status {
        200 => Ok(None),
        400..=499 => {
            let r: Refusal = serde_json::from_slice(body).unwrap_or_default();
            Ok(Some(format!("personal data: {}", if r.reason.is_empty() { format!("answer {status}") } else { r.reason })))
        }
        _ => Err(server_error(status, body)),
    }
}

/// The end of a push with nothing that waits: the next push sends the changes after `version`.
pub fn push_done(store: &Mutex<Store>, origin: &str, version: u64) -> Result<()> {
    let mut s = lock(store);
    let now = s.peer(origin)?;
    s.set_peer(origin, PeerState { sent: version, ..now })?;
    Ok(())
}

/// The version of the server that this device has: for `since` of the requests of a fetch.
pub fn got(store: &Mutex<Store>, origin: &str) -> Result<u64> {
    Ok(lock(store).peer(origin)?.got)
}

/// The answer of `GET /v1/sync/notes?since=`: the notes with changes.
#[derive(Deserialize)]
pub struct Changed {
    pub version: u64,
    pub notes: Vec<String>,
    #[serde(default)]
    pub storage: Option<Usage>,
}

pub fn changed(bytes: &[u8]) -> Result<Changed> {
    serde_json::from_slice(bytes).map_err(|e| Error::Server { status: 200, message: format!("a wrong list of notes: {e}") })
}

/// The answer of `GET /v1/sync/shared`.
pub fn shared_list(bytes: &[u8]) -> Result<SharedList> {
    serde_json::from_slice(bytes).map_err(|e| Error::Server { status: 200, message: format!("a wrong list of shared notes: {e}") })
}

impl Fetched {
    /// A fetch that starts with the list of the changed notes.
    pub fn start(list: &Changed) -> Fetched {
        Fetched { version: list.version, usage: list.storage, ..Fetched::default() }
    }

    /// The answer of `GET /v1/sync/notes/NOTE?since=` for a note of the list.
    pub fn add_note(&mut self, bytes: &[u8]) -> Result<()> {
        self.batches.push(Batch::decode(bytes, MAX_ANSWER as usize)?);
        Ok(())
    }

    /// The answer of `GET /v1/sync/personal?since=`.
    pub fn set_personal(&mut self, bytes: &[u8]) -> Result<()> {
        self.personal = Some(PersonalBatch::decode(bytes, MAX_ANSWER as usize)?);
        Ok(())
    }

    /// The notes that other users share and that have changes for this device: each with the
    /// version for `since` of its request.
    pub fn shared_wanted(store: &Mutex<Store>, origin: &str, list: &SharedList) -> Result<Vec<(ItemId, u64)>> {
        let mut out = Vec::new();
        for n in &list.with_me {
            let note = ItemId::from_str(&n.note).map_err(|_| Error::Server { status: 200, message: "a wrong note id".into() })?;
            let since = lock(store).peer(&shared_peer(origin, note))?.got;
            if n.version > since || since == 0 {
                out.push((note, since));
            }
        }
        Ok(out)
    }

    /// The answer of `GET /v1/sync/notes/NOTE?since=` for a note of `shared_wanted`.
    pub fn add_shared(&mut self, bytes: &[u8]) -> Result<()> {
        self.shared_batches.push(Batch::decode(bytes, MAX_ANSWER as usize)?);
        Ok(())
    }

    pub fn set_shared(&mut self, list: SharedList) {
        self.shared = Some(list);
    }
}

/// Merges the changes of a fetch into the store. Gives the notes that changed.
pub fn apply(store: &Mutex<Store>, origin: &str, fetched: Fetched) -> Result<Vec<ItemId>> {
    let mut s = lock(store);
    let mut changed = Vec::new();
    for batch in &fetched.batches {
        let r = s.import_batch(batch)?;
        if r.moves.received + r.states + r.texts > 0 {
            changed.push(batch.note);
        }
    }
    if let Some(p) = &fetched.personal {
        for note in s.import_personal(p).map(|n| if n > 0 { p.ops.iter().map(|o| o.note).collect() } else { Vec::new() })? {
            if !changed.contains(&note) {
                changed.push(note);
            }
        }
    }
    for batch in &fetched.shared_batches {
        let r = s.import_batch(batch)?;
        if r.moves.received + r.states + r.texts > 0 && !changed.contains(&batch.note) {
            changed.push(batch.note);
        }
        let peer = shared_peer(origin, batch.note);
        let now = s.peer(&peer)?;
        s.set_peer(&peer, PeerState { got: batch.version.max(now.got), ..now })?;
    }
    if let Some(list) = &fetched.shared {
        for note in apply_shares(&mut s, origin, list)? {
            if !changed.contains(&note) {
                changed.push(note);
            }
        }
    }
    let now = s.peer(origin)?;
    s.set_peer(origin, PeerState { got: fetched.version.max(now.got), ..now })?;
    Ok(changed)
}

/// Writes the share marks of the list. A note with the role read is read-only, a note with
/// the role write is not. A note whose share ended stays on the device as a read-only copy
/// (ADR-029). Gives the notes whose mark changed.
fn apply_shares(s: &mut Store, origin: &str, list: &SharedList) -> Result<Vec<ItemId>> {
    let mut changed = Vec::new();
    let mut now = std::collections::HashSet::new();
    let mut set = |s: &mut Store, note: ItemId, mark: chaoz_core::ShareMark| -> Result<()> {
        now.insert(note);
        // The role decides, also after a refusal that took back a move of a member.
        let read_only = mark.role == chaoz_core::ShareRole::Read;
        let was = s.is_read_only(note)?;
        if mark.role != chaoz_core::ShareRole::Owner && was != read_only {
            s.set_read_only(note, read_only)?;
        }
        if s.share_mark(note)?.as_ref() != Some(&mark) || (mark.role != chaoz_core::ShareRole::Owner && was != read_only) {
            s.set_share_mark(note, Some(&mark))?;
            changed.push(note);
        }
        Ok(())
    };
    for n in &list.with_me {
        let Ok(note) = ItemId::from_str(&n.note) else { continue };
        let role = if n.role == "write" { chaoz_core::ShareRole::Write } else { chaoz_core::ShareRole::Read };
        set(s, note, chaoz_core::ShareMark { owner: n.owner.clone(), role, members: 0 })?;
    }
    for n in &list.by_me {
        let Ok(note) = ItemId::from_str(&n.note) else { continue };
        set(s, note, chaoz_core::ShareMark { owner: String::new(), role: chaoz_core::ShareRole::Owner, members: n.members })?;
    }
    for (note, mark) in s.share_marks()? {
        if now.contains(&note) {
            continue;
        }
        if mark.role != chaoz_core::ShareRole::Owner {
            s.set_read_only(note, true)?;
            s.remove_peer(&shared_peer(origin, note))?;
        }
        s.set_share_mark(note, None)?;
        changed.push(note);
    }
    Ok(changed)
}

/// The attachments of a note that this device has and did not send to the server yet.
pub fn attachments_to_send(store: &Mutex<Store>, origin: &str, note: ItemId) -> Result<Vec<String>> {
    let s = lock(store);
    let mut out = Vec::new();
    for hash in s.attachments_of(note)? {
        // An attachment of a different device that this device did not get yet has no bytes.
        if !s.attachment_sent(origin, &hash)? && s.attachment(&hash)?.is_some() {
            out.push(hash);
        }
    }
    Ok(out)
}

/// The server has the attachment: the device does not send it again.
pub fn attachment_sent(store: &Mutex<Store>, origin: &str, hash: &str) -> Result<()> {
    Ok(lock(store).mark_attachment_sent(origin, hash)?)
}

/// The attachments of the notes that this device does not have: the note and the hash. Without
/// `captures`, the images of an inbox note of nyx24 are not in the list: they are large and
/// temporary, and come only when the user asks for them (F127).
pub fn attachments_wanted(store: &Mutex<Store>, notes: &[ItemId], captures: bool) -> Result<Vec<(ItemId, String)>> {
    let s = lock(store);
    let mut out = Vec::new();
    for &note in notes {
        if !captures && s.is_inbox(note)? {
            continue;
        }
        for hash in s.attachments_of(note)? {
            if s.attachment(&hash)?.is_none() {
                out.push((note, hash));
            }
        }
    }
    Ok(out)
}

/// Keeps an attachment that came from the server. Bytes with a different hash give an error.
pub fn attachment_got(store: &Mutex<Store>, origin: &str, hash: &str, bytes: &[u8]) -> Result<()> {
    let mut s = lock(store);
    s.put_attachment_checked(hash, bytes)?;
    Ok(s.mark_attachment_sent(origin, hash)?)
}

/// The device signs out: the store forgets the server. With `remove_notes` it loses each note.
pub fn signed_out(store: &Mutex<Store>, origin: &str, remove_notes: bool) -> Result<()> {
    let mut s = lock(store);
    s.forget_peer(origin)?;
    if remove_notes {
        s.clear_notes()?;
    }
    Ok(())
}
