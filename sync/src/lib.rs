//! The sync client of chaoz (F031): the side of the app and the command-line tool.
//!
//! - `begin_login` registers the device as an OAuth client of the server and gives the address
//!   of the consent page. The caller opens it in the browser. `Login::finish` gets the code on a
//!   loopback address and changes it into tokens (ADR-028).
//! - A `Client` sends the changes of this device as batches of one note, gets the changes of
//!   the server, and keeps the versions of both directions in the store (ADR-029, ADR-031).
//! - A sync has three steps, so that an app does the network work off its main thread and the
//!   short merge on it: `push`, `fetch`, and `apply`. `sync` does all three.
//! - A note that a different user shares (F033) comes from the store of its owner, with a
//!   version of that store for each note. The role read makes the note read-only. A note whose
//!   share ended stays as a read-only copy. `leave` drops the copy.
//! - The history of a note is on the server: `versions`, `version`, and `save_version`. A
//!   restore is a change of the store (`Store::restore_note`) that the next push sends.
//! - If the server refuses a batch because the user cannot write the note, the client takes the
//!   changes back and marks the note read-only.
//! - If the storage of the account or of the server is full (F042), the changes stay on the
//!   device and go at a later sync. The answers of the server give the use and the limit of
//!   the account: `Report::usage`.

mod login;
pub mod vault;

pub use login::{Login, begin_login};
pub use vault::{Account, FileVault, MemoryVault, Vault};

use chaoz_core::{Batch, ItemId, NoteContent, PeerState, PersonalBatch, Source, Store};
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The largest answer of the server that the client reads: a batch of one note or a list.
const MAX_ANSWER: u64 = 256 * 1024 * 1024;
/// The bytes of one part of an attachment in one request.
const PART: u64 = 4 * 1024 * 1024;
/// A sync gets an attachment of this size or less at once. A larger one waits until the user
/// opens its note (`fetch_attachment`).
pub const FETCH_AT_ONCE: u64 = 16 * 1024 * 1024;
/// The client gets a new access token this long before the old one ends.
const TOKEN_MARGIN: Duration = Duration::from_secs(30);

/// An error of the sync.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The server is not reachable, or the connection broke. Try again later.
    #[error("no connection to the server: {0}")]
    Net(String),
    /// The server gave an error. Try again later.
    #[error("the server answered {status}: {message}")]
    Server { status: u16, message: String },
    /// The sign-in is not valid any more. Sign in again.
    #[error("sign in again: {0}")]
    SignIn(String),
    #[error("{0}")]
    Core(#[from] chaoz_core::Error),
    #[error("the keychain: {0}")]
    Vault(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Net(e.to_string())
    }
}

/// One version of a note on the server (F034).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Version {
    pub seq: u64,
    pub at_ms: u64,
    /// The user and the device, or the agent, that made the changes of the version.
    pub author: String,
    pub agent: bool,
    /// What changed after the version before.
    pub summary: String,
}

/// The certificates that the client trusts, other than the roots of the system.
#[derive(Clone, Debug, Default)]
pub struct Tls {
    /// Certificates in PEM form: for a server with a private certificate authority, and for tests.
    pub root_pem: Option<String>,
}

pub(crate) fn agent(tls: &Tls, timeout: Option<Duration>) -> Result<ureq::Agent> {
    use ureq::tls::{Certificate, RootCerts, TlsConfig};
    let mut t = TlsConfig::builder();
    if let Some(pem) = &tls.root_pem {
        let certs: Vec<Certificate<'static>> = ureq::tls::parse_pem(pem.as_bytes())
            .filter_map(|item| match item {
                Ok(ureq::tls::PemItem::Certificate(c)) => Some(c),
                _ => None,
            })
            .collect();
        if certs.is_empty() {
            return Err(Error::Net("the trusted certificate file has no certificate".into()));
        }
        t = t.root_certs(RootCerts::Specific(Arc::new(certs)));
    }
    let config = ureq::Agent::config_builder()
        .tls_config(t.build())
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(timeout)
        .user_agent(concat!("chaoz/", env!("CARGO_PKG_VERSION")))
        .build();
    Ok(config.into())
}

