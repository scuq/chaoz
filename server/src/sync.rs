//! The sync of notes (F038, ADR-031): one encrypted store of the core for each user, the
//! directory of the notes in the central database, and the routes that take and give batches.
//!
//! - The store of a user is the file `users/<user id>.db` in the data directory. SQLCipher
//!   encrypts it with a key from the master key and the user id (HKDF).
//! - The server keeps a limited number of stores open. A mutex of each store makes each write to
//!   one store go through one owner. A store of one user never waits for a store of a different user.
//! - The directory gives the owner of each note and its members (F033). A user can write a note
//!   that the user owns, a note with the role write, or a new note, which the first batch gives
//!   to the user. The batches of a note go to the store of its owner.
//! - The server checks a batch before the merge and refuses it as a whole, with a reason.
//! - The storage of an account has a limit, and the storage of all accounts together has one
//!   (F042). The answers of the sync give the use and the limit of the account.
//! - After a merge, the live channel tells the other connections of the user which note changed.

use crate::accounts::User;
use crate::app::{AppState, ClientAddr};
use crate::keys::{KEY_LEN, MasterKey};
use crate::oauth::bearer;
use crate::store::{Store, now_ms, set_key};
use crate::{Error, Result};
use axum::body::Body;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use chaoz_core::{Batch, ImportReport, ItemId, MAX_AHEAD_MS, PersonalBatch, Source, Stamp, wall_ms};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::broadcast;

/// The directory of the stores of the users, in the data directory.
pub const USERS_DIR: &str = "users";
/// The content type of a batch in the binary form of the core.
pub const BATCH_TYPE: &str = "application/vnd.chaoz.batch";
/// The messages of the live channel that a slow connection can miss before it must ask again.
const HUB_SIZE: usize = 1024;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS notes (
    id BLOB PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_ms INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS notes_owner ON notes (owner);
";

// ---------- the directory of the notes ----------

impl Store {
    /// The id of the user who owns the note, or None for a note that no batch brought.
    pub fn note_owner(&self, note: ItemId) -> Result<Option<String>> {
        Ok(self.db().query_row("SELECT owner FROM notes WHERE id = ?1", [note], |r| r.get(0)).optional()?)
    }

    /// The number of notes that the user owns.
    pub fn note_count(&self, user_id: &str) -> Result<u64> {
        Ok(self.db().query_row("SELECT count(*) FROM notes WHERE owner = ?1", [user_id], |r| r.get::<_, i64>(0))? as u64)
    }

    /// Makes the user the owner of each note that has no owner. False if a different user owns
    /// one of them: then nothing changes.
    pub(crate) fn claim_notes(&self, user_id: &str, notes: &[ItemId]) -> Result<bool> {
        let mut db = self.db();
        let tx = db.transaction()?;
        for n in notes {
            tx.execute("INSERT OR IGNORE INTO notes (id, owner, created_ms) VALUES (?1, ?2, ?3)", params![n, user_id, now_ms()])?;
            let owner: String = tx.query_row("SELECT owner FROM notes WHERE id = ?1", [n], |r| r.get(0))?;
            if owner != user_id {
                return Ok(false);
            }
        }
        tx.commit()?;
        Ok(true)
    }

    /// Deletes an account with its sign-in data, its connections, and its entries in the directory
    /// of the notes. Gives the id of the account, or None if no account has the name. The store
    /// file of the account stays: `delete_store_files` removes it.
    pub fn delete_user(&self, name: &str) -> Result<Option<String>> {
        let db = self.db();
        let id: Option<String> = db.query_row("SELECT id FROM users WHERE name = ?1", [name], |r| r.get(0)).optional()?;
        drop(db);
        if let Some(id) = &id {
            self.delete_attachments(id)?;
            self.delete_shares_of_owner(id)?;
        }
        let db = self.db();
        if let Some(id) = &id {
            db.execute("DELETE FROM users WHERE id = ?1", [id])?;
            db.execute("DELETE FROM auth_codes WHERE user_id = ?1", [id])?;
            db.execute("DELETE FROM invites WHERE user_id = ?1", [id])?;
        }
        Ok(id)
    }

    /// True if the connection is not revoked and its account is not locked.
    pub fn grant_live(&self, grant_id: &str) -> Result<bool> {
        Ok(self
            .db()
            .query_row(
                "SELECT count(*) FROM grants g JOIN users u ON u.id = g.user_id WHERE g.id = ?1 AND g.revoked_ms IS NULL AND u.locked = 0",
                [grant_id],
                |r| r.get::<_, i64>(0),
            )?
            > 0)
    }
}

// ---------- the stores of the users ----------

/// The store of one user, with the mutex that makes one owner of each write.
pub type UserStore = Arc<Mutex<chaoz_core::Store>>;

/// The open stores of the users.
pub struct UserStores {
    dir: PathBuf,
    master: MasterKey,
    max_open: usize,
    open: Mutex<Open>,
}

#[derive(Default)]
struct Open {
    tick: u64,
    stores: HashMap<String, (UserStore, u64)>,
}

/// The path of the store of a user. The id of a user is a UUID: no id makes a path outside
/// the directory.
pub fn store_path(data_dir: &Path, user_id: &str) -> Result<PathBuf> {
    let id = uuid::Uuid::parse_str(user_id).map_err(|_| Error::Store(format!("an account id is not a UUID: {user_id:?}")))?;
    Ok(data_dir.join(USERS_DIR).join(format!("{}.db", id.hyphenated())))
}

/// The key of the store of a user.
pub fn store_key(master: &MasterKey, user_id: &str) -> [u8; KEY_LEN] {
    master.derive(&format!("user store {user_id}"))
}

/// The store file and its write-ahead log.
fn store_files(path: &Path) -> [PathBuf; 3] {
    let with = |suffix: &str| PathBuf::from(format!("{}{suffix}", path.display()));
    [path.to_path_buf(), with("-wal"), with("-shm")]
}

/// Locks a store. A request that failed while it held the lock leaves the store usable: each
/// write of the core is one transaction.
pub fn lock(store: &UserStore) -> MutexGuard<'_, chaoz_core::Store> {
    store.lock().unwrap_or_else(|e| e.into_inner())
}

