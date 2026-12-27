//! The OAuth 2.1 authorization server (ADR-028): the authorization code flow with PKCE for
//! public clients, registration of clients at run time (RFC 7591), metadata for discovery
//! (RFC 8414, RFC 9728), short access tokens, and refresh tokens that rotate. A grant is one
//! device or one agent connection of a user. The store keeps each code and token as a hash.

use crate::accounts::{User, digest, token};
use crate::app::{AppState, ClientAddr};
use crate::store::{Store, now_ms};
use crate::web::{self, Web, esc};
use crate::{Error, Result};
use axum::extract::{Form, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use data_encoding::BASE64URL_NOPAD;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use url::Url;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS clients (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    redirect_uris TEXT NOT NULL,
    created_ms INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS grants (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    client_id TEXT NOT NULL,
    name TEXT NOT NULL,
    scope TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    last_used_ms INTEGER NOT NULL,
    revoked_ms INTEGER) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS auth_codes (
    hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    client_id TEXT NOT NULL,
    redirect_uri TEXT NOT NULL,
    challenge TEXT NOT NULL,
    scope TEXT NOT NULL,
    name TEXT NOT NULL,
    expires_ms INTEGER NOT NULL,
    grant_id TEXT) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS tokens (
    hash TEXT PRIMARY KEY,
    grant_id TEXT NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    expires_ms INTEGER NOT NULL,
    used_ms INTEGER) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS tokens_grant ON tokens (grant_id);
";

/// The scope of a device: the account of the user. The scopes of agents come with the MCP
/// endpoints (ADR-030).
pub const SCOPE_ACCOUNT: &str = "account";
/// The seconds that an access token lives.
pub const ACCESS_SECONDS: i64 = 600;
const CODE_SECONDS: i64 = 60;
const REFRESH_DAYS: i64 = 60;
/// A client that no user connected goes after this time.
const UNUSED_CLIENT_MS: i64 = 24 * 3600 * 1000;

/// A client that registered itself.
pub struct Client {
    pub id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
}

/// One device or one agent connection of a user.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub id: String,
    pub user_id: String,
    pub client_id: String,
    /// The name that the user gave the connection.
    pub name: String,
    pub scope: String,
    pub created_ms: i64,
    pub last_used_ms: i64,
}

/// The tokens of one answer of the token endpoint.
#[derive(Debug)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub scope: String,
}

/// The user and the grant of a request with a valid access token.
pub struct Bearer {
    pub user: User,
    pub grant: Grant,
}