/// The origin of a server address: `https://host[:port]`. A name with no scheme gets HTTPS.
pub fn origin(server: &str) -> Result<String> {
    let text = server.trim();
    let text = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let u = url::Url::parse(&text).map_err(|e| Error::Net(format!("{server:?} is not a server address: {e}")))?;
    if u.scheme() != "https" || u.host_str().is_none() {
        return Err(Error::Net(format!("{server:?}: the server must have an HTTPS address")));
    }
    Ok(u.origin().ascii_serialization())
}

#[derive(Deserialize)]
pub(crate) struct TokenAnswer {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

/// The reason of a refusal, as the server gives it.
#[derive(Deserialize, Default)]
struct Refusal {
    #[serde(default)]
    error: String,
    #[serde(default)]
    reason: String,
}

/// The refusals for a full storage: of the account, or of the server.
const FULL: [&str; 2] = ["limit_store", "limit_server"];
/// HTTP 507 Insufficient Storage.
const STATUS_FULL: u16 = 507;

/// The storage of the account on the server (F042).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Usage {
    /// The bytes that the notes and attachments of the account use.
    pub used: u64,
    /// The limit of the account in bytes.
    pub limit: u64,
    /// The bytes that the account can add now. Less than `limit - used` if the server is
    /// nearly full.
    pub room: u64,
}

impl Usage {
    /// True if the room is less than a tenth of the limit: the client warns the user.
    pub fn near(&self) -> bool {
        self.room.saturating_mul(10) < self.limit
    }
}

/// The part of an answer of the server with the storage of the account.
#[derive(Deserialize, Default)]
struct WithStorage {
    #[serde(default)]
    storage: Option<Usage>,
}

/// What one sync did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The batches that the server took.
    pub sent: usize,
    /// The notes that got a change from the server.
    pub changed: Vec<ItemId>,
    /// The notes that the server refused: the client took their changes back and shows them read-only.
    pub refused: Vec<ItemId>,
    /// Why some changes wait: the server refused them for a reason that can go away, for
    /// example a limit. The client sends them again at the next sync.
    pub waiting: Vec<String>,
    /// The attachments that the device sent.
    pub attachments_sent: usize,
    /// The attachments that the device got.
    pub attachments_got: usize,
    /// Large attachments of changed notes that the device does not have yet: the note and the hash.
    pub attachments_missing: Vec<(ItemId, String)>,
    /// True if the storage of the account or of the server is full: changes wait in `waiting`.
    pub full: bool,
    /// The storage of the account after the sync, if the server gave it.
    pub usage: Option<Usage>,
}

/// The changes that `fetch` got from the server, for `apply`.
#[derive(Debug, Default)]
pub struct Fetched {
    version: u64,
    /// The storage of the account, if the server gave it.
    pub usage: Option<Usage>,
    batches: Vec<Batch>,
    personal: Option<PersonalBatch>,
    /// The notes that other users share with the user, and the notes of the user with members.
    shared: Option<SharedList>,
    /// The batches of the notes that other users share, each from the store of its owner.
    shared_batches: Vec<Batch>,
}

impl Fetched {
    pub fn is_empty(&self) -> bool {
        self.batches.iter().all(Batch::is_empty)
            && self.shared_batches.iter().all(Batch::is_empty)
            && self.personal.as_ref().is_none_or(|p| p.ops.is_empty())
    }
}

/// A note that a different user shares with the user, as the server lists it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct SharedWithMe {
    pub note: String,
    /// The name of the owner.
    pub owner: String,
    /// `read` or `write`.
    pub role: String,
    /// The version of the store of the owner.
    pub version: u64,
}

/// A note of the user with members.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct SharedByMe {
    pub note: String,
    pub members: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct SharedList {
    pub with_me: Vec<SharedWithMe>,
    pub by_me: Vec<SharedByMe>,
}

/// One member of a note.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub role: String,
}

/// The owner and the members of a note, and the role of the user.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ShareInfo {
    pub owner: String,
    /// `owner`, `read`, or `write`.
    pub role: String,
    pub members: Vec<Member>,
}

/// A message of the live channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A note of the user changed on a different device.
    Note(ItemId),
    /// The personal data of the user changed.
    Personal,
    /// The channel missed messages: get all changes.
    Resync,
}