impl UserStores {
    pub fn new(data_dir: &Path, master: &MasterKey, max_open: usize) -> Result<Self> {
        std::fs::create_dir_all(data_dir.join(USERS_DIR))?;
        Ok(Self { dir: data_dir.to_path_buf(), master: master.clone(), max_open: max_open.max(1), open: Mutex::default() })
    }

    /// The store of a user, opened on the first use. If more stores than the limit are open, the
    /// store that was not used for the longest time closes, if no request uses it.
    pub fn get(&self, user_id: &str) -> Result<UserStore> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        open.tick += 1;
        let tick = open.tick;
        if let Some((store, used)) = open.stores.get_mut(user_id) {
            *used = tick;
            return Ok(store.clone());
        }
        let opts = chaoz_core::Options { key: Some(store_key(&self.master, user_id)), no_checkpoint_thread: true, ..Default::default() };
        let store: UserStore = Arc::new(Mutex::new(chaoz_core::Store::open_with(store_path(&self.dir, user_id)?, opts)?));
        open.stores.insert(user_id.to_string(), (store.clone(), tick));
        while open.stores.len() > self.max_open {
            // A store that a request holds stays open: a second store object for the same file
            // would have a cache of the text that does not see the writes of the first.
            let idle = open.stores.iter().filter(|(_, (s, _))| Arc::strong_count(s) == 1).min_by_key(|(_, (_, used))| *used).map(|(id, _)| id.clone());
            match idle {
                Some(id) => open.stores.remove(&id),
                None => break,
            };
        }
        Ok(store)
    }

    /// The number of open stores.
    pub fn open_count(&self) -> usize {
        self.open.lock().unwrap_or_else(|e| e.into_inner()).stores.len()
    }

    /// The bytes of the store of a user on the disk, with its write-ahead log.
    pub fn size(&self, user_id: &str) -> Result<u64> {
        Ok(store_files(&store_path(&self.dir, user_id)?).iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum())
    }

    /// The bytes of the stores of all users on the disk.
    pub fn total_size(&self) -> Result<u64> {
        let mut total = 0;
        for entry in std::fs::read_dir(self.dir.join(USERS_DIR))? {
            if let Ok(m) = entry?.metadata()
                && m.is_file()
            {
                total += m.len();
            }
        }
        Ok(total)
    }

    /// Closes the store of a user and removes its files.
    pub fn delete(&self, user_id: &str) -> Result<()> {
        self.open.lock().unwrap_or_else(|e| e.into_inner()).stores.remove(user_id);
        delete_store_files(&self.dir, user_id)
    }
}