/// Why the token endpoint gave no token.
#[derive(Debug)]
pub enum TokenError {
    /// The code or the token is wrong, old, used, or revoked, or the account is locked. The text
    /// says which check failed, for the audit log (F108); the client does not get it.
    InvalidGrant(&'static str),
    Other(Error),
}

impl<E: Into<Error>> From<E> for TokenError {
    fn from(e: E) -> Self {
        TokenError::Other(e.into())
    }
}

/// True if the address is a loopback address with HTTP, as a native app uses it (RFC 8252).
fn is_loopback(url: &Url) -> bool {
    url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

/// The redirect of the iOS app, which ASWebAuthenticationSession gives to the app (ADR-048).
/// Only this exact address of a custom scheme is valid, with no other path and no query.
pub const APP_CALLBACK: &str = "chaoz://callback";

/// A redirect address is HTTPS, HTTP on a loopback address, or the redirect of the iOS app. It
/// has no fragment.
pub fn valid_redirect(uri: &str) -> bool {
    uri == APP_CALLBACK
        || Url::parse(uri).is_ok_and(|u| (u.scheme() == "https" && u.host_str().is_some() || is_loopback(&u)) && u.fragment().is_none())
}

/// True if the client registered this redirect address. The port of a loopback address is free.
fn redirect_matches(registered: &[String], uri: &str) -> bool {
    registered.iter().any(|r| {
        if r == uri {
            return true;
        }
        match (Url::parse(r), Url::parse(uri)) {
            (Ok(mut a), Ok(mut b)) if is_loopback(&a) && is_loopback(&b) => {
                let _ = (a.set_port(None), b.set_port(None));
                a == b
            }
            _ => false,
        }
    })
}

/// The challenge of a PKCE verifier with the method S256.
pub fn challenge(verifier: &str) -> String {
    BASE64URL_NOPAD.encode(&Sha256::digest(verifier.as_bytes()))
}

fn grant_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Grant> {
    Ok(Grant { id: r.get(0)?, user_id: r.get(1)?, client_id: r.get(2)?, name: r.get(3)?, scope: r.get(4)?, created_ms: r.get(5)?, last_used_ms: r.get(6)? })
}

const GRANT_COLUMNS: &str = "g.id, g.user_id, g.client_id, g.name, g.scope, g.created_ms, g.last_used_ms";

fn revoke(db: &Connection, grant_id: &str) -> rusqlite::Result<()> {
    db.execute("UPDATE grants SET revoked_ms = ?1 WHERE id = ?2 AND revoked_ms IS NULL", params![now_ms(), grant_id])?;
    db.execute("DELETE FROM tokens WHERE grant_id = ?1", [grant_id])?;
    Ok(())
}

/// Makes a new access token and a new refresh token for a grant.
fn issue(db: &Connection, grant_id: &str, scope: &str) -> Result<Tokens> {
    let (access, refresh) = (token()?, token()?);
    let now = now_ms();
    db.execute("DELETE FROM tokens WHERE expires_ms < ?1", [now])?;
    db.execute("DELETE FROM tokens WHERE grant_id = ?1 AND kind = 'access'", [grant_id])?;
    db.execute("INSERT INTO tokens (hash, grant_id, kind, expires_ms) VALUES (?1, ?2, 'access', ?3)", params![digest(&access), grant_id, now + ACCESS_SECONDS * 1000])?;
    db.execute(
        "INSERT INTO tokens (hash, grant_id, kind, expires_ms) VALUES (?1, ?2, 'refresh', ?3)",
        params![digest(&refresh), grant_id, now + REFRESH_DAYS * 24 * 3600 * 1000],
    )?;
    db.execute("UPDATE grants SET last_used_ms = ?1 WHERE id = ?2", params![now, grant_id])?;
    Ok(Tokens { access, refresh, scope: scope.into() })
}

/// True if the user of the grant is there and not locked.
fn user_active(db: &Connection, user_id: &str) -> rusqlite::Result<bool> {
    Ok(db.query_row("SELECT locked FROM users WHERE id = ?1", [user_id], |r| r.get::<_, bool>(0)).optional()? == Some(false))
}

impl Store {
    /// Keeps a client and gives its id. Clients that no user connected in one day go.
    pub fn register_client(&self, name: &str, redirect_uris: &[String]) -> Result<String> {
        let id = token()?;
        let now = now_ms();
        let db = self.db();
        db.execute("DELETE FROM clients WHERE created_ms < ?1 AND id NOT IN (SELECT client_id FROM grants)", [now - UNUSED_CLIENT_MS])?;
        let uris = serde_json::to_string(redirect_uris).map_err(|e| Error::Store(e.to_string()))?;
        db.execute("INSERT INTO clients (id, name, redirect_uris, created_ms) VALUES (?1, ?2, ?3, ?4)", params![id, name, uris, now])?;
        Ok(id)
    }

    pub fn client(&self, id: &str) -> Result<Option<Client>> {
        let row: Option<(String, String)> =
            self.db().query_row("SELECT name, redirect_uris FROM clients WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        Ok(row.map(|(name, uris)| Client { id: id.into(), name, redirect_uris: serde_json::from_str(&uris).unwrap_or_default() }))
    }

    /// Makes the authorization code of a user for a client. `name` is the name of the connection.
    pub fn new_code(&self, user_id: &str, client_id: &str, redirect_uri: &str, challenge: &str, scope: &str, name: &str) -> Result<String> {
        let code = token()?;
        let now = now_ms();
        let db = self.db();
        // An old code stays for one day, so that a second use of it revokes its grant.
        db.execute("DELETE FROM auth_codes WHERE expires_ms < ?1", [now - UNUSED_CLIENT_MS])?;
        db.execute(
            "INSERT INTO auth_codes (hash, user_id, client_id, redirect_uri, challenge, scope, name, expires_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![digest(&code), user_id, client_id, redirect_uri, challenge, scope, name, now + CODE_SECONDS * 1000],
        )?;
        Ok(code)
    }

    /// Changes an authorization code into the tokens of a new grant. A code works one time: a
    /// second use revokes the grant of the first use.
    pub fn exchange_code(&self, code: &str, client_id: &str, redirect_uri: &str, verifier: &str) -> std::result::Result<Tokens, TokenError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let hash = digest(code);
        type Row = (String, String, String, String, String, String, i64, Option<String>);
        let row: Option<Row> = tx
            .query_row(
                "SELECT user_id, client_id, redirect_uri, challenge, scope, name, expires_ms, grant_id FROM auth_codes WHERE hash = ?1",
                [&hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
            )
            .optional()?;
        let Some((user_id, code_client, code_redirect, code_challenge, scope, name, expires, used)) = row else {
            return Err(TokenError::InvalidGrant("unknown code"));
        };
        if let Some(grant_id) = used {
            revoke(&tx, &grant_id)?;
            tx.commit()?;
            return Err(TokenError::InvalidGrant("code used a second time: grant revoked"));
        }
        let now = now_ms();
        let proof = bool::from(subtle::ConstantTimeEq::ct_eq(challenge(verifier).as_bytes(), code_challenge.as_bytes()));
        let wrong = if expires <= now {
            Some("code expired")
        } else if code_client != client_id {
            Some("code of a different client")
        } else if code_redirect != redirect_uri {
            Some("different redirect address")
        } else if !proof {
            Some("PKCE verifier does not match")
        } else if !user_active(&tx, &user_id)? {
            Some("account locked")
        } else {
            None
        };
        if let Some(why) = wrong {
            tx.execute("DELETE FROM auth_codes WHERE hash = ?1", [&hash])?;
            tx.commit()?;
            return Err(TokenError::InvalidGrant(why));
        }
        let grant_id = token()?;
        tx.execute(
            "INSERT INTO grants (id, user_id, client_id, name, scope, created_ms, last_used_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![grant_id, user_id, client_id, name, scope, now],
        )?;
        tx.execute("UPDATE auth_codes SET grant_id = ?1 WHERE hash = ?2", params![grant_id, hash])?;
        let tokens = issue(&tx, &grant_id, &scope)?;
        tx.commit()?;
        Ok(tokens)
    }

    /// Changes a refresh token into new tokens. The old refresh token is used then: a second
    /// use of it revokes the grant, because one of the two users stole it.
    pub fn refresh(&self, refresh_token: &str, client_id: &str) -> std::result::Result<Tokens, TokenError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let hash = digest(refresh_token);
        type Row = (String, i64, Option<i64>, String, String, String, Option<i64>);
        let row: Option<Row> = tx
            .query_row(
                "SELECT t.grant_id, t.expires_ms, t.used_ms, g.client_id, g.user_id, g.scope, g.revoked_ms
                 FROM tokens t JOIN grants g ON g.id = t.grant_id WHERE t.hash = ?1 AND t.kind = 'refresh'",
                [&hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .optional()?;
        let Some((grant_id, expires, used, grant_client, user_id, scope, revoked)) = row else {
            return Err(TokenError::InvalidGrant("unknown refresh token"));
        };
        if grant_client != client_id {
            return Err(TokenError::InvalidGrant("refresh token of a different client"));
        }
        if used.is_some() {
            revoke(&tx, &grant_id)?;
            tx.commit()?;
            return Err(TokenError::InvalidGrant("refresh token used a second time: grant revoked"));
        }
        let now = now_ms();
        if revoked.is_some() {
            return Err(TokenError::InvalidGrant("grant revoked"));
        }
        if expires <= now {
            return Err(TokenError::InvalidGrant("refresh token expired"));
        }
        if !user_active(&tx, &user_id)? {
            return Err(TokenError::InvalidGrant("account locked"));
        }
        tx.execute("UPDATE tokens SET used_ms = ?1 WHERE hash = ?2", params![now, hash])?;
        let tokens = issue(&tx, &grant_id, &scope)?;
        tx.commit()?;
        Ok(tokens)
    }

    /// Revokes the grant of an access token or a refresh token. True if there was one.
    pub fn revoke_token(&self, any_token: &str) -> Result<bool> {
        let db = self.db();
        let grant: Option<String> = db.query_row("SELECT grant_id FROM tokens WHERE hash = ?1", [digest(any_token)], |r| r.get(0)).optional()?;
        let Some(grant) = grant else { return Ok(false) };
        revoke(&db, &grant)?;
        Ok(true)
    }

    /// Revokes one grant of a user. False if the user has no such grant.
    pub fn revoke_grant(&self, user_id: &str, grant_id: &str) -> Result<bool> {
        let db = self.db();
        let own: Option<String> =
            db.query_row("SELECT id FROM grants WHERE id = ?1 AND user_id = ?2 AND revoked_ms IS NULL", params![grant_id, user_id], |r| r.get(0)).optional()?;
        if own.is_none() {
            return Ok(false);
        }
        revoke(&db, grant_id)?;
        Ok(true)
    }

    /// The grants of a user that are not revoked, the newest first.
    pub fn grants(&self, user_id: &str) -> Result<Vec<Grant>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {GRANT_COLUMNS} FROM grants g WHERE g.user_id = ?1 AND g.revoked_ms IS NULL ORDER BY g.created_ms DESC, g.id"))?;
        let rows = q.query_map([user_id], grant_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The user and the grant of an access token. None: the token is wrong or old, the grant
    /// is revoked, or the account is locked.
    pub fn bearer(&self, access_token: &str) -> Result<Option<Bearer>> {
        let db = self.db();
        let grant = db
            .query_row(
                &format!(
                    "SELECT {GRANT_COLUMNS} FROM tokens t JOIN grants g ON g.id = t.grant_id
                     WHERE t.hash = ?1 AND t.kind = 'access' AND t.expires_ms > ?2 AND g.revoked_ms IS NULL"
                ),
                params![digest(access_token), now_ms()],
                grant_row,
            )
            .optional()?;
        let Some(grant) = grant else { return Ok(None) };
        let user = db
            .query_row("SELECT id, name, admin, locked FROM users WHERE id = ?1 AND locked = 0", [&grant.user_id], |r| {
                Ok(User { id: r.get(0)?, name: r.get(1)?, admin: r.get(2)?, locked: r.get(3)? })
            })
            .optional()?;
        Ok(user.map(|user| Bearer { user, grant }))
    }
}

/// The routes of the authorization server. The first group answers scripts of each origin: its
/// clients are public and send no cookie.
pub fn routes() -> Router<AppState> {
    use tower_http::cors::{Any, CorsLayer};
    let open = Router::new()
        .route("/.well-known/oauth-authorization-server", get(server_metadata))
        .route("/.well-known/oauth-protected-resource", get(resource_metadata))
        .route("/oauth/register", post(register))
        .route("/oauth/token", post(token_endpoint))
        .route("/oauth/revoke", post(revoke_endpoint))
        .layer(CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any));
    Router::new().route("/oauth/authorize", get(authorize_page).post(authorize_decision)).route("/v1/account", get(account)).merge(open)
}

/// The user and the grant of the access token of a request, or the answer 401 that tells a
/// client where the metadata is.
pub fn bearer(state: &AppState, headers: &HeaderMap) -> std::result::Result<Bearer, Response> {
    let token = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ").or(v.strip_prefix("bearer ")));
    match token.map(|t| state.store.bearer(t.trim())) {
        // A token of an MCP endpoint works only at its endpoint (F035).
        Some(Ok(Some(bearer))) if !crate::mcp::is_account(&bearer.grant.scope) => {
            Err((StatusCode::FORBIDDEN, Json(json!({ "error": "insufficient_scope", "error_description": "the token is for an MCP endpoint" }))).into_response())
        }
        Some(Ok(Some(bearer))) => {
            // Each request of a device is one request of the connection log (F063).
            if let Some(addr) = crate::connections::client() {
                use crate::connections::{Kind, Seen};
                crate::connections::seen(state, Seen { user_id: &bearer.user.id, kind: Kind::Device, source: &bearer.grant.id, name: &bearer.grant.name, addr, how: "oauth", connect: false });
            }
            Ok(bearer)
        }
        Some(Err(e)) => Err(web::AppError::from(e).into_response()),
        _ => {
            let challenge = format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource\"", state.origin);
            let mut res = (StatusCode::UNAUTHORIZED, Json(json!({ "error": "invalid_token" }))).into_response();
            if let Ok(v) = HeaderValue::from_str(&challenge) {
                res.headers_mut().insert(header::WWW_AUTHENTICATE, v);
            }
            Err(res)
        }
    }
}

async fn server_metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    let o = &state.origin;
    Json(json!({
        "issuer": o,
        "authorization_endpoint": format!("{o}/oauth/authorize"),
        "token_endpoint": format!("{o}/oauth/token"),
        "registration_endpoint": format!("{o}/oauth/register"),
        "revocation_endpoint": format!("{o}/oauth/revoke"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": [SCOPE_ACCOUNT, "mcp"],
        "authorization_response_iss_parameter_supported": true,
    }))
}

async fn resource_metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "resource": state.origin,
        "authorization_servers": [state.origin],
        "bearer_methods_supported": ["header"],
        "scopes_supported": [SCOPE_ACCOUNT],
    }))
}