struct Session {
    account: Account,
    access: Option<(String, Instant)>,
}

/// The connection of one device to one server.
pub struct Client {
    origin: String,
    session: Mutex<Session>,
    vault: Arc<dyn Vault>,
    tls: Tls,
    agent: ureq::Agent,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Client {
    /// A client with an account from a sign-in or from the vault.
    pub fn new(account: Account, vault: Arc<dyn Vault>, tls: Tls) -> Result<Self> {
        let agent = agent(&tls, Some(Duration::from_secs(120)))?;
        Ok(Client { origin: origin(&account.server)?, session: Mutex::new(Session { account, access: None }), vault, tls, agent })
    }

    /// The client of the account in the vault, or None with no sign-in.
    pub fn restore(vault: Arc<dyn Vault>, tls: Tls) -> Result<Option<Self>> {
        match vault.load()? {
            Some(account) => Ok(Some(Self::new(account, vault, tls)?)),
            None => Ok(None),
        }
    }

    /// The origin of the server.
    pub fn server(&self) -> &str {
        &self.origin
    }

    /// The name of the account on the server.
    pub fn user(&self) -> String {
        lock(&self.session).account.user.clone()
    }

    /// A valid access token. A refresh gives a new refresh token, which goes to the vault at once:
    /// the server revokes the connection when an old refresh token comes again.
    fn token(&self) -> Result<String> {
        let mut s = lock(&self.session);
        if let Some((token, until)) = &s.access
            && Instant::now() + TOKEN_MARGIN < *until
        {
            return Ok(token.clone());
        }
        let form = [("grant_type", "refresh_token"), ("refresh_token", s.account.refresh.as_str()), ("client_id", s.account.client_id.as_str())];
        let mut res = self.agent.post(format!("{}/oauth/token", self.origin)).send_form(form)?;
        match res.status().as_u16() {
            200 => {}
            400 | 401 => return Err(Error::SignIn("the server does not know this device any more".into())),
            status => return Err(Error::Server { status, message: "no new token".into() }),
        }
        let t: TokenAnswer = res.body_mut().read_json()?;
        s.account.refresh = t.refresh_token;
        self.vault.save(&s.account)?;
        s.access = Some((t.access_token.clone(), Instant::now() + Duration::from_secs(t.expires_in)));
        Ok(t.access_token)
    }

    /// One request with the access token. An answer 401 gets one new token and one more try.
    fn call(&self, post: Option<&[u8]>, path: &str) -> Result<(u16, Vec<u8>)> {
        for again in [true, false] {
            let auth = format!("Bearer {}", self.token()?);
            let url = format!("{}{path}", self.origin);
            let mut res = match post {
                Some(body) => self.agent.post(url).header("authorization", &auth).content_type("application/vnd.chaoz.batch").send(body)?,
                None => self.agent.get(url).header("authorization", &auth).call()?,
            };
            let status = res.status().as_u16();
            if status == 401 && again {
                lock(&self.session).access = None;
                continue;
            }
            if status == 401 {
                return Err(Error::SignIn("the server refused the token".into()));
            }
            let body = res.body_mut().with_config().limit(MAX_ANSWER).read_to_vec()?;
            return Ok((status, body));
        }
        unreachable!("the loop returns")
    }

    fn get_ok(&self, path: &str) -> Result<Vec<u8>> {
        match self.call(None, path)? {
            (200, body) => Ok(body),
            (status, body) => Err(server_error(status, &body)),
        }
    }

    /// Sends the changes of this device after the last sync. A batch that the server refuses
    /// for a missing right goes back: the store takes its changes back and marks the note
    /// read-only. A batch that the server refuses for an other reason waits for the next sync.
    pub fn push(&self, store: &Mutex<Store>) -> Result<Report> {
        let mut report = Report::default();
        let (version, peer, notes) = {
            let s = lock(store);
            let peer = s.peer(&self.origin)?;
            (s.version()?, peer, s.changed_notes(peer.sent, Source::Own)?)
        };
        for note in notes {
            let batch = lock(store).export_note(note, peer.sent, Source::Own)?;
            if batch.is_empty() {
                continue;
            }
            let (status, body) = self.call(Some(&batch.encode()), &format!("/v1/sync/notes/{note}"))?;
            match status {
                200 => {
                    report.sent += 1;
                    if let Ok(WithStorage { storage: Some(u) }) = serde_json::from_slice(&body) {
                        report.usage = Some(u);
                    }
                    if let Err(w) = self.send_attachments(store, note).map(|n| report.attachments_sent += n) {
                        match w {
                            Error::Server { status: STATUS_FULL, message } => {
                                report.full = true;
                                report.waiting.push(format!("{note}: {message}"));
                            }
                            e => return Err(e),
                        }
                    }
                }
                STATUS_FULL | 400..=499 => {
                    let r: Refusal = serde_json::from_slice(&body).unwrap_or_default();
                    if matches!(r.error.as_str(), "no_right" | "foreign_item" | "owner_only") {
                        let server = match self.call(None, &format!("/v1/sync/notes/{note}/snapshot"))? {
                            (200, bytes) => Batch::decode(&bytes, MAX_ANSWER as usize)?,
                            _ => Batch { note, since: 0, version: 0, moves: vec![], states: vec![], texts: vec![] },
                        };
                        let mut s = lock(store);
                        s.take_back(note, peer.sent, &server)?;
                        s.set_read_only(note, true)?;
                        report.refused.push(note);
                    } else {
                        report.full |= FULL.contains(&r.error.as_str());
                        report.waiting.push(format!("{note}: {}", if r.reason.is_empty() { format!("answer {status}") } else { r.reason }));
                    }
                }
                _ => return Err(server_error(status, &body)),
            }
        }
        let personal = lock(store).export_personal(peer.sent, Source::Own)?;
        if !personal.ops.is_empty() {
            match self.call(Some(&personal.encode()), "/v1/sync/personal")? {
                (200, _) => {}
                (status @ 400..=499, body) => {
                    let r: Refusal = serde_json::from_slice(&body).unwrap_or_default();
                    report.waiting.push(format!("personal data: {}", if r.reason.is_empty() { format!("answer {status}") } else { r.reason }));
                }
                (status, body) => return Err(server_error(status, &body)),
            }
        }
        if report.waiting.is_empty() {
            let mut s = lock(store);
            let now = s.peer(&self.origin)?;
            s.set_peer(&self.origin, PeerState { sent: version, ..now })?;
        }
        Ok(report)
    }

    /// Gets the changes of the server after the last sync. It does not change the store.
    pub fn fetch(&self, store: &Mutex<Store>) -> Result<Fetched> {
        let got = lock(store).peer(&self.origin)?.got;
        #[derive(Deserialize)]
        struct Changed {
            version: u64,
            notes: Vec<String>,
            #[serde(default)]
            storage: Option<Usage>,
        }
        let list: Changed = serde_json::from_slice(&self.get_ok(&format!("/v1/sync/notes?since={got}"))?)
            .map_err(|e| Error::Server { status: 200, message: format!("a wrong list of notes: {e}") })?;
        let mut fetched = Fetched { version: list.version, usage: list.storage, ..Fetched::default() };
        for note in list.notes {
            let bytes = self.get_ok(&format!("/v1/sync/notes/{note}?since={got}"))?;
            fetched.batches.push(Batch::decode(&bytes, MAX_ANSWER as usize)?);
        }
        let bytes = self.get_ok(&format!("/v1/sync/personal?since={got}"))?;
        fetched.personal = Some(PersonalBatch::decode(&bytes, MAX_ANSWER as usize)?);
        // The notes that other users share: each has a version of the store of its owner.
        let shared: SharedList = serde_json::from_slice(&self.get_ok("/v1/sync/shared")?)
            .map_err(|e| Error::Server { status: 200, message: format!("a wrong list of shared notes: {e}") })?;
        for n in &shared.with_me {
            let note = ItemId::from_str(&n.note).map_err(|_| Error::Server { status: 200, message: "a wrong note id".into() })?;
            let since = lock(store).peer(&self.shared_peer(note))?.got;
            if n.version > since || since == 0 {
                let bytes = self.get_ok(&format!("/v1/sync/notes/{note}?since={since}"))?;
                fetched.shared_batches.push(Batch::decode(&bytes, MAX_ANSWER as usize)?);
            }
        }
        fetched.shared = Some(shared);
        Ok(fetched)
    }

    /// The name of the peer of a note that a different user shares: the version of the store of
    /// its owner.
    fn shared_peer(&self, note: ItemId) -> String {
        format!("{} shared {note}", self.origin)
    }

    /// The owner, the role of the user, and the members of a note (F033).
    pub fn share_info(&self, note: ItemId) -> Result<ShareInfo> {
        serde_json::from_slice(&self.get_ok(&format!("/v1/shares/{note}"))?).map_err(|e| Error::Server { status: 200, message: e.to_string() })
    }

    /// Shares a note of the user with a user, or changes the role: `read` or `write`.
    pub fn share(&self, note: ItemId, user: &str, role: &str) -> Result<()> {
        self.json_call("PUT", &format!("/v1/shares/{note}/members/{user}"), Some(serde_json::json!({ "role": role }))).map(|_| ())
    }

    /// Removes a member from a note of the user.
    pub fn unshare(&self, note: ItemId, user: &str) -> Result<()> {
        self.json_call("DELETE", &format!("/v1/shares/{note}/members/{user}"), None).map(|_| ())
    }

    /// The MCP endpoints of the user (F035), as the server gives them: `id`, `name`, `url`,
    /// `scope`, `tag`, `notes`, `shared`, `write`, `create`, `ends_ms`, `enabled`, `has_token`.
    pub fn endpoints(&self) -> Result<Vec<serde_json::Value>> {
        let v = self.json_call("GET", "/v1/endpoints", None)?;
        Ok(v["endpoints"].as_array().cloned().unwrap_or_default())
    }

    /// Makes an endpoint. The fields are those of `endpoints`. Gives the new endpoint.
    pub fn create_endpoint(&self, spec: serde_json::Value) -> Result<serde_json::Value> {
        self.json_call("POST", "/v1/endpoints", Some(spec))
    }

    /// Changes fields of an endpoint, for example `{"enabled": false}`.
    pub fn update_endpoint(&self, id: &str, change: serde_json::Value) -> Result<serde_json::Value> {
        self.json_call("PATCH", &format!("/v1/endpoints/{id}"), Some(change))
    }

    pub fn delete_endpoint(&self, id: &str) -> Result<()> {
        self.json_call("DELETE", &format!("/v1/endpoints/{id}"), None).map(|_| ())
    }

    /// A new long token of an endpoint, for an agent with no OAuth. It shows only here.
    pub fn endpoint_token(&self, id: &str) -> Result<String> {
        let v = self.json_call("POST", &format!("/v1/endpoints/{id}/token"), Some(serde_json::json!({})))?;
        v["token"].as_str().map(String::from).ok_or_else(|| Error::Server { status: 200, message: "no token in the answer".into() })
    }

    /// The calls of an endpoint, the newest first: `at_ms`, `tool`, `note`.
    pub fn endpoint_log(&self, id: &str) -> Result<Vec<serde_json::Value>> {
        let v = self.json_call("GET", &format!("/v1/endpoints/{id}/log"), None)?;
        Ok(v["calls"].as_array().cloned().unwrap_or_default())
    }

    /// Leaves a note that a different user shares: the server removes the user from the members,
    /// and this store drops its copy of the note.
    pub fn leave(&self, store: &Mutex<Store>, note: ItemId) -> Result<()> {
        let me = self.user();
        self.json_call("DELETE", &format!("/v1/shares/{note}/members/{me}"), None)?;
        let mut s = lock(store);
        s.drop_note(note)?;
        s.remove_peer(&self.shared_peer(note))?;
        Ok(())
    }

    /// A request with a JSON body or none, for the routes of the shares and the endpoints.
    /// Gives the JSON of the answer.
    fn json_call(&self, method: &str, path: &str, body: Option<serde_json::Value>) -> Result<serde_json::Value> {
        let body = body.map(|b| b.to_string());
        for again in [true, false] {
            let auth = format!("Bearer {}", self.token()?);
            let url = format!("{}{path}", self.origin);
            let send = |b: &str| b.as_bytes().to_vec();
            let mut res = match (method, &body) {
                ("PUT", Some(b)) => self.agent.put(url).header("authorization", &auth).content_type("application/json").send(send(b))?,
                ("POST", Some(b)) => self.agent.post(url).header("authorization", &auth).content_type("application/json").send(send(b))?,
                ("PATCH", Some(b)) => self.agent.patch(url).header("authorization", &auth).content_type("application/json").send(send(b))?,
                ("GET", _) => self.agent.get(url).header("authorization", &auth).call()?,
                _ => self.agent.delete(url).header("authorization", &auth).call()?,
            };
            let status = res.status().as_u16();
            if status == 401 && again {
                lock(&self.session).access = None;
                continue;
            }
            let answer = res.body_mut().with_config().limit(MAX_ANSWER).read_to_vec()?;
            return match status {
                200 => Ok(serde_json::from_slice(&answer).unwrap_or(serde_json::Value::Null)),
                401 => Err(Error::SignIn("the server refused the token".into())),
                _ => Err(server_error(status, &answer)),
            };
        }
        unreachable!("the loop returns")
    }

    /// Merges the changes of `fetch` into the store. Gives the notes that changed.
    pub fn apply(&self, store: &Mutex<Store>, fetched: Fetched) -> Result<Vec<ItemId>> {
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
            let peer = self.shared_peer(batch.note);
            let now = s.peer(&peer)?;
            s.set_peer(&peer, PeerState { got: batch.version.max(now.got), ..now })?;
        }
        if let Some(list) = &fetched.shared {
            for note in self.apply_shares(&mut s, list)? {
                if !changed.contains(&note) {
                    changed.push(note);
                }
            }
        }
        let now = s.peer(&self.origin)?;
        s.set_peer(&self.origin, PeerState { got: fetched.version.max(now.got), ..now })?;
        Ok(changed)
    }