/// Removes the store files of a user. The server must not have the store open.
pub fn delete_store_files(data_dir: &Path, user_id: &str) -> Result<()> {
    for f in store_files(&store_path(data_dir, user_id)?) {
        match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

/// The ids of the users with a store file.
pub fn stored_users(data_dir: &Path) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    let dir = data_dir.join(USERS_DIR);
    if !dir.exists() {
        return Ok(ids);
    }
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().to_string();
        if let Some(id) = name.strip_suffix(".db").filter(|id| uuid::Uuid::parse_str(id).is_ok()) {
            ids.push(id.to_string());
        }
    }
    ids.sort();
    Ok(ids)
}

fn open_raw(path: &Path, key: &[u8; KEY_LEN]) -> Result<Connection> {
    let db = Connection::open(path)?;
    set_key(&db, "key", key)?;
    db.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| Error::Store(format!("cannot open {}: wrong key, or a damaged file", path.display())))?;
    Ok(db)
}

fn rekey_one(path: &Path, old: &[u8; KEY_LEN], new: &[u8; KEY_LEN]) -> Result<()> {
    let db = open_raw(path, old)?;
    // SQLCipher writes each page again: one file, with no write-ahead log, for the time.
    db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode = DELETE;")?;
    set_key(&db, "rekey", new)?;
    db.execute_batch("PRAGMA journal_mode = WAL;")?;
    Ok(())
}

/// Encrypts the store of each user with a key from a new master key. If one store fails, the
/// stores that have the new key get the old key again. The server must not run.
pub fn rekey_all(data_dir: &Path, old: &MasterKey, new: &MasterKey) -> Result<usize> {
    let users = stored_users(data_dir)?;
    for (i, id) in users.iter().enumerate() {
        let path = store_path(data_dir, id)?;
        if let Err(e) = rekey_one(&path, &store_key(old, id), &store_key(new, id)) {
            for done in &users[..i] {
                rekey_one(&store_path(data_dir, done)?, &store_key(new, done), &store_key(old, done))?;
            }
            return Err(e);
        }
    }
    Ok(users.len())
}

/// Writes a consistent copy of the store of each user to `dest/users`. Each copy has the key of
/// its store.
pub fn backup_all(data_dir: &Path, dest: &Path, master: &MasterKey) -> Result<usize> {
    std::fs::create_dir_all(dest.join(USERS_DIR))?;
    let users = stored_users(data_dir)?;
    for id in &users {
        let db = open_raw(&store_path(data_dir, id)?, &store_key(master, id))?;
        let target = store_path(dest, id)?;
        db.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;
    }
    Ok(users.len())
}

// ---------- the live channel ----------

/// A change that the live channel tells the other connections of the user.
#[derive(Clone, Debug)]
pub struct Changed {
    pub user_id: String,
    /// The connection that sent the change. It gets no message.
    pub grant_id: String,
    /// The note that changed, or None for the personal data.
    pub note: Option<ItemId>,
    /// The version of the store of the user after the change.
    pub version: u64,
    /// The name of the AI agent that made the change, or None for a device.
    pub by: Option<String>,
}

impl Changed {
    /// The message of the live channel.
    pub fn message(&self) -> serde_json::Value {
        match self.note {
            Some(n) => match &self.by {
                Some(by) => json!({ "type": "note", "note": n.to_string(), "version": self.version, "by": by }),
                None => json!({ "type": "note", "note": n.to_string(), "version": self.version }),
            },
            None => json!({ "type": "personal", "version": self.version }),
        }
    }
}

