//! MCP endpoints of the server for AI agents (F035, ADR-030).
//!
//! - A user makes endpoints in the app. An endpoint has a random id, a name, a scope (all notes,
//!   the notes with one tag, or selected notes, each with or without the notes that other users
//!   share), rights (read always, write, create), an end date or none, and a switch.
//! - The agent sends MCP messages to `POST /mcp/<id>` with a token: an OAuth token with the scope
//!   `mcp:<id>` (F030), or the one long token of the endpoint for an agent with no OAuth.
//! - The tools are in the crate chaoz-mcp. The backend of this module holds each call to the
//!   scope and the rights, works on the store of the owner of each note (ADR-031), and makes each
//!   change one change set with a version before and after it, with the endpoint as the author.
//! - The audit log gets one entry for each call: the endpoint, the tool, and the note.
//! - A search reads at most `SEARCH_STORES` stores of other owners and stops after `SEARCH_TIME`.

use crate::connections::{Kind, Seen};
use crate::accounts::{User, digest, token};
use crate::app::{AppState, ClientAddr};
use crate::oauth::{SCOPE_ACCOUNT, bearer};
use crate::store::{Store, now_ms};
use crate::sync::{Refusal, blocking, can_write, lock, refuse};
use crate::Result;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use chaoz_core::{Author, ItemId, NoteFilter, Search, SearchOptions, VersionInfo};
use chaoz_mcp::{Backend, Hit, NoteRef, Rights, StoreFn};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::str::FromStr;
use std::time::{Duration, Instant};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS endpoints (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    scope TEXT NOT NULL,
    scope_value TEXT NOT NULL,
    shared INTEGER NOT NULL,
    can_write INTEGER NOT NULL,
    can_create INTEGER NOT NULL,
    ends_ms INTEGER,
    enabled INTEGER NOT NULL,
    token_hash TEXT UNIQUE,
    created_ms INTEGER NOT NULL,
    mark_tag TEXT,
    preset TEXT) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS endpoints_owner ON endpoints (owner);
";

/// Changes of the table above for a database of an older version.
pub fn migrate(db: &rusqlite::Connection) -> Result<()> {
    let has: bool = db.query_row("SELECT count(*) FROM pragma_table_info('endpoints') WHERE name = 'mark_tag'", [], |r| r.get::<_, i64>(0))? > 0;
    if !has {
        db.execute_batch("ALTER TABLE endpoints ADD COLUMN mark_tag TEXT;")?;
    }
    let has: bool = db.query_row("SELECT count(*) FROM pragma_table_info('endpoints') WHERE name = 'preset'", [], |r| r.get::<_, i64>(0))? > 0;
    if !has {
        db.execute_batch("ALTER TABLE endpoints ADD COLUMN preset TEXT;")?;
    }
    Ok(())
}

/// The stores of other owners that one search reads at most.
pub const SEARCH_STORES: usize = 16;
/// The longest time of one search over the stores of other owners.
pub const SEARCH_TIME: Duration = Duration::from_secs(2);
/// The largest MCP message, in bytes.
// The captures of one call of add_captures (F122) are 24 MB in Base64 and their meta.
const MAX_MESSAGE: usize = 34 * 1024 * 1024;

/// The notes of an endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    /// The notes with this tag or a tag below it.
    Tag(String),
    Notes(Vec<ItemId>),
}

/// One MCP endpoint of a user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub scope: Scope,
    /// The notes that other users share with the owner are in the scope too.
    pub shared: bool,
    pub write: bool,
    pub create: bool,
    pub ends_ms: Option<i64>,
    pub enabled: bool,
    pub has_token: bool,
    pub created_ms: i64,
    /// The tag that the server puts on each note that the agent creates or changes (F083).
    pub mark: Option<String>,
    /// The preset that made the endpoint: "nyx24" (F125), or None.
    pub preset: Option<String>,
}

/// The preset of the endpoint of nyx24 (F125): the scope #nyx24, change and create, the mark tag
/// nyx24, no end date.
pub const NYX24_PRESET: &str = "nyx24";
/// The tools of the long token of a nyx24 endpoint: the service uploads captures, reads the
/// inbox, reads the profile notes for the character sheet of the nyx24 app (F128), and writes the
/// profile note of each character with put_profile (F129), and reads and writes the rules notes
/// of the seasons with put_rules (F130). The agents that connect with OAuth get all tools of the
/// scope.
pub const NYX24_SERVICE_TOOLS: [&str; 6] = ["add_captures", "delete_captures", "index", "put_profile", "put_rules", "read_note"];

impl Endpoint {
    /// True if the endpoint takes calls now: it is on, and its end date did not come.
    pub fn live(&self, now: i64) -> bool {
        self.enabled && self.ends_ms.is_none_or(|e| now < e)
    }

    pub fn json(&self, origin: &str) -> Value {
        let (scope, value) = match &self.scope {
            Scope::All => ("all", json!(null)),
            Scope::Tag(t) => ("tag", json!(t)),
            Scope::Notes(n) => ("notes", json!(n.iter().map(ToString::to_string).collect::<Vec<_>>())),
        };
        json!({
            "id": self.id, "name": self.name, "url": format!("{origin}/mcp/{}", self.id),
            "scope": scope, "tag": if scope == "tag" { value.clone() } else { json!(null) },
            "notes": if scope == "notes" { value } else { json!([]) },
            "shared": self.shared, "write": self.write, "create": self.create,
            "ends_ms": self.ends_ms, "enabled": self.enabled, "has_token": self.has_token, "created_ms": self.created_ms,
            "mark": self.mark, "preset": self.preset,
        })
    }
}