    /// Writes the share marks of the list. A note with the role read is read-only, a note with
    /// the role write is not. A note whose share ended stays on the device as a read-only copy
    /// (ADR-029). Gives the notes whose mark changed.
    fn apply_shares(&self, s: &mut Store, list: &SharedList) -> Result<Vec<ItemId>> {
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
                s.remove_peer(&self.shared_peer(note))?;
            }
            s.set_share_mark(note, None)?;
            changed.push(note);
        }
        Ok(changed)
    }

    /// Sends the changes of this device and gets the changes of the server, with the
    /// attachments of the changed notes up to `FETCH_AT_ONCE`.
    pub fn sync(&self, store: &Mutex<Store>) -> Result<Report> {
        let mut report = self.push(store)?;
        let fetched = self.fetch(store)?;
        report.usage = fetched.usage.or(report.usage);
        report.changed = self.apply(store, fetched)?;
        let (got, missing) = self.get_attachments(store, &report.changed)?;
        report.attachments_got = got;
        report.attachments_missing = missing;
        Ok(report)
    }

    /// The storage of the account on the server.
    pub fn usage(&self) -> Result<Usage> {
        let account: WithStorage = serde_json::from_slice(&self.get_ok("/v1/account")?).map_err(|e| Error::Server { status: 200, message: format!("a wrong answer of the account: {e}") })?;
        account.storage.ok_or_else(|| Error::Server { status: 200, message: "the server gives no storage of the account".into() })
    }

    /// Sends the attachments of a note that the server does not have. Gives their number. If
    /// the storage is full, the error is `Error::Server` with status 507.
    pub fn send_attachments(&self, store: &Mutex<Store>, note: ItemId) -> Result<usize> {
        let hashes = lock(store).attachments_of(note)?;
        let mut sent = 0;
        for hash in hashes {
            let path = {
                let s = lock(store);
                if s.attachment_sent(&self.origin, &hash)? {
                    continue;
                }
                s.attachment_path(&hash)
            };
            // An attachment of a different device that this device did not get yet.
            let Some(path) = path else { continue };
            let (status, _, _) = self.attachment_call(None, &format!("/v1/sync/attachments/{hash}?note={note}&length=0"))?;
            if status == 404 {
                let bytes = std::fs::read(&path)?;
                let total = bytes.len() as u64;
                let mut offset = 0u64;
                loop {
                    let end = (offset + PART).min(total);
                    let path = format!("/v1/sync/attachments/{hash}?note={note}&offset={offset}&total={total}");
                    match self.attachment_call(Some(&bytes[offset as usize..end as usize]), &path)? {
                        (200, _, _) => {}
                        (status, _, body) => return Err(server_error(status, &body)),
                    }
                    offset = end;
                    if offset >= total {
                        break;
                    }
                }
                sent += 1;
            } else if status != 200 {
                continue;
            }
            lock(store).mark_attachment_sent(&self.origin, &hash)?;
        }
        Ok(sent)
    }

    /// Gets the attachments of the notes that the device does not have, up to `FETCH_AT_ONCE`
    /// each. Gives the number that it got, and the larger ones that wait.
    pub fn get_attachments(&self, store: &Mutex<Store>, notes: &[ItemId]) -> Result<(usize, Vec<(ItemId, String)>)> {
        let mut got = 0;
        let mut missing = Vec::new();
        for &note in notes {
            let hashes = lock(store).attachments_of(note)?;
            for hash in hashes {
                if lock(store).attachment_path(&hash).is_some() {
                    continue;
                }
                match self.fetch_attachment_limited(store, note, &hash, FETCH_AT_ONCE)? {
                    Some(true) => got += 1,
                    Some(false) => missing.push((note, hash)),
                    None => {}
                }
            }
        }
        Ok((got, missing))
    }

    /// The versions of a note on the server, the newest first (F034).
    pub fn versions(&self, note: ItemId) -> Result<Vec<Version>> {
        #[derive(Deserialize)]
        struct List {
            versions: Vec<Version>,
        }
        let body = self.get_ok(&format!("/v1/sync/notes/{note}/versions"))?;
        let list: List = serde_json::from_slice(&body).map_err(|e| Error::Server { status: 200, message: e.to_string() })?;
        Ok(list.versions)
    }

    /// The content of one version of a note, for a view, a comparison, or a restore.
    pub fn version(&self, note: ItemId, seq: u64) -> Result<NoteContent> {
        let body = self.get_ok(&format!("/v1/sync/notes/{note}/versions/{seq}"))?;
        Ok(NoteContent::decode(&body, MAX_ANSWER as usize)?)
    }

    /// Save Version: the note as the server has it now becomes a version. Send the changes of
    /// the device first. Gives the number of the new version, or None if the note did not change
    /// after the last version.
    pub fn save_version(&self, note: ItemId) -> Result<Option<u64>> {
        #[derive(Deserialize)]
        struct Saved {
            seq: Option<u64>,
            new: bool,
        }
        match self.call(Some(&[]), &format!("/v1/sync/notes/{note}/versions"))? {
            (200, body) => {
                let s: Saved = serde_json::from_slice(&body).map_err(|e| Error::Server { status: 200, message: e.to_string() })?;
                Ok(s.seq.filter(|_| s.new))
            }
            (status, body) => Err(server_error(status, &body)),
        }
    }

    /// Gets one attachment of a note, of any size: for a large attachment when the user opens
    /// its note. False if the server does not have it.
    pub fn fetch_attachment(&self, store: &Mutex<Store>, note: ItemId, hash: &str) -> Result<bool> {
        Ok(self.fetch_attachment_limited(store, note, hash, u64::MAX)? == Some(true))
    }

    /// Some(true) after the download, Some(false) for an attachment over the limit, None if the
    /// server does not have it.
    fn fetch_attachment_limited(&self, store: &Mutex<Store>, note: ItemId, hash: &str, limit: u64) -> Result<Option<bool>> {
        let (status, total, _) = self.attachment_call(None, &format!("/v1/sync/attachments/{hash}?note={note}&length=0"))?;
        if status != 200 {
            return Ok(None);
        }
        if total > limit {
            return Ok(Some(false));
        }
        let mut bytes = Vec::with_capacity(total as usize);
        while (bytes.len() as u64) < total {
            let path = format!("/v1/sync/attachments/{hash}?note={note}&offset={}&length={PART}", bytes.len());
            match self.attachment_call(None, &path)? {
                (200, _, part) if !part.is_empty() => bytes.extend_from_slice(&part),
                (status, _, body) => return Err(server_error(status, &body)),
            }
        }
        lock(store).put_attachment_checked(hash, &bytes)?;
        lock(store).mark_attachment_sent(&self.origin, hash)?;
        Ok(Some(true))
    }

    /// A request for an attachment: the status, the size of the whole attachment, and the body.
    fn attachment_call(&self, put: Option<&[u8]>, path: &str) -> Result<(u16, u64, Vec<u8>)> {
        for again in [true, false] {
            let auth = format!("Bearer {}", self.token()?);
            let url = format!("{}{path}", self.origin);
            let mut res = match put {
                Some(body) => self.agent.put(url).header("authorization", &auth).content_type("application/octet-stream").send(body)?,
                None => self.agent.get(url).header("authorization", &auth).call()?,
            };
            let status = res.status().as_u16();
            if status == 401 && again {
                lock(&self.session).access = None;
                continue;
            }
            if status == 401 {
                return Err(Error::SignIn("the server refused the token".into()));
            }
            let total = res.headers().get("x-chaoz-total").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
            let body = res.body_mut().with_config().limit(MAX_ANSWER).read_to_vec()?;
            return Ok((status, total, body));
        }
        unreachable!("the loop returns")
    }

    /// Listens to the live channel until `stop` is true, the time is over, or the connection
    /// ends. Calls `on` for each change of a different device. The server sends a sign of life at
    /// each heartbeat, so the client sees `stop` and the end of the time at least that often.
    pub fn listen(&self, stop: &AtomicBool, until: Duration, mut on: impl FnMut(Event)) -> Result<()> {
        let end = Instant::now() + until;
        let agent = agent(&self.tls, None)?;
        let mut res = agent.get(format!("{}/v1/live/events", self.origin)).header("authorization", format!("Bearer {}", self.token()?)).call()?;
        if res.status().as_u16() != 200 {
            let status = res.status().as_u16();
            let body = res.body_mut().with_config().limit(64 * 1024).read_to_vec().unwrap_or_default();
            return Err(server_error(status, &body));
        }
        let reader = BufReader::new(res.body_mut().with_config().limit(u64::MAX).reader());
        let mut event = String::new();
        for line in reader.lines() {
            let line = line.map_err(|e| Error::Net(e.to_string()))?;
            if stop.load(Ordering::Relaxed) || Instant::now() > end {
                return Ok(());
            }
            if let Some(name) = line.strip_prefix("event:") {
                event = name.trim().to_string();
            } else if let Some(data) = line.strip_prefix("data:").filter(|_| event == "change") {
                let v: serde_json::Value = serde_json::from_str(data.trim()).unwrap_or_default();
                match v["type"].as_str() {
                    Some("note") => {
                        if let Some(n) = v["note"].as_str().and_then(|n| ItemId::from_str(n).ok()) {
                            on(Event::Note(n));
                        }
                    }
                    Some("personal") => on(Event::Personal),
                    Some("resync") => on(Event::Resync),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Ends the connection on the server and removes the account from the vault. With
    /// `remove_notes`, the store loses each note. Else the notes stay, and a sign-in to a
    /// server later sends them there.
    pub fn sign_out(&self, store: &Mutex<Store>, remove_notes: bool) -> Result<()> {
        let account = lock(&self.session).account.clone();
        // The server can be unreachable: the device forgets the connection all the same.
        let _ = self
            .agent
            .post(format!("{}/oauth/revoke", self.origin))
            .send_form([("token", account.refresh.as_str()), ("client_id", account.client_id.as_str())]);
        self.vault.delete()?;
        let mut s = lock(store);
        s.forget_peer(&self.origin)?;
        if remove_notes {
            s.clear_notes()?;
        }
        Ok(())
    }
}

fn server_error(status: u16, body: &[u8]) -> Error {
    let r: Refusal = serde_json::from_slice(body).unwrap_or_default();
    let message = if r.reason.is_empty() { String::from_utf8_lossy(&body[..body.len().min(200)]).to_string() } else { r.reason };
    Error::Server { status, message }
}

/// Random text for a PKCE verifier and a state.
pub(crate) fn random_text() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
    Ok(data_encoding::BASE64URL_NOPAD.encode(&b))
}

/// Stops a `listen` from a different thread.
pub fn stop_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}