/// The channel of the changes to the connections of the live channel.
pub fn hub() -> broadcast::Sender<Changed> {
    broadcast::channel(HUB_SIZE).0
}

// ---------- the storage limits (F042) ----------

/// The storage of an account: the store of its notes and its attachments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// The bytes that the account uses.
    pub used: u64,
    /// The limit of the account in bytes.
    pub limit: u64,
    /// The bytes that the account can add now: less than `limit - used` if the server is
    /// near its total limit.
    pub room: u64,
}

impl Usage {
    pub fn json(&self) -> serde_json::Value {
        json!({ "used": self.used, "limit": self.limit, "room": self.room })
    }
}

/// The bytes of the notes and attachments of all accounts.
pub fn total_used(state: &AppState) -> Result<u64> {
    Ok(state.stores.total_size()? + state.store.all_attachment_bytes()?)
}

/// The storage limit of an account: the value of the administrator, else the default.
pub fn limit_of(state: &AppState, user_id: &str) -> Result<u64> {
    Ok(state.store.store_limit(user_id)?.unwrap_or(state.config.limits.store_bytes))
}

/// The storage of an account and the room that it has.
pub fn usage(state: &AppState, user_id: &str) -> Result<Usage> {
    let used = state.stores.size(user_id)? + state.store.attachment_bytes(user_id)?;
    let limit = limit_of(state, user_id)?;
    let mut room = limit.saturating_sub(used);
    let total = state.config.limits.total_bytes;
    if total > 0 {
        room = room.min(total.saturating_sub(total_used(state)?));
    }
    Ok(Usage { used, limit, room })
}

/// Refuses a change that adds `bytes` to the storage of the owner, if it passes the limit of
/// the owner or the total limit of the server.
pub fn check_room(state: &AppState, owner: &str, bytes: u64) -> std::result::Result<(), Refusal> {
    let used = state.stores.size(owner)? + state.store.attachment_bytes(owner)?;
    let limit = limit_of(state, owner)?;
    if used + bytes > limit {
        let text = crate::admin::size_text;
        return Err(refuse(
            StatusCode::INSUFFICIENT_STORAGE,
            "limit_store",
            format!("The storage of the account on the server is full: {} of {}. The changes stay on the device until there is room.", text(used), text(limit)),
        ));
    }
    let total = state.config.limits.total_bytes;
    if total > 0 && total_used(state)? + bytes > total {
        return Err(refuse(StatusCode::INSUFFICIENT_STORAGE, "limit_server", "The server is full. The changes stay on the device until there is room."));
    }
    Ok(())
}

// ---------- the routes ----------

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/sync/notes", get(changed_notes))
        .route("/v1/sync/notes/{id}", get(download).post(upload))
        .route("/v1/sync/notes/{id}/snapshot", get(snapshot))
        .route("/v1/sync/personal", get(personal_down).post(personal_up))
}

/// Why the server refused a request, as the client shows it.
#[derive(Debug)]
pub struct Refusal {
    pub status: StatusCode,
    pub code: &'static str,
    pub reason: String,
}

pub(crate) fn refuse(status: StatusCode, code: &'static str, reason: impl Into<String>) -> Refusal {
    Refusal { status, code, reason: reason.into() }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.code, "reason": self.reason }))).into_response()
    }
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        eprintln!("chaoz-server: sync: {e}");
        refuse(StatusCode::INTERNAL_SERVER_ERROR, "server", "the server cannot do this now")
    }
}

impl From<chaoz_core::Error> for Refusal {
    fn from(e: chaoz_core::Error) -> Self {
        use chaoz_core::Error as E;
        match e {
            E::ClockAhead { .. } => refuse(StatusCode::UNPROCESSABLE_ENTITY, "clock", e.to_string()),
            E::Wire(_) => refuse(StatusCode::BAD_REQUEST, "damaged", e.to_string()),
            E::TooLarge { .. } => refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large", e.to_string()),
            E::NotFound(_) | E::Cycle(_) | E::Fixed(_) | E::Position(_) | E::Text(_) | E::ReadOnly(_) | E::Request(_) => {
                refuse(StatusCode::BAD_REQUEST, "invalid", e.to_string())
            }
            E::Db(_) | E::Key(_) => Error::from(e).into(),
        }
    }
}