const COLUMNS: &str = "id, owner, name, scope, scope_value, shared, can_write, can_create, ends_ms, enabled, token_hash IS NOT NULL, created_ms, mark_tag, preset";

fn endpoint_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Endpoint> {
    let kind: String = r.get(3)?;
    let value: String = r.get(4)?;
    let scope = match kind.as_str() {
        "tag" => Scope::Tag(value),
        "notes" => Scope::Notes(value.split(',').filter_map(|s| ItemId::from_str(s).ok()).collect()),
        _ => Scope::All,
    };
    Ok(Endpoint {
        id: r.get(0)?,
        owner: r.get(1)?,
        name: r.get(2)?,
        scope,
        shared: r.get(5)?,
        write: r.get(6)?,
        create: r.get(7)?,
        ends_ms: r.get(8)?,
        enabled: r.get(9)?,
        has_token: r.get(10)?,
        created_ms: r.get(11)?,
        mark: r.get(12)?,
        preset: r.get(13)?,
    })
}

fn scope_columns(s: &Scope) -> (&'static str, String) {
    match s {
        Scope::All => ("all", String::new()),
        Scope::Tag(t) => ("tag", t.clone()),
        Scope::Notes(n) => ("notes", n.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")),
    }
}

impl Store {
    /// Saves an endpoint, new or changed.
    pub fn save_endpoint(&self, e: &Endpoint) -> Result<()> {
        let (kind, value) = scope_columns(&e.scope);
        self.db().execute(
            "INSERT INTO endpoints (id, owner, name, scope, scope_value, shared, can_write, can_create, ends_ms, enabled, created_ms, mark_tag, preset)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET name=?3, scope=?4, scope_value=?5, shared=?6, can_write=?7, can_create=?8, ends_ms=?9, enabled=?10, mark_tag=?12, preset=?13",
            params![e.id, e.owner, e.name, kind, value, e.shared, e.write, e.create, e.ends_ms, e.enabled, e.created_ms, e.mark, e.preset],
        )?;
        Ok(())
    }

    pub fn endpoint(&self, id: &str) -> Result<Option<Endpoint>> {
        Ok(self.db().query_row(&format!("SELECT {COLUMNS} FROM endpoints WHERE id = ?1"), [id], endpoint_row).optional()?)
    }

    pub fn endpoints(&self, owner: &str) -> Result<Vec<Endpoint>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM endpoints WHERE owner = ?1 ORDER BY created_ms"))?;
        let v = q.query_map([owner], endpoint_row)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Deletes an endpoint and revokes each OAuth connection to it.
    pub fn delete_endpoint(&self, id: &str) -> Result<bool> {
        let db = self.db();
        db.execute("UPDATE grants SET revoked_ms = ?2 WHERE scope = ?1 AND revoked_ms IS NULL", params![format!("mcp:{id}"), now_ms()])?;
        Ok(db.execute("DELETE FROM endpoints WHERE id = ?1", [id])? > 0)
    }

    /// Makes a new long token for the endpoint, or removes it. The store keeps only its hash.
    pub fn set_endpoint_token(&self, id: &str, on: bool) -> Result<Option<String>> {
        let t = if on { Some(format!("chaoz_mcp_{}", token()?)) } else { None };
        self.db().execute("UPDATE endpoints SET token_hash = ?2 WHERE id = ?1", params![id, t.as_deref().map(digest)])?;
        Ok(t)
    }

    pub fn endpoint_by_token(&self, t: &str) -> Result<Option<Endpoint>> {
        Ok(self.db().query_row(&format!("SELECT {COLUMNS} FROM endpoints WHERE token_hash = ?1"), [digest(t)], endpoint_row).optional()?)
    }
}

// ---------- the endpoints of the user, for the app ----------

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/endpoints", get(list).post(create))
        .route("/v1/endpoints/{id}", axum::routing::patch(change).delete(remove))
        .route("/v1/endpoints/{id}/token", post(new_token).delete(drop_token))
        .route("/v1/endpoints/{id}/log", get(log))
        .route("/mcp/{id}", post(mcp).get(no_stream).delete(no_stream))
        .route("/.well-known/oauth-protected-resource/mcp/{id}", get(resource_metadata))
}

#[derive(Deserialize, Default)]
struct EndpointBody {
    name: Option<String>,
    scope: Option<String>,
    tag: Option<String>,
    notes: Option<Vec<String>>,
    shared: Option<bool>,
    write: Option<bool>,
    create: Option<bool>,
    /// An end date, or 0 for none.
    ends_ms: Option<i64>,
    enabled: Option<bool>,
    /// The tag that each note gets that the agent creates or changes, or "" for none.
    mark: Option<String>,
    /// A preset: "nyx24" (F125) sets the scope, the rights, the mark and the end. The other
    /// fields of the body come after it.
    preset: Option<String>,
}