fn oauth_error(status: StatusCode, error: &str, description: &str) -> Response {
    let mut res = (status, Json(json!({ "error": error, "error_description": description }))).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

#[derive(Deserialize)]
struct Registration {
    client_name: Option<String>,
    #[serde(default)]
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
    #[serde(default)]
    grant_types: Vec<String>,
}

/// A client registers itself (RFC 7591). Each client is public: it has no secret, and PKCE
/// protects its code.
async fn register(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, Json(req): Json<Registration>) -> Web {
    let bad = |text: &str| Ok(oauth_error(StatusCode::BAD_REQUEST, "invalid_client_metadata", text));
    if req.redirect_uris.is_empty() || req.redirect_uris.len() > 10 || !req.redirect_uris.iter().all(|u| u.len() <= 2000 && valid_redirect(u)) {
        return Ok(oauth_error(StatusCode::BAD_REQUEST, "invalid_redirect_uri", "give 1 to 10 redirect addresses with HTTPS, with HTTP on a loopback address, or chaoz://callback"));
    }
    if req.token_endpoint_auth_method.as_deref().is_some_and(|m| m != "none") {
        return bad("only the method none: a client has no secret");
    }
    if req.grant_types.iter().any(|g| g != "authorization_code" && g != "refresh_token") {
        return bad("only the grant types authorization_code and refresh_token");
    }
    let name: String = req.client_name.unwrap_or_default().chars().filter(|c| !c.is_control()).take(80).collect();
    let name = if name.trim().is_empty() { "Client with no name".to_string() } else { name.trim().to_string() };
    let id = state.store.register_client(&name, &req.redirect_uris)?;
    state.store.audit("server", &addr.0.to_string(), "client_registered", &name)?;
    let body = json!({
        "client_id": id,
        "client_name": name,
        "redirect_uris": req.redirect_uris,
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    Ok((StatusCode::CREATED, Json(body)).into_response())
}

/// The parameters of an authorization request, and of the form of the consent page.
#[derive(Deserialize, Default)]
struct Authorize {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    state: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
    csrf: Option<String>,
    decision: Option<String>,
    name: Option<String>,
}

/// A request that the server checked.
struct Checked {
    client: Client,
    redirect_uri: String,
    challenge: String,
    scope: String,
}

/// Sends the browser back to the client, with a code or with an error.
fn back(state: &AppState, redirect_uri: &str, client_state: Option<&str>, pairs: &[(&str, &str)]) -> Response {
    let Ok(mut url) = Url::parse(redirect_uri) else {
        return web::message(StatusCode::BAD_REQUEST, "The request is not valid", "The redirect address is not valid.");
    };
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
        if let Some(s) = client_state {
            q.append_pair("state", s);
        }
        q.append_pair("iss", &state.origin);
    }
    web::see_other(url.as_str())
}

/// Puts a refused OAuth request into the audit log (F108). An error of the log does not change
/// the answer to the client.
fn refused(state: &AppState, addr: &str, action: &str, detail: &str) {
    let _ = state.store.audit("server", addr, action, detail);
}

/// Checks an authorization request. The client and the redirect address come first: if one of
/// them is wrong, the browser stays here. Each other error goes back to the client. Each refusal
/// goes into the audit log as authorize_refused (F108).
fn check(state: &AppState, addr: &str, p: &Authorize) -> std::result::Result<Checked, Response> {
    let client_text = p.client_id.as_deref().unwrap_or("-").chars().take(64).collect::<String>();
    let stay = |text: &str| {
        refused(state, addr, "authorize_refused", &format!("client {client_text}: {text}"));
        web::message(StatusCode::BAD_REQUEST, "The request is not valid", text)
    };
    let client = match p.client_id.as_deref().map(|id| state.store.client(id)) {
        Some(Ok(Some(c))) => c,
        Some(Err(e)) => return Err(web::AppError::from(e).into_response()),
        _ => return Err(stay("The server does not know this client. Connect the client again.")),
    };
    let Some(redirect_uri) = p.redirect_uri.clone().filter(|u| redirect_matches(&client.redirect_uris, u)) else {
        return Err(stay("The client did not register this redirect address."));
    };
    let fail = |error: &str, text: &str| {
        refused(state, addr, "authorize_refused", &format!("{}: {error}: {text}", client.name));
        back(state, &redirect_uri, p.state.as_deref(), &[("error", error), ("error_description", text)])
    };
    if p.response_type.as_deref() != Some("code") {
        return Err(fail("unsupported_response_type", "only the response type code"));
    }
    let challenge = p.code_challenge.clone().unwrap_or_default();
    if p.code_challenge_method.as_deref() != Some("S256") || !(43..=128).contains(&challenge.len()) {
        return Err(fail("invalid_request", "PKCE with the method S256 is necessary"));
    }
    if p.resource.as_deref().is_some_and(|r| !r.starts_with(&state.origin)) {
        return Err(fail("invalid_target", "the resource is not on this server"));
    }
    // An agent asks for one MCP endpoint (F035): by its address as the resource, or by the scope.
    if let Some(scope) = crate::mcp::oauth_scope(&state.origin, p.resource.as_deref(), p.scope.as_deref()) {
        let id = &scope["mcp:".len()..];
        return match state.store.endpoint(id) {
            Ok(Some(e)) if e.live(crate::store::now_ms()) => Ok(Checked { client, redirect_uri, challenge, scope }),
            Ok(_) => Err(fail("invalid_target", "the endpoint does not exist or is off")),
            Err(e) => Err(web::AppError::from(e).into_response()),
        };
    }
    let scope = p.scope.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(SCOPE_ACCOUNT);
    if scope != SCOPE_ACCOUNT {
        return Err(fail("invalid_scope", "only the scope account, or an MCP endpoint of this server"));
    }
    Ok(Checked { client, redirect_uri, challenge, scope: scope.into() })
}

/// The consent page. A user who is not signed in goes to the sign-in page first.
async fn authorize_page(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, uri: axum::http::Uri, Query(p): Query<Authorize>) -> Web {
    let c = match check(&state, &addr.0.to_string(), &p) {
        Ok(c) => c,
        Err(res) => return Ok(res),
    };
    let Some(session) = web::session(&state, &headers)? else {
        let here = uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/account");
        return Ok(web::see_other(&format!("/login?next={}", web::query_value(here))));
    };
    let host = if c.redirect_uri == APP_CALLBACK {
        "the chaoz app".to_string()
    } else {
        Url::parse(&c.redirect_uri).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()
    };
    let endpoint = match c.scope.strip_prefix("mcp:") {
        Some(id) => match state.store.endpoint(id)? {
            Some(e) if e.owner == session.user.id => Some(e),
            _ => return Ok(web::message(StatusCode::FORBIDDEN, "Not your endpoint", "The account that is signed in does not have this AI endpoint.")),
        },
        None => None,
    };
    let mut hidden = String::new();
    for (k, v) in [
        ("response_type", Some("code")),
        ("client_id", Some(c.client.id.as_str())),
        ("redirect_uri", Some(c.redirect_uri.as_str())),
        ("code_challenge", Some(c.challenge.as_str())),
        ("code_challenge_method", Some("S256")),
        ("scope", Some(c.scope.as_str())),
        ("state", p.state.as_deref()),
        ("resource", p.resource.as_deref()),
        ("csrf", Some(session.csrf.as_str())),
    ] {
        if let Some(v) = v {
            hidden.push_str(&format!("<input type=\"hidden\" name=\"{k}\" value=\"{}\">", esc(v)));
        }
    }
    let access = match &endpoint {
        Some(e) => format!(
            "The client can then use the AI endpoint <strong>{}</strong>: {}. It works until you revoke the connection or turn the endpoint off.",
            esc(&e.name),
            esc(&crate::mcp::describe(e))
        ),
        None => "The client can then read and change all notes of the account, until you revoke the connection.".to_string(),
    };
    let body = format!(
        "<p><strong>{client}</strong> asks for access to the account <strong>{user}</strong>.</p>
<p>After your approval, the browser goes to <strong>{host}</strong>. {access}</p>
<p>Approve only a client that you started yourself.</p>
<form method=\"post\" action=\"/oauth/authorize\">{hidden}
<label>Name of the connection <input name=\"name\" value=\"{client}\" maxlength=\"80\" required></label>
<p class=\"row\"><button name=\"decision\" value=\"allow\">Approve</button> <button name=\"decision\" value=\"deny\" class=\"quiet\">Refuse</button></p>
</form>",
        client = esc(&c.client.name),
        user = esc(&session.user.name),
        host = esc(&host),
    );
    Ok(web::page(StatusCode::OK, "Connect a client", &body))
}

/// The answer of the user on the consent page.
async fn authorize_decision(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(p): Form<Authorize>) -> Web {
    let c = match check(&state, &addr.0.to_string(), &p) {
        Ok(c) => c,
        Err(res) => return Ok(res),
    };
    let Some(session) = web::session(&state, &headers)? else {
        return Ok(web::see_other("/login"));
    };
    if !web::form_ok(&state, &headers, &session, p.csrf.as_deref()) {
        return Ok(web::message(StatusCode::FORBIDDEN, "The form is too old", "Go back, load the page again, and try again."));
    }
    if p.decision.as_deref() != Some("allow") {
        return Ok(back(&state, &c.redirect_uri, p.state.as_deref(), &[("error", "access_denied")]));
    }
    if let Some(id) = c.scope.strip_prefix("mcp:")
        && state.store.endpoint(id)?.is_none_or(|e| e.owner != session.user.id)
    {
        return Ok(web::message(StatusCode::FORBIDDEN, "Not your endpoint", "The account that is signed in does not have this AI endpoint."));
    }
    let name: String = p.name.unwrap_or_default().chars().filter(|ch| !ch.is_control()).take(80).collect();
    let name = if name.trim().is_empty() { c.client.name.clone() } else { name.trim().to_string() };
    let code = state.store.new_code(&session.user.id, &c.client.id, &c.redirect_uri, &c.challenge, &c.scope, &name)?;
    state.store.audit(&session.user.name, &addr.0.to_string(), "connection_approved", &name)?;
    Ok(back(&state, &c.redirect_uri, p.state.as_deref(), &[("code", &code)]))
}

#[derive(Deserialize)]
struct TokenRequest {
    grant_type: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    client_id: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

async fn token_endpoint(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, Form(req): Form<TokenRequest>) -> Web {
    let ip = addr.0.to_string();
    let grant = req.grant_type.as_deref().unwrap_or("-");
    let client_text = req.client_id.as_deref().unwrap_or("-").chars().take(64).collect::<String>();
    // Each refusal goes into the audit log as token_refused, with the reason (F108).
    let refuse = |status: StatusCode, error: &str, text: &str, why: &str| {
        refused(&state, &ip, "token_refused", &format!("{grant}, client {client_text}: {why}"));
        Ok(oauth_error(status, error, text))
    };
    let missing = |name: &str| refuse(StatusCode::BAD_REQUEST, "invalid_request", "a parameter is missing", &format!("no {name}"));
    let Some(client_id) = req.client_id.as_deref() else { return missing("client_id") };
    let result = match req.grant_type.as_deref() {
        Some("authorization_code") => {
            let Some(code) = req.code.as_deref() else { return missing("code") };
            let Some(redirect) = req.redirect_uri.as_deref() else { return missing("redirect_uri") };
            let Some(verifier) = req.code_verifier.as_deref() else { return missing("code_verifier") };
            state.store.exchange_code(code, client_id, redirect, verifier)
        }
        Some("refresh_token") => {
            let Some(refresh) = req.refresh_token.as_deref() else { return missing("refresh_token") };
            state.store.refresh(refresh, client_id)
        }
        _ => return refuse(StatusCode::BAD_REQUEST, "unsupported_grant_type", "only authorization_code and refresh_token", "unsupported grant type"),
    };
    match result {
        Ok(tokens) => {
            // An endpoint grant has the scope mcp:<id>, but the client asked for the scope mcp of
            // the resource metadata, with the endpoint as the resource. The answer gives the scope
            // that the client asked for: a client such as Claude drops a token with a different
            // scope (F108).
            let scope = if tokens.scope.starts_with("mcp:") { "mcp" } else { tokens.scope.as_str() };
            let mut res = Json(json!({
                "access_token": tokens.access,
                "token_type": "Bearer",
                "expires_in": ACCESS_SECONDS,
                "refresh_token": tokens.refresh,
                "scope": scope,
            }))
            .into_response();
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            Ok(res)
        }
        Err(TokenError::InvalidGrant(why)) => refuse(StatusCode::BAD_REQUEST, "invalid_grant", "the code or the token is not valid", why),
        Err(TokenError::Other(e)) => Err(e.into()),
    }
}

#[derive(Deserialize)]
struct RevokeRequest {
    token: Option<String>,
}

/// A client ends its connection (RFC 7009). The answer does not show if the token was valid.
async fn revoke_endpoint(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, Form(req): Form<RevokeRequest>) -> Web {
    if let Some(token) = req.token.as_deref()
        && state.store.revoke_token(token)?
    {
        state.store.audit("server", &addr.0.to_string(), "connection_ended_by_client", "")?;
    }
    Ok(StatusCode::OK.into_response())
}

/// The account and the connection of an access token.
async fn account(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let id = b.user.id.clone();
    let st = state.clone();
    match crate::sync::blocking(move || Ok(crate::sync::usage(&st, &id)?)).await {
        Ok(storage) => Json(json!({
            "name": b.user.name,
            "admin": b.user.admin,
            "connection": { "name": b.grant.name, "scope": b.grant.scope, "created_ms": b.grant.created_ms },
            "storage": storage.json(),
        }))
        .into_response(),
        Err(r) => r.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_address_is_https_or_loopback() {
        for good in ["https://claude.ai/api/mcp/auth_callback", "http://127.0.0.1:4711/callback", "http://localhost/cb", "http://[::1]:9/cb", "chaoz://callback"] {
            assert!(valid_redirect(good), "{good}");
        }
        for bad in ["http://cyberdyne.example/cb", "javascript:alert(1)", "chaoz://other", "chaoz://callback/x", "chaoz://callback?x=1", "chaoz://callback#x", "evil://callback", "https://cyberdyne.example/cb#part", "not an address", "http://127.0.0.1.cyberdyne.example/cb"] {
            assert!(!valid_redirect(bad), "{bad}");
        }
        let registered = vec!["http://127.0.0.1/callback".to_string(), "https://cyberdyne.example/cb".to_string()];
        assert!(redirect_matches(&registered, "http://127.0.0.1:51234/callback"), "the port of a loopback address is free");
        assert!(!redirect_matches(&registered, "http://127.0.0.1:51234/other"));
        assert!(redirect_matches(&registered, "https://cyberdyne.example/cb"));
        assert!(!redirect_matches(&registered, "https://cyberdyne.example:444/cb"));
        assert!(!redirect_matches(&registered, "https://cyberdyne.example/cb?x=1"));
        let app = vec![APP_CALLBACK.to_string()];
        assert!(redirect_matches(&app, "chaoz://callback"));
        assert!(!redirect_matches(&app, "chaoz://callback/x"));
        assert!(!redirect_matches(&registered, "chaoz://callback"), "a client of a loopback address does not get the app redirect");
    }

    #[test]
    fn the_store_keeps_only_hashes_of_codes_and_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path(), &crate::keys::MasterKey::generate().unwrap()).unwrap();
        let signin = crate::accounts::SignIn::Passkey { id: "passkey".into(), data: "{}".into() };
        store.signup("user-1", "alice", None, true, &signin).unwrap();
        let client = store.register_client("Laptop", &["http://127.0.0.1/cb".to_string()]).unwrap();
        let verifier = "v".repeat(43);
        let code = store.new_code("user-1", &client, "http://127.0.0.1/cb", &challenge(&verifier), SCOPE_ACCOUNT, "Laptop").unwrap();
        let tokens = store.exchange_code(&code, &client, "http://127.0.0.1/cb", &verifier).unwrap();
        let column = |sql: &str| -> Vec<String> { store.db().prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect() };
        let kept = [column("SELECT hash FROM tokens"), column("SELECT hash FROM auth_codes")].concat();
        assert_eq!(kept.len(), 3);
        for secret in [&code, &tokens.access, &tokens.refresh] {
            assert!(!kept.contains(secret) && kept.contains(&digest(secret)));
        }
        assert_eq!(store.bearer(&tokens.access).unwrap().unwrap().user.name, "alice");
        assert!(store.bearer(&tokens.refresh).unwrap().is_none(), "a refresh token is no access token");
        assert!(store.bearer(&digest(&tokens.access)).unwrap().is_none(), "the hash of the store is no token");
    }

    #[test]
    fn the_challenge_is_the_example_of_rfc_7636() {
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
