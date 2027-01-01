//! Attachments of notes on the server (F032). Each attachment is a sealed blob (ADR-027) of the
//! owner of the note that refers to it (ADR-031). A client sends it in parts and gets it in
//! parts. A user gets an attachment only through a note that the user can read, and only if the
//! text of the note refers to it.

use crate::app::AppState;
use crate::oauth::bearer;
use crate::store::{Store, now_ms};
use crate::sync::{Refusal, lock};
use crate::{Error, Result};
use axum::body::Body;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chaoz_core::ItemId;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Mutex;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS attachments (
    owner TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    hash TEXT NOT NULL,
    blob TEXT NOT NULL,
    size INTEGER NOT NULL,
    created_ms INTEGER NOT NULL,
    PRIMARY KEY (owner, hash)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS expiring (
    owner TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    note TEXT NOT NULL,
    hash TEXT NOT NULL,
    expires_ms INTEGER NOT NULL,
    PRIMARY KEY (owner, note, hash)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS expiring_due ON expiring(expires_ms);
";

/// The bytes of all uploads that wait for their last part, in memory. A part never touches the
/// disk in plain text.
const MAX_PENDING: usize = 512 * 1024 * 1024;
/// The header with the size of the whole attachment.
pub const TOTAL_HEADER: &str = "x-chaoz-total";

/// The uploads that wait for more parts.
#[derive(Default)]
pub struct Uploads(Mutex<HashMap<(String, String), Vec<u8>>>);

impl Store {
    /// The blob and the size of an attachment of an owner.
    pub fn attachment(&self, owner: &str, hash: &str) -> Result<Option<(String, u64)>> {
        Ok(self
            .db()
            .query_row("SELECT blob, size FROM attachments WHERE owner = ?1 AND hash = ?2", params![owner, hash], |r| {
                Ok((r.get(0)?, r.get::<_, i64>(1)? as u64))
            })
            .optional()?)
    }

    /// The bytes of all attachments of an owner.
    pub fn attachment_bytes(&self, owner: &str) -> Result<u64> {
        Ok(self.db().query_row("SELECT coalesce(sum(size), 0) FROM attachments WHERE owner = ?1", [owner], |r| r.get::<_, i64>(0))? as u64)
    }

    /// The bytes of the attachments of all owners.
    pub fn all_attachment_bytes(&self) -> Result<u64> {
        Ok(self.db().query_row("SELECT coalesce(sum(size), 0) FROM attachments", [], |r| r.get::<_, i64>(0))? as u64)
    }

    fn add_attachment(&self, owner: &str, hash: &str, blob: &str, size: u64) -> Result<()> {
        self.db().execute(
            "INSERT OR IGNORE INTO attachments (owner, hash, blob, size, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![owner, hash, blob, size as i64, now_ms()],
        )?;
        Ok(())
    }

    /// Removes one attachment of an owner with its sealed file.
    pub fn delete_attachment(&self, owner: &str, hash: &str) -> Result<bool> {
        let Some((blob, _)) = self.attachment(owner, hash)? else { return Ok(false) };
        self.db().execute("DELETE FROM attachments WHERE owner = ?1 AND hash = ?2", params![owner, hash])?;
        self.delete_blob(&blob)?;
        Ok(true)
    }

    /// Notes when a file of a note expires (F101). The same file of the note again gets the new time.
    fn set_expiring(&self, owner: &str, note: ItemId, hash: &str, expires_ms: u64) -> Result<()> {
        self.db().execute(
            "INSERT INTO expiring (owner, note, hash, expires_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (owner, note, hash) DO UPDATE SET expires_ms = excluded.expires_ms",
            params![owner, note.to_string(), hash, expires_ms as i64],
        )?;
        Ok(())
    }

    /// The owners and notes with a file whose time passed.
    fn due_expiring(&self, now_ms: u64) -> Result<Vec<(String, String)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT DISTINCT owner, note FROM expiring WHERE expires_ms <= ?1 ORDER BY owner")?;
        Ok(q.query_map([now_ms as i64], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    fn forget_expiring(&self, owner: &str, note: &str, now_ms: u64) -> Result<()> {
        self.db().execute("DELETE FROM expiring WHERE owner = ?1 AND note = ?2 AND expires_ms <= ?3", params![owner, note, now_ms as i64])?;
        Ok(())
    }

    /// Removes the attachments of an owner with their sealed files.
    pub fn delete_attachments(&self, owner: &str) -> Result<usize> {
        let blobs: Vec<String> = {
            let db = self.db();
            let mut q = db.prepare("SELECT blob FROM attachments WHERE owner = ?1")?;
            q.query_map([owner], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        self.db().execute("DELETE FROM attachments WHERE owner = ?1", [owner])?;
        for b in &blobs {
            self.delete_blob(b)?;
        }
        Ok(blobs.len())
    }
}

/// Keeps whole bytes as an attachment of the owner, after the checks of an upload: the size and
/// the room of the account. Gives the hash. For `add_image` of an agent (F098).
pub fn keep(state: &AppState, owner: &str, bytes: &[u8]) -> std::result::Result<String, Refusal> {
    let hash: String = Sha256::digest(bytes).iter().map(|x| format!("{x:02x}")).collect();
    if state.store.attachment(owner, &hash)?.is_some() {
        return Ok(hash);
    }
    let limits = &state.config.limits;
    if bytes.len() as u64 > limits.attachment_bytes {
        return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large", format!("an attachment has at most {} bytes", limits.attachment_bytes)));
    }
    crate::sync::check_room(state, owner, bytes.len() as u64)?;
    let blob = state.store.put_blob(bytes)?;
    state.store.add_attachment(owner, &hash, &blob, bytes.len() as u64)?;
    Ok(hash)
}

/// After a change of notes of an owner: notes the time of each file that expires in an AI memory
/// note, and of each capture in a game data note (F122), so that `expire_files` finds it (F101).
/// An agent on a device writes the line, and the line comes with a sync.
pub fn register_expiring(state: &AppState, owner: &str, s: &chaoz_core::Store, notes: &[ItemId]) -> Result<()> {
    for &note in notes {
        let Ok(head) = s.get(note) else { continue };
        if !s.is_memory(note)? && !s.is_game(note)? {
            continue;
        }
        let mut refs = chaoz_core::expiring_refs(&head.text);
        for (_, _, text, _) in s.subtree(note)? {
            refs.extend(chaoz_core::expiring_refs(&text));
        }
        for (hash, at) in refs {
            state.store.set_expiring(owner, note, &hash, at)?;
        }
    }
    Ok(())
}

/// Removes the files whose time passed: their lines in the AI memory notes and the captures in
/// the game data notes, which sync to the devices as a change, and the sealed bytes when no
/// other text of the owner refers to them (F101, F122). Gives the number of files that went.
pub fn expire_files(state: &AppState, now_ms: u64) -> Result<usize> {
    let author = chaoz_core::Author { id: "server:expiry".into(), name: "chaoz".into(), agent: false };
    let mut gone = 0;
    for (owner, note) in state.store.due_expiring(now_ms)? {
        if let Ok(id) = ItemId::from_str(&note) {
            let store = state.stores.get(&owner)?;
            let (expired, version) = {
                let mut s = lock(&store);
                crate::versions::before_merge(state, &mut s, &[id], &author)?;
                let e = s.expire_files_in(&[id], now_ms)?;
                crate::versions::after_merge(state, &mut s, &e.notes, &author)?;
                (e, s.version()?)
            };
            for hash in &expired.gone {
                if state.store.delete_attachment(&owner, hash)? {
                    gone += 1;
                }
            }
            for n in &expired.notes {
                crate::share::tell(state, &owner, *n, "", version, None);
            }
        }
        state.store.forget_expiring(&owner, &note, now_ms)?;
    }
    Ok(gone)
}

/// After a merge into the notes of an owner: removes the sealed bytes of the images that the
/// game data notes referred to before and no text refers to now, as after a delete of captures
/// on a device (F122). Other notes keep their attachments until the trash is emptied.
pub fn drop_game_refs(state: &AppState, owner: &str, s: &chaoz_core::Store, before: &std::collections::BTreeSet<String>) -> Result<usize> {
    let mut gone = 0;
    for h in before {
        if !s.attachment_in_use(h)? && state.store.delete_attachment(owner, h)? {
            gone += 1;
        }
    }
    Ok(gone)
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/sync/attachments/{hash}", get(download).put(upload))
}

#[derive(Deserialize)]
struct Part {
    note: String,
    #[serde(default)]
    offset: u64,
    /// For an upload: the size of the whole attachment.
    #[serde(default)]
    total: u64,
    /// For a download: the bytes to give. 0 gives only the header with the size.
    length: Option<u64>,
}

fn refuse(status: StatusCode, code: &'static str, reason: impl Into<String>) -> Refusal {
    Refusal { status, code, reason: reason.into() }
}

fn not_found() -> Refusal {
    refuse(StatusCode::NOT_FOUND, "no_attachment", "no such attachment")
}

/// The owner of a note that the user can read, and the note. A note of a different user answers
/// as no attachment.
fn note_of(state: &AppState, user_id: &str, note: &str) -> std::result::Result<(String, ItemId), Refusal> {
    let note = ItemId::from_str(note).map_err(|_| not_found())?;
    match state.store.note_owner(note)? {
        Some(owner) if crate::sync::can_read(state, user_id, note, &owner)? => Ok((owner, note)),
        _ => Err(not_found()),
    }
}

async fn download(State(state): State<AppState>, headers: HeaderMap, UrlPath(hash): UrlPath<String>, Query(q): Query<Part>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = tokio::task::spawn_blocking(move || -> std::result::Result<(u64, Vec<u8>), Refusal> {
        let (owner, note) = note_of(&state, &b.user.id, &q.note)?;
        let (blob, size) = state.store.attachment(&owner, &hash)?.ok_or_else(not_found)?;
        // The note must refer to the attachment: an id of a note gives no other attachment.
        let store = state.stores.get(&owner)?;
        if !lock(&store).attachments_of(note).map_err(Error::from)?.contains(&hash) {
            return Err(not_found());
        }
        let length = q.length.unwrap_or(state.config.limits.part_bytes as u64).min(state.config.limits.part_bytes as u64);
        if length == 0 {
            return Ok((size, Vec::new()));
        }
        let bytes = state.store.get_blob(&blob)?.ok_or_else(not_found)?;
        let start = (q.offset as usize).min(bytes.len());
        let end = (start + length as usize).min(bytes.len());
        Ok((size, bytes[start..end].to_vec()))
    })
    .await
    .unwrap_or_else(|e| Err(Error::Store(e.to_string()).into()));
    match result {
        Ok((size, bytes)) => {
            let mut res = bytes.into_response();
            res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
            res.headers_mut().insert(TOTAL_HEADER, HeaderValue::from(size));
            res
        }
        Err(r) => r.into_response(),
    }
}

/// Takes one part of an attachment. The first part starts at offset 0, each next part at the
/// end of the part before it. After the last part the server checks the hash and seals the bytes.
async fn upload(State(state): State<AppState>, headers: HeaderMap, UrlPath(hash): UrlPath<String>, Query(q): Query<Part>, body: Body) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let limit = state.config.limits.part_bytes;
    let part = match axum::body::to_bytes(body, limit).await {
        Ok(p) => p,
        Err(_) => return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large", format!("a part has at most {limit} bytes")).into_response(),
    };
    let result = tokio::task::spawn_blocking(move || -> std::result::Result<u64, Refusal> {
        if !chaoz_core::valid_attachment_hash(&hash) {
            return Err(refuse(StatusCode::BAD_REQUEST, "damaged", "not the hash of an attachment"));
        }
        let note = ItemId::from_str(&q.note).map_err(|_| not_found())?;
        let owner = state.store.note_owner(note)?.ok_or_else(not_found)?;
        if !crate::sync::can_write(&state, &b.user.id, note, &owner)? {
            return Err(refuse(StatusCode::FORBIDDEN, "no_right", "the user cannot write the note of the attachment"));
        }
        if state.store.attachment(&owner, &hash)?.is_some() {
            return Ok(q.total);
        }
        let limits = &state.config.limits;
        if q.total > limits.attachment_bytes {
            return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large", format!("an attachment has at most {} bytes", limits.attachment_bytes)));
        }
        crate::sync::check_room(&state, &owner, q.total)?;
        let key = (owner.clone(), hash.clone());
        let done = {
            let mut uploads = state.uploads.0.lock().unwrap_or_else(|e| e.into_inner());
            let pending: usize = uploads.values().map(Vec::len).sum();
            let have = uploads.get(&key).map_or(0, Vec::len) as u64;
            if q.offset != have {
                return Err(refuse(StatusCode::CONFLICT, "offset", format!("the next part starts at {have}")));
            }
            if pending + part.len() > MAX_PENDING {
                return Err(refuse(StatusCode::SERVICE_UNAVAILABLE, "busy", "the server has too many uploads now"));
            }
            let buf = uploads.entry(key.clone()).or_default();
            buf.extend_from_slice(&part);
            if buf.len() as u64 > q.total {
                uploads.remove(&key);
                return Err(refuse(StatusCode::BAD_REQUEST, "damaged", "the parts are larger than the total"));
            }
            if buf.len() as u64 == q.total { uploads.remove(&key) } else { None }
        };
        let Some(bytes) = done else { return Ok(q.offset + part.len() as u64) };
        let got: String = Sha256::digest(&bytes).iter().map(|x| format!("{x:02x}")).collect();
        if got != hash {
            return Err(refuse(StatusCode::BAD_REQUEST, "damaged", "the bytes do not have the hash"));
        }
        let blob = state.store.put_blob(&bytes)?;
        state.store.add_attachment(&owner, &hash, &blob, bytes.len() as u64)?;
        Ok(q.total)
    })
    .await
    .unwrap_or_else(|e| Err(Error::Store(e.to_string()).into()));
    match result {
        Ok(have) => Json(json!({ "have": have })).into_response(),
        Err(r) => r.into_response(),
    }
}