fn apply(e: &mut Endpoint, b: EndpointBody) -> std::result::Result<(), Refusal> {
    let bad = |t: &str| refuse(StatusCode::BAD_REQUEST, "invalid", t);
    match b.preset.as_deref() {
        None => {}
        Some(NYX24_PRESET) => {
            e.scope = Scope::Tag(NYX24_PRESET.into());
            e.shared = false;
            e.write = true;
            e.create = true;
            e.ends_ms = None;
            e.mark = Some(NYX24_PRESET.into());
            e.preset = Some(NYX24_PRESET.into());
            if e.name.is_empty() && b.name.is_none() {
                e.name = "nyx24".into();
            }
        }
        Some("") => e.preset = None,
        Some(_) => return Err(bad("the preset is nyx24")),
    }
    if let Some(n) = b.name {
        let n: String = n.chars().filter(|c| !c.is_control()).take(80).collect();
        if n.trim().is_empty() {
            return Err(bad("an endpoint has a name"));
        }
        e.name = n.trim().to_string();
    }
    match b.scope.as_deref() {
        None => {}
        Some("all") => e.scope = Scope::All,
        Some("tag") => {
            let t = b.tag.unwrap_or_default().trim().trim_start_matches('#').to_string();
            if t.is_empty() {
                return Err(bad("the scope tag needs a tag"));
            }
            e.scope = Scope::Tag(t);
        }
        Some("notes") => {
            let notes = b.notes.unwrap_or_default().iter().map(|n| ItemId::from_str(n)).collect::<std::result::Result<Vec<_>, _>>().map_err(|_| bad("a note id is not valid"))?;
            e.scope = Scope::Notes(notes);
        }
        Some(_) => return Err(bad("the scope is all, tag, or notes")),
    }
    if let Some(v) = b.shared {
        e.shared = v;
    }
    if let Some(v) = b.write {
        e.write = v;
    }
    if let Some(v) = b.create {
        e.create = v;
    }
    if let Some(v) = b.ends_ms {
        e.ends_ms = (v > 0).then_some(v);
    }
    if let Some(v) = b.enabled {
        e.enabled = v;
    }
    if let Some(m) = b.mark {
        let m = m.trim().trim_start_matches('#');
        if m.chars().any(|c| c.is_whitespace() || c.is_control() || c == '#') || m.chars().count() > 80 {
            return Err(bad("the mark tag is one word with no space"));
        }
        e.mark = (!m.is_empty()).then(|| m.to_string());
    }
    Ok(())
}

/// The endpoint of the user with the id, else 404.
fn own(state: &AppState, user: &User, id: &str) -> std::result::Result<Endpoint, Refusal> {
    match state.store.endpoint(id)? {
        Some(e) if e.owner == user.id => Ok(e),
        _ => Err(refuse(StatusCode::NOT_FOUND, "no_endpoint", "no such endpoint")),
    }
}

fn answer(r: std::result::Result<Value, Refusal>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

async fn list(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(blocking(move || Ok(json!({ "endpoints": state.store.endpoints(&b.user.id)?.iter().map(|e| e.json(&state.origin)).collect::<Vec<_>>() }))).await)
}

/// A new endpoint reads only the notes of the user and writes nothing, unless the body gives more.
async fn create(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Json(body): Json<EndpointBody>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(
        blocking(move || {
            let id = token().map_err(Refusal::from)?.chars().filter(char::is_ascii_alphanumeric).take(24).collect::<String>();
            let mut e = Endpoint {
                id,
                owner: b.user.id.clone(),
                name: String::new(),
                scope: Scope::All,
                shared: false,
                write: false,
                create: false,
                ends_ms: None,
                enabled: true,
                has_token: false,
                created_ms: now_ms(),
                mark: None,
                preset: None,
            };
            let named = body.name.is_some() || body.preset.is_some();
            apply(&mut e, body)?;
            if !named {
                return Err(refuse(StatusCode::BAD_REQUEST, "invalid", "an endpoint has a name"));
            }
            state.store.save_endpoint(&e)?;
            state.store.audit(&b.user.name, &addr.0.to_string(), "endpoint_created", &format!("{} {}", e.id, e.name))?;
            Ok(e.json(&state.origin))
        })
        .await,
    )
}

async fn change(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, UrlPath(id): UrlPath<String>, Json(body): Json<EndpointBody>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(
        blocking(move || {
            let mut e = own(&state, &b.user, &id)?;
            apply(&mut e, body)?;
            state.store.save_endpoint(&e)?;
            let (kind, value) = scope_columns(&e.scope);
            let detail = format!(
                "{} enabled={} scope={kind}:{value} shared={} write={} create={} mark={}",
                e.id, e.enabled, e.shared, e.write, e.create, e.mark.as_deref().unwrap_or("-")
            );
            state.store.audit(&b.user.name, &addr.0.to_string(), "endpoint_changed", &detail)?;
            Ok(state.store.endpoint(&id)?.map(|e| e.json(&state.origin)).unwrap_or_default())
        })
        .await,
    )
}

async fn remove(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(
        blocking(move || {
            own(&state, &b.user, &id)?;
            state.store.delete_endpoint(&id)?;
            state.store.audit(&b.user.name, &addr.0.to_string(), "endpoint_deleted", &id)?;
            Ok(json!({ "deleted": id }))
        })
        .await,
    )
}

/// A new long token. The answer is the only place where it shows.
async fn new_token(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(
        blocking(move || {
            own(&state, &b.user, &id)?;
            let t = state.store.set_endpoint_token(&id, true)?;
            Ok(json!({ "token": t }))
        })
        .await,
    )
}

async fn drop_token(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(
        blocking(move || {
            own(&state, &b.user, &id)?;
            state.store.set_endpoint_token(&id, false)?;
            Ok(json!({ "token": null }))
        })
        .await,
    )
}

/// The calls of an endpoint, the newest first: the time, the tool, and the note.
async fn log(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    answer(
        blocking(move || {
            own(&state, &b.user, &id)?;
            let prefix = format!("{id} ");
            let calls: Vec<Value> = state
                .store
                .audit_for(&b.user.name, 1000)?
                .into_iter()
                .filter(|a| a.action == "mcp_call" && a.detail.starts_with(&prefix))
                .take(200)
                .map(|a| {
                    let mut parts = a.detail.split(' ').skip(1);
                    json!({ "at_ms": a.at_ms, "tool": parts.next().unwrap_or(""), "note": parts.next().filter(|n| *n != "-") })
                })
                .collect();
            Ok(json!({ "calls": calls }))
        })
        .await,
    )
}

// ---------- the MCP route ----------

/// The metadata of one endpoint as a protected resource (RFC 9728): an agent finds the
/// authorization server here.
async fn resource_metadata(State(state): State<AppState>, UrlPath(id): UrlPath<String>) -> Json<Value> {
    Json(json!({
        "resource": format!("{}/mcp/{id}", state.origin),
        "authorization_servers": [state.origin],
        "bearer_methods_supported": ["header"],
        "scopes_supported": ["mcp"],
        "resource_name": "chaoz notes",
    }))
}

/// The endpoint answers with JSON only: it has no stream of server messages.
async fn no_stream() -> Response {
    (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "POST")]).into_response()
}