#[derive(Deserialize)]
struct Since {
    #[serde(default)]
    since: u64,
}

pub(crate) fn parse_note(id: &str) -> std::result::Result<ItemId, Refusal> {
    ItemId::from_str(id).ok().filter(|n| !n.is_fixed()).ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no_note", "no such note"))
}

/// Runs the work of a request on a thread for blocking work: the core and SQLite block.
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> std::result::Result<T, Refusal> + Send + 'static) -> std::result::Result<T, Refusal> {
    tokio::task::spawn_blocking(f).await.map_err(|e| Refusal::from(Error::Store(format!("a sync task failed: {e}"))))?
}

fn batch_response(bytes: Vec<u8>) -> Response {
    let mut res = bytes.into_response();
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(BATCH_TYPE));
    res
}

/// True if the user can read the note of the owner: the owner and each member (F033).
pub fn can_read(state: &AppState, user_id: &str, note: ItemId, owner: &str) -> std::result::Result<bool, Refusal> {
    Ok(owner == user_id || state.store.share_role(note, user_id)?.is_some())
}

/// True if the user can write the note of the owner: the owner and each member with the role write.
pub fn can_write(state: &AppState, user_id: &str, note: ItemId, owner: &str) -> std::result::Result<bool, Refusal> {
    Ok(owner == user_id || state.store.share_role(note, user_id)? == Some(crate::share::Role::Write))
}

/// The owner of a note that the user can read. A note that the user cannot read answers as a
/// note that does not exist, so that an id tells nothing.
pub(crate) fn readable(state: &AppState, user: &User, note: ItemId) -> std::result::Result<String, Refusal> {
    match state.store.note_owner(note)? {
        Some(owner) if can_read(state, &user.id, note, &owner)? => Ok(owner),
        _ => Err(refuse(StatusCode::NOT_FOUND, "no_note", "no such note")),
    }
}