fn unauthorized(state: &AppState, id: &str) -> Response {
    let challenge = format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp/{id}\", scope=\"mcp\"", state.origin);
    let mut res = (StatusCode::UNAUTHORIZED, Json(json!({ "error": "invalid_token" }))).into_response();
    if let Ok(v) = HeaderValue::from_str(&challenge) {
        res.headers_mut().insert(header::WWW_AUTHENTICATE, v);
    }
    res
}

/// The user and the endpoint of a request: the long token of the endpoint, or an OAuth token
/// with the scope of the endpoint. Also the way of sign-in and the name of the OAuth grant.
/// A request with a token that the endpoint refuses goes into the audit log as mcp_token_refused
/// (F108). A request with no token does not: a client sends it first, to find the sign-in.
fn caller(state: &AppState, addr: &str, headers: &HeaderMap, id: &str) -> std::result::Result<(User, Endpoint, &'static str, String), Response> {
    let t = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer ").or(v.strip_prefix("bearer ")))
        .map(str::trim)
        .unwrap_or_default();
    let fail = |e: crate::Error| crate::web::AppError::from(e).into_response();
    if t.is_empty() {
        return Err(unauthorized(state, id));
    }
    let id_text: String = id.chars().take(64).collect();
    let refuse = |why: &str| {
        let _ = state.store.audit("server", addr, "mcp_token_refused", &format!("{id_text}: {why}"));
        unauthorized(state, id)
    };
    let found = if t.starts_with("chaoz_mcp_") {
        match state.store.endpoint_by_token(t).map_err(fail)? {
            Some(e) if e.id == id => state.store.user(&e.owner).map_err(fail)?.map(|u| (u, e, "token", String::new())),
            Some(_) => return Err(refuse("long token of a different endpoint")),
            None => return Err(refuse("unknown long token")),
        }
    } else {
        match state.store.bearer(t).map_err(fail)? {
            Some(b) if b.grant.scope == format!("mcp:{id}") => {
                state.store.endpoint(id).map_err(fail)?.filter(|e| e.owner == b.user.id).map(|e| (b.user, e, "oauth", b.grant.name))
            }
            Some(b) => return Err(refuse(&format!("OAuth token of grant {} with the scope {}", b.grant.name, b.grant.scope))),
            None => return Err(refuse("unknown, expired, or revoked OAuth token")),
        }
    };
    let Some((user, e, how, name)) = found else { return Err(refuse("the endpoint is gone or has a different owner")) };
    if user.locked || !e.live(now_ms()) {
        return Err((StatusCode::FORBIDDEN, Json(json!({ "error": "endpoint_off", "error_description": "the endpoint is off or ended" }))).into_response());
    }
    Ok((user, e, how, name))
}

async fn mcp(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, UrlPath(id): UrlPath<String>, body: axum::body::Body) -> Response {
    let (user, endpoint, how, grant) = match caller(&state, &addr.0.to_string(), &headers, &id) {
        Ok(c) => c,
        Err(res) => return res,
    };
    // Each message is one request of the connection log (F063); initialize is also a connect.
    crate::connections::seen(&state, Seen { user_id: &user.id, kind: Kind::Agent, source: &endpoint.id, name: &grant, addr: addr.0, how, connect: false });
    let Ok(bytes) = axum::body::to_bytes(body, MAX_MESSAGE).await else {
        return (StatusCode::PAYLOAD_TOO_LARGE, "the message is too large").into_response();
    };
    let Ok(msg) = serde_json::from_slice::<Value>(&bytes) else {
        return Json(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "the message is not JSON" } })).into_response();
    };
    let backend = ServerBackend { author: author(&endpoint), state: state.clone(), user, endpoint, addr: addr.0.to_string(), ip: addr.0, how };
    let answers = tokio::task::spawn_blocking(move || match &msg {
        Value::Array(list) => {
            let v: Vec<Value> = list.iter().filter_map(|m| chaoz_mcp::handle(&backend, m)).collect();
            (!v.is_empty()).then_some(Value::Array(v))
        }
        m => chaoz_mcp::handle(&backend, m),
    })
    .await
    .unwrap_or(None);
    match answers {
        Some(v) => Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// The author of the changes of an endpoint in the history (F034).
pub fn author(e: &Endpoint) -> Author {
    Author { id: format!("endpoint:{}", e.id), name: e.name.clone(), agent: true }
}

/// The notes of one endpoint, in the stores of their owners.
pub struct ServerBackend {
    pub state: AppState,
    pub user: User,
    pub endpoint: Endpoint,
    pub author: Author,
    pub addr: String,
    /// The client address and the way of sign-in, for the connection log.
    pub ip: std::net::IpAddr,
    pub how: &'static str,
}

fn denied(note: ItemId) -> chaoz_mcp::Error {
    chaoz_mcp::Error::Denied(format!("the note {note} is not in the scope of the endpoint"))
}

fn other(e: impl std::fmt::Display) -> chaoz_mcp::Error {
    chaoz_mcp::Error::Other(e.to_string())
}

impl From<Refusal> for chaoz_mcp::Error {
    fn from(r: Refusal) -> Self {
        chaoz_mcp::Error::Other(r.reason)
    }
}

impl ServerBackend {
    /// True for a call with the long token of a nyx24 endpoint: the service of nyx24, which syncs
    /// the profiles and the rules of the nyx24 app and keeps to the tools of NYX24_SERVICE_TOOLS
    /// (F125, F129, F130).
    fn service(&self) -> bool {
        self.how == "token" && self.endpoint.preset.as_deref() == Some(NYX24_PRESET)
    }

    /// The name of the agent for the live channel: the devices show "NAME is editing".
    fn agent_name(&self) -> Option<&str> {
        self.author.agent.then_some(self.author.name.as_str())
    }

    fn store_of(&self, owner: &str) -> chaoz_mcp::Result<crate::sync::UserStore> {
        self.state.stores.get(owner).map_err(other)
    }

    /// The owner of a note in the scope, else a refusal.
    fn owner(&self, note: ItemId) -> chaoz_mcp::Result<String> {
        let store = &self.state.store;
        let owner = store.note_owner(note).map_err(other)?.ok_or_else(|| denied(note))?;
        if owner != self.user.id && !(self.endpoint.shared && store.share_role(note, &self.user.id).map_err(other)?.is_some()) {
            return Err(denied(note));
        }
        match &self.endpoint.scope {
            Scope::All => {}
            Scope::Notes(list) if list.contains(&note) => {}
            Scope::Notes(_) => return Err(denied(note)),
            Scope::Tag(t) => {
                let s = self.store_of(&owner)?;
                if !lock(&s).note_has_tag(note, t)? {
                    return Err(denied(note));
                }
            }
        }
        // The service of nyx24 sees only the inbox, the profile notes (F128) and the rules notes
        // (F130). add_captures and delete_captures take only an inbox note, put_profile only a
        // profile note (F129), put_rules only a rules note (F130).
        if self.service() {
            let s = self.store_of(&owner)?;
            let s = lock(&s);
            if !s.note_has_tag(note, chaoz_mcp::INBOX_TAG)? && !s.note_has_tag(note, chaoz_core::gamedata::PROFILE_TAG)? && !s.note_has_tag(note, chaoz_core::gamedata::RULES_TAG)? {
                return Err(denied(note));
            }
        }
        Ok(owner)
    }

    /// The notes of the scope in one store, with an extra tag if given.
    fn scoped(&self, s: &chaoz_core::Store, candidates: Option<&[ItemId]>, tag: Option<&str>, limit: usize) -> chaoz_mcp::Result<Vec<ItemId>> {
        let base = match (&self.endpoint.scope, tag) {
            (Scope::Tag(t), _) => NoteFilter::Tag(t.clone()),
            (_, Some(t)) => NoteFilter::Tag(t.to_string()),
            _ => NoteFilter::All,
        };
        let mut ids = match candidates {
            Some(c) => {
                let mut v = Vec::new();
                for n in c {
                    let ok = match &base {
                        NoteFilter::Tag(t) => s.note_has_tag(*n, t)?,
                        _ => s.get(*n).is_ok_and(|i| i.parent == Some(ItemId::ROOT)),
                    };
                    if ok {
                        v.push(*n);
                    }
                }
                v
            }
            None => s.notes_with(&base, limit.max(1000), true)?,
        };
        if let (Scope::Tag(_), Some(t)) = (&self.endpoint.scope, tag) {
            ids.retain(|n| s.note_has_tag(*n, t).unwrap_or(false));
        }
        if let Scope::Notes(list) = &self.endpoint.scope {
            ids.retain(|n| list.contains(n));
        }
        Ok(ids)
    }

    /// The notes that other users share with the user in the scope, by owner: at most
    /// `SEARCH_STORES` owners.
    fn shared_by_owner(&self) -> chaoz_mcp::Result<BTreeMap<(String, String), Vec<ItemId>>> {
        let mut by: BTreeMap<(String, String), Vec<ItemId>> = BTreeMap::new();
        if !self.endpoint.shared {
            return Ok(by);
        }
        for n in self.state.store.shared_with(&self.user.id).map_err(other)? {
            if let Scope::Notes(list) = &self.endpoint.scope
                && !list.contains(&n.note)
            {
                continue;
            }
            let key = (n.owner_id, n.owner_name);
            if by.len() >= SEARCH_STORES && !by.contains_key(&key) {
                continue;
            }
            by.entry(key).or_default().push(n.note);
        }
        Ok(by)
    }

    /// The notes of the user that the directory gives: the store of a user has rows of other
    /// notes for the personal data of shared notes.
    fn own_notes(&self, ids: Vec<ItemId>) -> chaoz_mcp::Result<Vec<ItemId>> {
        let mut v = Vec::new();
        for n in ids {
            if self.state.store.note_owner(n).map_err(other)?.as_deref() == Some(self.user.id.as_str()) {
                v.push(n);
            }
        }
        Ok(v)
    }
}

impl Backend for ServerBackend {
    fn rights(&self) -> Rights {
        Rights { write: self.endpoint.write, create: self.endpoint.create }
    }

    fn name(&self) -> String {
        format!("{} of {}", self.endpoint.name, self.user.name)
    }

    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").into()
    }

    fn icons(&self) -> Vec<serde_json::Value> {
        crate::web::icons(&self.state.origin)
    }

    fn list(&self, tag: Option<&str>, limit: usize) -> chaoz_mcp::Result<Vec<NoteRef>> {
        // The service of nyx24 lists only the inbox, and the profile notes (F128) and the rules
        // notes (F130) with their tag; no AI memory at connect.
        let below = |t: &str, base: &str| t.eq_ignore_ascii_case(base) || t.to_ascii_lowercase().starts_with(&format!("{base}/"));
        let tag = if self.service() {
            match tag {
                None => Some(chaoz_mcp::INBOX_TAG),
                Some(t) if below(t, chaoz_mcp::INBOX_TAG) || below(t, chaoz_core::gamedata::PROFILE_TAG) || below(t, chaoz_core::gamedata::RULES_TAG) => Some(t),
                Some(_) => return Ok(Vec::new()),
            }
        } else {
            tag
        };
        let mut out = Vec::new();
        {
            let store = self.store_of(&self.user.id)?;
            let s = lock(&store);
            for id in self.own_notes(self.scoped(&s, None, tag, limit)?)? {
                let i = s.get(id)?;
                out.push(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: None, memory: s.is_memory(id)?, game: s.is_game(id)? });
            }
        }
        for ((owner, name), notes) in self.shared_by_owner()? {
            let store = self.store_of(&owner)?;
            let s = lock(&store);
            for id in self.scoped(&s, Some(&notes), tag, limit)? {
                let i = s.get(id)?;
                out.push(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: Some(name.clone()), memory: s.is_memory(id)?, game: s.is_game(id)? });
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.changed_ms));
        out.truncate(limit);
        Ok(out)
    }

    fn requests(&self, limit: usize) -> chaoz_mcp::Result<Vec<NoteRef>> {
        let mut out = Vec::new();
        let mut add = |owner: &str, name: Option<&String>, notes: Option<&[ItemId]>| -> chaoz_mcp::Result<()> {
            let store = self.store_of(owner)?;
            let s = lock(&store);
            let mut open = s.open_requests(1000)?;
            if let Some(n) = notes {
                open.retain(|id| n.contains(id));
            }
            let mut ids = self.scoped(&s, Some(&open), None, limit)?;
            if name.is_none() {
                ids = self.own_notes(ids)?;
            }
            for id in ids {
                let i = s.get(id)?;
                out.push(NoteRef { id, title: title(&i.text), changed_ms: i.changed_ms, owner: name.cloned(), memory: s.is_memory(id)?, game: s.is_game(id)? });
            }
            Ok(())
        };
        add(&self.user.id, None, None)?;
        for ((owner, name), notes) in self.shared_by_owner()? {
            add(&owner, Some(&name), Some(&notes))?;
        }
        out.truncate(limit);
        Ok(out)
    }

    fn agent(&self) -> String {
        self.endpoint.name.clone()
    }

    fn author_id(&self) -> Option<String> {
        Some(self.author.id.clone())
    }

    fn search(&self, query: &str, limit: usize) -> chaoz_mcp::Result<Vec<Hit>> {
        let start = Instant::now();
        let opts = SearchOptions { limit, include_memory: true, include_game: true, ..SearchOptions::default() };
        let mut out = Vec::new();
        let mut collect = |s: &chaoz_core::Store, hits: Vec<chaoz_core::SearchHit>, allowed: &HashSet<ItemId>| -> chaoz_mcp::Result<()> {
            for h in hits {
                if let Some(note) = s.note_of(h.item)?
                    && allowed.contains(&note)
                {
                    out.push(Hit { note, item: h.item, snippet: h.snippet });
                }
            }
            Ok(())
        };
        {
            let store = self.store_of(&self.user.id)?;
            let s = lock(&store);
            let allowed: HashSet<ItemId> = self.own_notes(self.scoped(&s, None, None, 100_000)?)?.into_iter().collect();
            let hits = if matches!(self.endpoint.scope, Scope::All) { s.search(query, opts)? } else { s.search_in(query, opts, &allowed)? };
            collect(&s, hits, &allowed)?;
        }
        for ((owner, _), notes) in self.shared_by_owner()? {
            if start.elapsed() > SEARCH_TIME {
                break;
            }
            let store = self.store_of(&owner)?;
            let s = lock(&store);
            let allowed: HashSet<ItemId> = self.scoped(&s, Some(&notes), None, notes.len())?.into_iter().collect();
            let hits = s.search_in(query, opts, &allowed)?;
            collect(&s, hits, &allowed)?;
        }
        out.truncate(limit);
        Ok(out)
    }

    fn read(&self, note: ItemId, f: StoreFn<'_>) -> chaoz_mcp::Result<Value> {
        let owner = self.owner(note)?;
        let store = self.store_of(&owner)?;
        let mut s = lock(&store);
        f(&mut s)
    }

    fn change(&self, note: ItemId, _tool: &str, f: StoreFn<'_>) -> chaoz_mcp::Result<Value> {
        if !self.endpoint.write {
            return Err(chaoz_mcp::Error::Denied("the endpoint cannot write".into()));
        }
        let owner = self.owner(note)?;
        if !can_write(&self.state, &self.user.id, note, &owner)? {
            return Err(chaoz_mcp::Error::Denied("the user can only read this note".into()));
        }
        crate::sync::check_room(&self.state, &owner, 0).map_err(|r| chaoz_mcp::Error::Denied(r.reason))?;
        let store = self.store_of(&owner)?;
        let (result, version) = {
            let mut s = lock(&store);
            crate::versions::before_merge(&self.state, &mut s, &[note], &self.author)?;
            // The mark tag goes on the note in the same transaction as the change: one version.
            let mark = self.endpoint.mark.clone();
            let r = chaoz_mcp::in_batch(&mut s, &mut |s| {
                let v = f(s)?;
                if let Some(m) = &mark {
                    add_tag(s, note, m)?;
                }
                Ok(v)
            });
            if r.is_ok() {
                crate::versions::after_merge(&self.state, &mut s, &[note], &self.author)?;
                crate::attach::register_expiring(&self.state, &owner, &s, &[note]).map_err(other)?;
            }
            (r, s.version()?)
        };
        if result.is_ok() {
            crate::share::tell(&self.state, &owner, note, "", version, self.agent_name());
        }
        result
    }

    fn create(&self, text: &str, outline: &[chaoz_core::OutlineLine]) -> chaoz_mcp::Result<ItemId> {
        if !self.endpoint.create {
            return Err(chaoz_mcp::Error::Denied("the endpoint cannot create notes".into()));
        }
        let limits = &self.state.config.limits;
        if self.state.store.note_count(&self.user.id).map_err(other)? >= limits.notes_per_account {
            return Err(chaoz_mcp::Error::Denied(format!("an account has at most {} notes", limits.notes_per_account)));
        }
        let size = text.len() + outline.iter().map(|l| l.text.len()).sum::<usize>();
        crate::sync::check_room(&self.state, &self.user.id, size as u64).map_err(|r| chaoz_mcp::Error::Denied(r.reason))?;
        let store = self.store_of(&self.user.id)?;
        let (id, version) = {
            let mut s = lock(&store);
            // The note, its items, and the tag of the scope in one transaction: one version.
            let id = s.batch(|s| {
                let id = s.create(chaoz_core::Position::LastIn(ItemId::ROOT), text)?;
                s.add_outline(id, None, outline)?;
                if let Scope::Tag(t) = &self.endpoint.scope {
                    add_tag(s, id, t)?;
                }
                if let Some(m) = &self.endpoint.mark {
                    add_tag(s, id, m)?;
                }
                Ok(id)
            })?;
            if !self.state.store.claim_notes(&self.user.id, &[id]).map_err(other)? {
                return Err(chaoz_mcp::Error::Other("the note id is taken".into()));
            }
            // The new note goes into the scope, so that the agent can read it after the call.
            if let Scope::Notes(list) = &self.endpoint.scope {
                let mut e = self.endpoint.clone();
                e.scope = Scope::Notes(list.iter().copied().chain([id]).collect());
                self.state.store.save_endpoint(&e).map_err(other)?;
            }
            crate::versions::after_merge(&self.state, &mut s, &[id], &self.author)?;
            (id, s.version()?)
        };
        crate::share::tell(&self.state, &self.user.id, id, "", version, self.agent_name());
        Ok(id)
    }

    fn attachment(&self, note: ItemId, hash: &str) -> chaoz_mcp::Result<Option<(Vec<u8>, String)>> {
        let owner = self.owner(note)?;
        let store = self.store_of(&owner)?;
        if !lock(&store).attachments_of(note)?.iter().any(|h| h == hash) {
            return Ok(None);
        }
        let Some((blob, _)) = self.state.store.attachment(&owner, hash).map_err(other)? else { return Ok(None) };
        let Some(bytes) = self.state.store.get_blob(&blob).map_err(other)? else { return Ok(None) };
        let mime = chaoz_core::sniff_mime(&bytes).to_string();
        Ok(Some((bytes, mime)))
    }

    fn put_attachment(&self, note: ItemId, bytes: &[u8]) -> chaoz_mcp::Result<String> {
        if !self.endpoint.write {
            return Err(chaoz_mcp::Error::Denied("the endpoint cannot write".into()));
        }
        let owner = self.owner(note)?;
        if !can_write(&self.state, &self.user.id, note, &owner)? {
            return Err(chaoz_mcp::Error::Denied("the user can only read this note".into()));
        }
        crate::attach::keep(&self.state, &owner, bytes).map_err(|r| chaoz_mcp::Error::Denied(r.reason))
    }

    /// The sealed copies of the images of purged captures (F122). Only hashes that no text of
    /// the owner refers to: the core checked that in the purge, and checks again here.
    fn drop_attachments(&self, note: ItemId, hashes: &[String]) -> chaoz_mcp::Result<()> {
        let owner = self.owner(note)?;
        let store = self.store_of(&owner)?;
        let s = lock(&store);
        for h in hashes {
            if !s.attachment_in_use(h)? {
                self.state.store.delete_attachment(&owner, h).map_err(other)?;
            }
        }
        Ok(())
    }

    /// The image at an https address, through the guarded fetch of `fetch.rs` (F098).
    fn fetch(&self, url: &str) -> chaoz_mcp::Result<Vec<u8>> {
        let handle = tokio::runtime::Handle::current();
        handle.block_on(crate::fetch::image(url)).map_err(chaoz_mcp::Error::Invalid)
    }

    fn versions(&self, note: ItemId) -> chaoz_mcp::Result<Vec<VersionInfo>> {
        let owner = self.owner(note)?;
        let store = self.store_of(&owner)?;
        Ok(lock(&store).versions(note)?)
    }

    /// The long token of a nyx24 endpoint calls only the tools of the service (F125).
    fn allows(&self, tool: &str) -> bool {
        !self.service() || NYX24_SERVICE_TOOLS.contains(&tool)
    }

    /// The service deletes only with parsed: true, so it removes only what an agent read (F126).
    fn deletes_by_id(&self) -> bool {
        !self.service()
    }

    /// The agent says its name in initialize: one connect of the connection log, with the name.
    fn hello(&self, client: &str) {
        crate::connections::seen(&self.state, Seen { user_id: &self.user.id, kind: Kind::Agent, source: &self.endpoint.id, name: client, addr: self.ip, how: self.how, connect: true });
    }

    fn audit(&self, tool: &str, note: Option<ItemId>) {
        let note = note.map_or("-".to_string(), |n| n.to_string());
        let _ = self.state.store.audit(&self.user.name, &self.addr, "mcp_call", &format!("{} {tool} {note}", self.endpoint.id));
    }
}