/// The notes of the user that changed after a version of the store of the user.
async fn changed_notes(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<Since>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let store = state.stores.get(&b.user.id)?;
        let (version, notes) = {
            let s = lock(&store);
            (s.version()?, s.changed_notes(q.since, Source::All)?)
        };
        let mut own = Vec::new();
        for n in notes {
            if state.store.note_owner(n)?.as_deref() == Some(b.user.id.as_str()) {
                own.push(n.to_string());
            }
        }
        Ok(json!({ "version": version, "notes": own, "storage": usage(&state, &b.user.id)?.json() }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

/// The changes of one note after a version, as a batch.
async fn download(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>, Query(q): Query<Since>) -> Response {
    note_batch(state, headers, id, Some(q.since)).await
}

/// One note as it is now, as a batch.
async fn snapshot(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    note_batch(state, headers, id, None).await
}

async fn note_batch(state: AppState, headers: HeaderMap, id: String, since: Option<u64>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = readable(&state, &b.user, note)?;
        let store = state.stores.get(&owner)?;
        let mut s = lock(&store);
        let batch = match since {
            Some(since) => s.export_note(note, since, Source::All)?,
            None => s.snapshot_note(note)?,
        };
        Ok(batch.encode())
    })
    .await;
    match result {
        Ok(bytes) => batch_response(bytes),
        Err(r) => r.into_response(),
    }
}

/// Reads a request body up to the limit of one batch.
async fn read_body(state: &AppState, body: Body) -> std::result::Result<Vec<u8>, Refusal> {
    let limit = state.config.limits.batch_bytes;
    axum::body::to_bytes(body, limit)
        .await
        .map(|b| b.to_vec())
        .map_err(|_| refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large", format!("a batch has at most {limit} bytes")))
}

/// Takes the batch of one note. The answer has the version of the store of the user after the
/// merge, and what the merge changed.
async fn upload(State(state): State<AppState>, Extension(client): Extension<ClientAddr>, headers: HeaderMap, UrlPath(id): UrlPath<String>, body: Body) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let bytes = read_body(&state, body).await;
    let user = b.user.clone();
    let author = crate::versions::author(&b);
    let st = state.clone();
    let path_id = id.clone();
    let result = blocking(move || {
        let note = parse_note(&path_id)?;
        let bytes = bytes?;
        let batch = Batch::decode(&bytes, st.config.limits.batch_bytes)?;
        let report = accept(&st, &user, &author, note, &batch, bytes.len() as u64)?;
        Ok((report, usage(&st, &user.id)?))
    })
    .await;
    match result {
        Ok((report, storage)) => {
            if report.moves.received + report.states + report.texts > 0
                && let Ok(note) = ItemId::from_str(&id)
            {
                let owner = state.store.note_owner(note).ok().flatten().unwrap_or_else(|| b.user.id.clone());
                crate::share::tell(&state, &owner, note, &b.grant.id, report.version, None);
            }
            Json(json!({
                "version": report.version,
                "moves": report.moves.received,
                "skipped": report.moves.skipped,
                "states": report.states,
                "texts": report.texts,
                "storage": storage.json(),
            }))
            .into_response()
        }
        Err(r) => {
            // The note id and the reason only: no content of the batch.
            let detail = format!("{} {id}: {}", r.code, r.reason);
            let _ = state.store.audit(&b.user.name, &client.0.to_string(), "batch_refused", &detail);
            r.into_response()
        }
    }
}

/// True if the wall time of the stamp is too far after the clock of the server.
fn ahead(stamp: Stamp, now_ms: u64) -> bool {
    wall_ms(stamp.ts) > now_ms + MAX_AHEAD_MS
}

/// Checks a batch of `size` bytes and merges it in the store of the user. A refusal changes
/// nothing.
pub fn accept(state: &AppState, user: &User, author: &chaoz_core::Author, note: ItemId, batch: &Batch, size: u64) -> std::result::Result<ImportReport, Refusal> {
    if batch.note != note {
        return Err(refuse(StatusCode::BAD_REQUEST, "wrong_note", "the batch is for a different note"));
    }
    let now = now_ms() as u64;
    if batch.moves.iter().map(|m| m.stamp).chain(batch.states.iter().map(|s| s.stamp)).any(|s| ahead(s, now)) {
        return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "clock", "a change is more than 60 s after the clock of the server"));
    }
    // Each note that the batch names: the user must be able to write each of them.
    let named: BTreeSet<ItemId> = std::iter::once(note).chain(batch.moves.iter().flat_map(|m| [m.from, m.to]).flatten()).collect();
    if named.iter().any(ItemId::is_fixed) {
        return Err(refuse(StatusCode::BAD_REQUEST, "invalid", "the root or the trash is not a note"));
    }
    let mut new = Vec::new();
    for n in &named {
        match state.store.note_owner(*n)? {
            Some(owner) if can_write(state, &user.id, *n, &owner)? => {}
            Some(_) => return Err(refuse(StatusCode::FORBIDDEN, "no_right", "the batch changes a note that the user cannot write")),
            None => new.push(*n),
        }
    }
    // The note goes to the store of its owner (ADR-031). A new note belongs to the sender.
    let owner = state.store.note_owner(note)?.unwrap_or_else(|| user.id.clone());
    // Only the owner moves a shared note: to the trash, or below a different item.
    if owner != user.id && batch.moves.iter().any(|m| m.item == note) {
        return Err(refuse(StatusCode::FORBIDDEN, "owner_only", "only the owner moves a shared note"));
    }
    let limits = &state.config.limits;
    if !new.is_empty() && state.store.note_count(&user.id)? + new.len() as u64 > limits.notes_per_account {
        return Err(refuse(StatusCode::FORBIDDEN, "limit_notes", format!("an account has at most {} notes", limits.notes_per_account)));
    }
    // The store grows by about the size of the batch.
    check_room(state, &owner, size)?;

    let store = state.stores.get(&owner)?;
    let mut s = lock(&store);
    // Each item that the batch changes must be in a note that the user can write now, or come
    // with a move of the batch. The sender of a move must be able to write the note that the
    // item is in on the server, also if the move names a different note.
    let moved: HashSet<ItemId> = batch.moves.iter().map(|m| m.item).collect();
    let writable = |n: ItemId| -> std::result::Result<bool, Refusal> {
        Ok(named.contains(&n)
            || match state.store.note_owner(n)? {
                Some(o) => can_write(state, &user.id, n, &o)?,
                None => false,
            })
    };
    for m in &batch.moves {
        if let Some(home) = s.home(m.item)?
            && !writable(home)?
        {
            return Err(refuse(StatusCode::FORBIDDEN, "no_right", "the batch moves an item of a note that the user cannot write"));
        }
    }
    for item in batch.states.iter().map(|o| o.item).chain(batch.texts.iter().map(|o| o.item)) {
        if moved.contains(&item) {
            continue;
        }
        match s.home(item)? {
            Some(home) if writable(home)? => {}
            _ => return Err(refuse(StatusCode::FORBIDDEN, "foreign_item", "the batch changes an item that is not in a note of the user")),
        }
    }
    if !state.store.claim_notes(&user.id, &new)? {
        return Err(refuse(StatusCode::FORBIDDEN, "no_right", "the batch changes a note that the user cannot write"));
    }
    // The history of each note of the batch (F034).
    let notes: Vec<ItemId> = named.into_iter().collect();
    crate::versions::before_merge(state, &mut s, &notes, author)?;
    // The images of the game data notes before the merge: a purge of captures on a device
    // removes their sealed bytes here (F122).
    let game = s.game_refs(&notes)?;
    let report = s.import_batch(batch)?;
    crate::versions::after_merge(state, &mut s, &notes, author)?;
    crate::attach::register_expiring(state, &owner, &s, &notes)?;
    if !game.is_empty() {
        crate::attach::drop_game_refs(state, &owner, &s, &game)?;
    }
    Ok(report)
}