/// Puts `#tag` on the tag line of the note, where the clients show it as a badge (F084).
fn add_tag(s: &mut chaoz_core::Store, note: ItemId, tag: &str) -> chaoz_core::Result<()> {
    let text = s.get(note)?.text;
    match chaoz_core::markdown::add_to_tag_line(&text, tag) {
        Some(t) => s.save_text(note, chaoz_core::TextChange::Replace(&t)),
        None => Ok(()),
    }
}

fn title(text: &str) -> String {
    text.lines().next().unwrap_or("").trim_start_matches('#').trim().chars().take(120).collect()
}

/// The scope for the consent page.
pub fn describe(e: &Endpoint) -> String {
    let scope = match &e.scope {
        Scope::All => "all notes".to_string(),
        Scope::Tag(t) => format!("the notes with the tag #{t}"),
        Scope::Notes(n) => format!("{} selected notes", n.len()),
    };
    let shared = if e.shared { ", with the notes that other users share" } else { "" };
    let mut rights = vec!["read"];
    if e.write {
        rights.push("change");
    }
    if e.create {
        rights.push("create");
    }
    let mark = e.mark.as_ref().map(|m| format!(". It marks each note that it creates or changes with #{m}")).unwrap_or_default();
    format!("{scope}{shared}. Rights: {}{mark}", rights.join(", "))
}