/// The personal data of the user after a version.
async fn personal_down(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<Since>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let store = state.stores.get(&b.user.id)?;
        let s = lock(&store);
        Ok(s.export_personal(q.since, Source::All)?.encode())
    })
    .await;
    match result {
        Ok(bytes) => batch_response(bytes),
        Err(r) => r.into_response(),
    }
}

/// Takes the personal data of a device. Each note of it must be a note of the user that the
/// server has: a device sends the batches of its notes first.
async fn personal_up(State(state): State<AppState>, Extension(client): Extension<ClientAddr>, headers: HeaderMap, body: Body) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let bytes = read_body(&state, body).await;
    let user = b.user.clone();
    let st = state.clone();
    let result = blocking(move || {
        let batch = PersonalBatch::decode(&bytes?, st.config.limits.batch_bytes)?;
        let now = now_ms() as u64;
        if batch.ops.iter().any(|o| ahead(o.stamp, now)) {
            return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "clock", "a change is more than 60 s after the clock of the server"));
        }
        let notes: BTreeSet<ItemId> = batch.ops.iter().map(|o| o.note).collect();
        for n in notes {
            let readable = match st.store.note_owner(n)? {
                Some(owner) => can_read(&st, &user.id, n, &owner)?,
                None => false,
            };
            if !readable {
                return Err(refuse(StatusCode::FORBIDDEN, "no_note", "the personal data names a note that the server does not have for the user"));
            }
        }
        let store = st.stores.get(&user.id)?;
        let mut s = lock(&store);
        let changed = s.import_personal(&batch)?;
        Ok((changed, s.version()?))
    })
    .await;
    match result {
        Ok((changed, version)) => {
            if changed > 0 {
                let _ = state.hub.send(Changed { user_id: b.user.id.clone(), grant_id: b.grant.id.clone(), note: None, version, by: None });
            }
            Json(json!({ "version": version, "changed": changed })).into_response()
        }
        Err(r) => {
            let _ = state.store.audit(&b.user.name, &client.0.to_string(), "batch_refused", &format!("{} personal: {}", r.code, r.reason));
            r.into_response()
        }
    }
}