/// The scope of an OAuth request for an endpoint: `mcp:<id>` for the address of the endpoint
/// as the resource, or for the scope `mcp:<id>`.
pub fn oauth_scope(origin: &str, resource: Option<&str>, scope: Option<&str>) -> Option<String> {
    let from_resource = resource.and_then(|r| r.strip_prefix(&format!("{origin}/mcp/"))).map(|id| id.trim_end_matches('/').to_string());
    let from_scope = scope.and_then(|s| s.split_whitespace().find_map(|p| p.strip_prefix("mcp:"))).map(String::from);
    from_resource.or(from_scope).filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).map(|id| format!("mcp:{id}"))
}

/// True if the scope of a grant is the account of a device, not an endpoint.
pub fn is_account(scope: &str) -> bool {
    scope == SCOPE_ACCOUNT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_database_gets_the_column_of_the_mark_tag() {
        // A database from before F083 has neither the mark tag nor the preset (F125).
        let db = rusqlite::Connection::open_in_memory().unwrap();
        let old = SCHEMA.replace(",\n    mark_tag TEXT,\n    preset TEXT)", ")");
        assert_ne!(old, SCHEMA);
        db.execute_batch(&old).unwrap();
        migrate(&db).unwrap();
        migrate(&db).unwrap();
        for column in ["mark_tag", "preset"] {
            let has: i64 = db.query_row("SELECT count(*) FROM pragma_table_info('endpoints') WHERE name = ?1", [column], |r| r.get(0)).unwrap();
            assert_eq!(has, 1, "{column}");
        }
    }

    #[test]
    fn an_oauth_request_names_the_endpoint_by_the_resource_or_the_scope() {
        let o = "https://notes.cyberdyne.example";
        assert_eq!(oauth_scope(o, Some("https://notes.cyberdyne.example/mcp/abc123"), Some("mcp")), Some("mcp:abc123".into()));
        assert_eq!(oauth_scope(o, None, Some("mcp:abc123")), Some("mcp:abc123".into()));
        assert_eq!(oauth_scope(o, Some("https://notes.cyberdyne.example"), Some("account")), None);
        assert_eq!(oauth_scope(o, Some("https://acme.example/mcp/abc"), None), None);
        assert_eq!(oauth_scope(o, None, Some("mcp:../x")), None);
    }
}
