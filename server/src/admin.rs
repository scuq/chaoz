//! The pages of the administrator on /admin (ADR-033): the users with their sessions, their
//! last activity, and their storage, accounts that the administrator turns off and on, the
//! storage limit of each account (F042), the registration, and invites.
//!
//! The admin account has its own cookie, which ends after 30 minutes and goes only to requests
//! from this site. Each request to /admin passes three checks first: the list of permitted
//! networks, the lockout of an address after wrong sign-ins, and a rate limit of its own.

use crate::accounts::{self, ACCOUNT_FREE_TRIES, ADMIN_NAME, Session};
use crate::app::{AppState, ClientAddr, Verdict};
use crate::config::Registration;
use crate::store::{Store, now_ms};
use crate::web::{self, MAX_PASSWORD, MIN_PASSWORD, Step, Web, error_line, esc, message, page, see_other};
use crate::{Result, keys, totp};
use axum::extract::{Form, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use rusqlite::params;
use serde::Deserialize;
use std::time::Instant;

/// The cookie of an admin session. It is not the cookie of a user session.
const COOKIE: &str = "__Host-chaoz-admin";
/// The admin session ends after this time, also with activity.
const SESSION_SECONDS: u32 = 30 * 60;
/// Wrong admin sign-ins count for a lockout if each comes less than this time after the one
/// before.
const LOCKOUT_WINDOW_MS: i64 = 15 * 60 * 1000;
/// The throttle key of the admin account, for the growing delay of ADR-028.
const ACCOUNT_KEY: &str = "admin-account";
/// A user with a session, or with a connection used in this time, shows as signed in.
const ACTIVE_MS: i64 = 15 * 60 * 1000;

const WRONG: &str = "The password or the code is wrong.";

pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/admin", get(overview))
        .route("/admin/connections", get(connections))
        .route("/admin/login", get(login_page).post(login))
        .route("/admin/setup", post(setup))
        .route("/admin/logout", post(logout))
        .route("/admin/users/state", post(user_state))
        .route("/admin/users/limit", post(user_limit))
        .route("/admin/registration", post(registration))
        .route("/admin/invite", post(invite))
        .route_layer(middleware::from_fn_with_state(state, guard))
}

fn lockout_key(addr: &ClientAddr) -> String {
    format!("admin-addr:{}", addr.0)
}

/// The checks before each request to /admin.
async fn guard(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, req: Request, next: Next) -> Response {
    let allow = &state.config.admin_allow;
    if !allow.is_empty() && !allow.iter().any(|n| n.contains(&addr.0)) {
        // The page does not show that /admin is there.
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    match state.store.throttle_wait(&lockout_key(&addr), now_ms()) {
        Ok(0) => {}
        Ok(wait) => {
            let mut res = message(StatusCode::FORBIDDEN, "This address is locked out", &format!("Too many wrong sign-ins came from this address. Try again in {} minutes.", (wait + 59) / 60));
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(wait));
            return res;
        }
        Err(e) => return web::AppError::from(e).into_response(),
    }
    if let Verdict::Limited { first, retry_seconds } = state.admin_limiter.check(addr.0, Instant::now()) {
        if first {
            let _ = state.store.audit("server", &addr.0.to_string(), "admin_rate_limited", "");
        }
        let mut res = (StatusCode::TOO_MANY_REQUESTS, "too many requests").into_response();
        res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(retry_seconds));
        return res;
    }
    let mut res = next.run(req).await;
    res.headers_mut().insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    res
}

// ---- The session ----

fn cookie_value(headers: &HeaderMap) -> Option<&str> {
    headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|pair| {
        let (name, value) = pair.trim().split_once('=')?;
        (name == COOKIE).then_some(value)
    })
}

fn session(state: &AppState, headers: &HeaderMap) -> Result<Option<Session>> {
    match cookie_value(headers) {
        Some(v) => state.store.admin_session(v),
        None => Ok(None),
    }
}

/// The admin session of a form, or the answer that refuses the form.
fn form_session(state: &AppState, headers: &HeaderMap, csrf: &str) -> Result<std::result::Result<Session, Response>> {
    let Some(s) = session(state, headers)? else {
        return Ok(Err(see_other("/admin/login")));
    };
    if !web::form_ok(state, headers, &s, Some(csrf)) {
        return Ok(Err(message(StatusCode::FORBIDDEN, "The request is not valid", "The form does not come from a page of this session.")));
    }
    Ok(Ok(s))
}

fn start_session(state: &AppState, addr: &ClientAddr, user_id: &str, how: &str) -> Web {
    let cookie = state.store.new_session_for(user_id, i64::from(SESSION_SECONDS) * 1000)?;
    state.store.audit(ADMIN_NAME, &addr.0.to_string(), "admin_signed_in", how)?;
    state.store.throttle_clear(&lockout_key(addr))?;
    state.store.throttle_clear(ACCOUNT_KEY)?;
    let mut res = see_other("/admin");
    let text = format!("{COOKIE}={cookie}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age={SESSION_SECONDS}");
    if let Ok(v) = HeaderValue::from_str(&text) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
    Ok(res)
}

// ---- Sign-in ----

fn login_form(status: StatusCode, error: Option<&str>) -> Response {
    let body = format!(
        "{error}<form method=\"post\" action=\"/admin/login\">
<label>Password <input type=\"password\" name=\"password\" autocomplete=\"current-password\" required autofocus></label>
<label>Code of the authenticator app <input name=\"code\" inputmode=\"numeric\" autocomplete=\"one-time-code\" pattern=\"[0-9]{{6}}\">
<small>Leave it empty at the first sign-in with the one-time password.</small></label>
<p><button>Sign in</button></p></form>",
        error = error_line(error)
    );
    page(status, "Administration", &body)
}

async fn login_page(State(state): State<AppState>, headers: HeaderMap) -> Web {
    if session(&state, &headers)?.is_some() {
        return Ok(see_other("/admin"));
    }
    Ok(login_form(StatusCode::OK, None))
}

#[derive(Deserialize)]
struct LoginForm {
    password: String,
    #[serde(default)]
    code: String,
}

/// A wrong sign-in: the delay of the account, and the count of the address for the lockout.
fn failed(state: &AppState, addr: &ClientAddr, now: i64) -> Result<Response> {
    let limits = &state.config.limits;
    let lock_ms = i64::try_from(limits.admin_lockout_seconds).unwrap_or(i64::MAX / 2).saturating_mul(1000);
    state.store.throttle_fail(ACCOUNT_KEY, ACCOUNT_FREE_TRIES, now)?;
    state.store.audit(ADMIN_NAME, &addr.0.to_string(), "admin_sign_in_failed", "")?;
    if state.store.lockout_fail(&lockout_key(addr), limits.admin_failures, LOCKOUT_WINDOW_MS, lock_ms, now)? {
        state.store.audit("server", &addr.0.to_string(), "admin_address_locked_out", &format!("{} seconds", limits.admin_lockout_seconds))?;
    }
    Ok(login_form(StatusCode::UNAUTHORIZED, Some(WRONG)))
}

async fn login(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<LoginForm>) -> Web {
    if !web::origin_ok(&state, &headers) {
        return Ok(message(StatusCode::FORBIDDEN, "The request is not valid", "The form comes from a different site."));
    }
    let now = now_ms();
    let wait = state.store.throttle_wait(ACCOUNT_KEY, now)?;
    if wait > 0 {
        // A try in the time of a delay counts also, so that an attack locks its address out.
        failed(&state, &addr, now)?;
        return Ok(web::too_many(wait));
    }
    let Some((creds, must_change)) = state.store.admin_credentials()? else {
        let password = f.password;
        web::blocking(move || accounts::verify_no_password(&password)).await?;
        return Ok(failed(&state, &addr, now)?);
    };
    let Some(hash) = creds.password_hash.clone() else {
        return Ok(failed(&state, &addr, now)?);
    };
    let password = f.password;
    if !web::blocking(move || accounts::verify_password(&password, &hash)).await? {
        return Ok(failed(&state, &addr, now)?);
    }
    if must_change {
        // The one-time password is right: the administrator sets a password and TOTP now.
        let secret = keys::random::<{ totp::SECRET_LEN }>()?.to_vec();
        let pending = state.pending.put(Step::AdminSetup { secret: secret.clone(), tries: 0 })?;
        state.store.audit(ADMIN_NAME, &addr.0.to_string(), "admin_one_time_password_used", "")?;
        return Ok(setup_page(&state, &pending, &secret, StatusCode::OK, None));
    }
    let Some(secret) = creds.totp_secret else {
        return Ok(failed(&state, &addr, now)?);
    };
    let Some(step) = totp::verify(&secret, &f.code, web::unix_seconds(), creds.totp_step) else {
        return Ok(failed(&state, &addr, now)?);
    };
    state.store.set_totp_step(&creds.user.id, step)?;
    start_session(&state, &addr, &creds.user.id, "password and TOTP")
}

fn setup_page(state: &AppState, pending: &str, secret: &[u8], status: StatusCode, error: Option<&str>) -> Response {
    let body = format!(
        "{error}<p>The one-time password works only once. Set the password of the admin account, and add the account to your authenticator app.</p>
<form method=\"post\" action=\"/admin/setup\"><input type=\"hidden\" name=\"pending\" value=\"{pending}\">
<label>New password <input type=\"password\" name=\"password\" autocomplete=\"new-password\" minlength=\"{MIN_PASSWORD}\" maxlength=\"{MAX_PASSWORD}\" required autofocus>
<small>{MIN_PASSWORD} to {MAX_PASSWORD} characters.</small></label>
<label>New password again <input type=\"password\" name=\"password_again\" autocomplete=\"new-password\" required></label>
{qr}
<p>Secret: <code id=\"totp-secret\" class=\"secret\">{secret}</code></p>
<label>Code of the app, 6 digits <input name=\"code\" inputmode=\"numeric\" autocomplete=\"one-time-code\" pattern=\"[0-9]{{6}}\" required></label>
<p><button>Save and sign in</button></p></form>",
        error = error_line(error),
        pending = esc(pending),
        qr = web::totp_qr(state, ADMIN_NAME, secret),
        secret = totp::secret_text(secret),
    );
    page(status, "Set up the admin account", &body)
}

#[derive(Deserialize)]
struct SetupForm {
    pending: String,
    password: String,
    password_again: String,
    code: String,
}

async fn setup(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<SetupForm>) -> Web {
    if !web::origin_ok(&state, &headers) {
        return Ok(message(StatusCode::FORBIDDEN, "The request is not valid", "The form comes from a different site."));
    }
    let Some(Step::AdminSetup { secret, tries }) = state.pending.take(&f.pending) else {
        return Ok(message(StatusCode::BAD_REQUEST, "Start again", "This step is too old, or it had too many wrong codes. Sign in again with the one-time password."));
    };
    let Some((creds, true)) = state.store.admin_credentials()? else {
        return Ok(see_other("/admin/login"));
    };
    let again = |state: &AppState, text: &str| -> Web {
        if tries >= 4 {
            return Ok(message(StatusCode::BAD_REQUEST, "Start again", "Too many wrong tries. Sign in again with the one-time password."));
        }
        let pending = state.pending.put(Step::AdminSetup { secret: secret.clone(), tries: tries + 1 })?;
        Ok(setup_page(state, &pending, &secret, StatusCode::BAD_REQUEST, Some(text)))
    };
    let count = f.password.chars().count();
    if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&count) {
        return again(&state, &format!("The password must have {MIN_PASSWORD} to {MAX_PASSWORD} characters."));
    }
    if f.password != f.password_again {
        return again(&state, "The two passwords are not the same.");
    }
    let (new, old) = (f.password.clone(), creds.password_hash.clone().unwrap_or_default());
    if web::blocking(move || accounts::verify_password(&new, &old)).await? {
        return again(&state, "The new password must not be the one-time password.");
    }
    let Some(step) = totp::verify(&secret, &f.code, web::unix_seconds(), 0) else {
        return again(&state, "The code is wrong. Type the code that the app shows now.");
    };
    let password = f.password;
    let hash = web::blocking(move || accounts::hash_password(&password)).await??;
    state.store.set_admin_signin(&hash, &secret, step)?;
    state.store.audit(ADMIN_NAME, &addr.0.to_string(), "admin_sign_in_set", "password and TOTP")?;
    start_session(&state, &addr, &creds.user.id, "first sign-in")
}

#[derive(Deserialize)]
struct CsrfForm {
    csrf: String,
}

async fn logout(State(state): State<AppState>, headers: HeaderMap, Form(f): Form<CsrfForm>) -> Web {
    let s = match form_session(&state, &headers, &f.csrf)? {
        Ok(s) => s,
        Err(res) => return Ok(res),
    };
    state.store.end_session(&s.hash)?;
    let mut res = see_other("/admin/login");
    res.headers_mut().append(header::SET_COOKIE, HeaderValue::from_static("__Host-chaoz-admin=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0"));
    Ok(res)
}

// ---- The overview ----

/// One user as the administrator sees it.
pub struct UserRow {
    pub name: String,
    pub id: String,
    pub locked: bool,
    pub created_ms: i64,
    /// Browser sessions that have not ended.
    pub sessions: i64,
    /// Device and agent connections that are not revoked.
    pub connections: i64,
    /// The last use of a connection, in ms. 0: never.
    pub last_used_ms: i64,
    /// The storage limit that the administrator set, in bytes. None: the default.
    pub store_limit: Option<u64>,
}

impl Store {
    /// Each user with no admin right, in the order of the names.
    pub fn admin_users(&self) -> Result<Vec<UserRow>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT u.name, u.id, u.locked, u.created_ms,
                (SELECT count(*) FROM sessions s WHERE s.user_id = u.id AND s.expires_ms > ?1),
                (SELECT count(*) FROM grants g WHERE g.user_id = u.id AND g.revoked_ms IS NULL),
                (SELECT coalesce(max(g.last_used_ms), 0) FROM grants g WHERE g.user_id = u.id),
                u.store_bytes
             FROM users u WHERE u.admin = 0 ORDER BY u.name",
        )?;
        let rows = q.query_map(params![now_ms()], |r| {
            Ok(UserRow {
                name: r.get(0)?,
                id: r.get(1)?,
                locked: r.get(2)?,
                created_ms: r.get(3)?,
                sessions: r.get(4)?,
                connections: r.get(5)?,
                last_used_ms: r.get(6)?,
                store_limit: r.get::<_, Option<i64>>(7)?.map(|b| b.max(0) as u64),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Bytes as text for people: B, KiB, MiB, or GiB.
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[unit]) }
}

/// A size that the administrator types: a number of bytes, or a number with B, KiB, MiB, GiB,
/// or TiB. The space before the unit, the case, and KB, MB, GB, and TB for the binary units
/// are free. None for text that is not a size.
pub fn parse_size(text: &str) -> Option<u64> {
    let t = text.trim();
    let split = t.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(t.len());
    let (number, unit) = (t[..split].trim(), t[split..].trim().to_ascii_lowercase());
    let shift = match unit.as_str() {
        "" | "b" => 0,
        "k" | "kb" | "kib" => 10,
        "m" | "mb" | "mib" => 20,
        "g" | "gb" | "gib" => 30,
        "t" | "tb" | "tib" => 40,
        _ => return None,
    };
    let value: f64 = number.parse().ok()?;
    let bytes = value * (1u64 << shift) as f64;
    (value.is_finite() && value >= 0.0 && bytes < u64::MAX as f64).then_some(bytes.round() as u64)
}

async fn overview(State(state): State<AppState>, headers: HeaderMap) -> Web {
    let Some(s) = session(&state, &headers)? else {
        return Ok(see_other("/admin/login"));
    };
    let csrf = esc(&s.csrf);
    let now = now_ms();
    let current = state.registration()?;
    let options: String = [Registration::Open, Registration::Invite, Registration::Closed]
        .iter()
        .map(|r| format!("<option value=\"{v}\"{sel}>{v}</option>", v = r.as_str(), sel = if *r == current { " selected" } else { "" }))
        .collect();
    let users = state.store.admin_users()?;
    let default_limit = state.config.limits.store_bytes;
    let mut rows = String::new();
    for u in &users {
        let bytes = state.stores.size(&u.id)? + state.store.attachment_bytes(&u.id)?;
        let limit = u.store_limit.unwrap_or(default_limit);
        let active = u.sessions > 0 || (u.last_used_ms > 0 && now - u.last_used_ms < ACTIVE_MS);
        let (label, value, button) = if u.locked { ("off", "on", "Turn on") } else { ("on", "off", "Turn off") };
        rows.push_str(&format!(
            "<tr data-user=\"{name}\"><td><a href=\"/admin/connections?user={link}&amp;days=30\" title=\"Connections\">{name}</a></td><td>{label}</td><td>{active}</td><td>{sessions}</td><td>{connections}</td><td>{last}</td><td class=\"num\">{size} of {limit}</td>\
<td><form method=\"post\" action=\"/admin/users/limit\" class=\"inline\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"name\" value=\"{name}\">\
<input name=\"limit\" value=\"{set}\" placeholder=\"default\" size=\"8\" aria-label=\"Storage limit of {name}\"><button>Set</button></form></td><td>{created}</td>\
<td><form method=\"post\" action=\"/admin/users/state\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"name\" value=\"{name}\">\
<input type=\"hidden\" name=\"state\" value=\"{value}\"><button>{button}</button></form></td></tr>\n",
            name = esc(&u.name),
            link = esc(&urlencode(&u.name)),
            active = if active { "yes" } else { "no" },
            sessions = u.sessions,
            connections = u.connections,
            last = if u.last_used_ms > 0 { web::time_text(u.last_used_ms) } else { "never".into() },
            size = size_text(bytes),
            limit = size_text(limit),
            set = u.store_limit.map(size_text).unwrap_or_default(),
            created = web::time_text(u.created_ms),
        ));
    }
    let body = format!(
        "<p>Signed in as <strong>{ADMIN_NAME}</strong>. The session ends after 30 minutes.</p>
<form method=\"post\" action=\"/admin/logout\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><button>Sign out</button></form>
<h2>Registration</h2>
<form method=\"post\" action=\"/admin/registration\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\">
<label>Who can make an account <select name=\"mode\" id=\"registration\">{options}</select></label>
<small>Open: each visitor. Invite: each person with an invite link. Closed: no one.</small>
<p><button>Save</button></p></form>
<form method=\"post\" action=\"/admin/invite\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><button>Make an invite link</button></form>
<h2>Users</h2>
<p id=\"total\">{count} users. Storage of all users: {total}. <a href=\"/admin/connections\">Connections of the users and their agents</a></p>
<p>Signed in: a browser session, or a connection used in the last 15 minutes. Limit: the storage limit of the account, for example 2 GiB. Empty: the default, {default}.</p>
<table class=\"wide\"><thead><tr><th>Name</th><th>Account</th><th>Signed in</th><th>Sessions</th><th>Connections</th><th>Last connection</th><th>Storage</th><th>Limit</th><th>Created</th><th></th></tr></thead>
<tbody>
{rows}</tbody></table>",
        count = users.len(),
        total = match (crate::sync::total_used(&state)?, state.config.limits.total_bytes) {
            (used, 0) => format!("{}, with no total limit", size_text(used)),
            (used, max) => format!("{} of {}", size_text(used), size_text(max)),
        },
        default = size_text(default_limit),
    );
    Ok(page(StatusCode::OK, "Administration", &body))
}

// ---- The connection log (F063) ----

#[derive(Deserialize, Default)]
struct ConnectionQuery {
    #[serde(default)]
    user: String,
    #[serde(default)]
    kind: String,
    days: Option<i64>,
}

/// From where and how often each user, device, and agent connected: the rows of the connection
/// log, the totals of each user, and the failed sign-ins. No content of a note.
async fn connections(State(state): State<AppState>, headers: HeaderMap, axum::extract::Query(q): axum::extract::Query<ConnectionQuery>) -> Web {
    if session(&state, &headers)?.is_none() {
        return Ok(see_other("/admin/login"));
    }
    let days = q.days.unwrap_or(7).clamp(1, 366);
    let user = Some(q.user.trim()).filter(|u| !u.is_empty());
    let kind = Some(q.kind.as_str()).filter(|k| ["web", "device", "agent"].contains(k));
    let rows = state.store.connections(days, user, kind, 2000)?;
    // The totals of each user: the addresses, the connects, and the requests.
    let mut totals: Vec<(String, std::collections::BTreeSet<String>, i64, i64)> = Vec::new();
    for r in &rows {
        let i = match totals.iter().position(|t| t.0 == r.user) {
            Some(i) => i,
            None => {
                totals.push((r.user.clone(), Default::default(), 0, 0));
                totals.len() - 1
            }
        };
        totals[i].1.insert(r.addr.clone());
        totals[i].2 += r.connects;
        totals[i].3 += r.requests;
    }
    let total_rows: String = totals
        .iter()
        .map(|(u, addrs, c, r)| format!("<tr><td><a href=\"/admin/connections?user={q}&amp;days={days}\">{n}</a></td><td class=\"num\">{a}</td><td class=\"num\">{c}</td><td class=\"num\">{r}</td></tr>\n", q = esc(&urlencode(u)), n = esc(u), a = addrs.len()))
        .collect();
    let log_rows: String = rows
        .iter()
        .map(|r| {
            format!(
                "<tr data-kind=\"{kind}\"><td>{day}</td><td>{user}</td><td>{kind}</td><td>{name}</td><td>{how}</td><td>{addr}</td><td class=\"num\">{c}</td><td class=\"num\">{q}</td><td>{first}</td><td>{last}</td></tr>\n",
                day = crate::connections::day_text(r.day),
                user = esc(&r.user),
                kind = esc(&r.kind),
                name = esc(if r.name.is_empty() { "-" } else { &r.name }),
                how = esc(&r.how),
                addr = esc(&r.addr),
                c = r.connects,
                q = r.requests,
                first = web::time_text(r.first_ms),
                last = web::time_text(r.last_ms),
            )
        })
        .collect();
    let failed = state.store.audit_since(&["sign_in_failed", "token_refused", "authorize_refused", "mcp_token_refused", "admin_sign_in_failed"], now_ms() - days * 24 * 3600 * 1000, 200)?;
    let failed_rows: String = failed
        .iter()
        .map(|e| format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n", web::time_text(e.at_ms), esc(&e.action), esc(&e.actor), esc(&e.addr)))
        .collect();
    let option = |v: &str, label: &str, cur: &str| format!("<option value=\"{v}\"{}>{label}</option>", if v == cur { " selected" } else { "" });
    let kinds = [("", "All"), ("web", "Web sign-ins"), ("device", "Devices"), ("agent", "AI agents")].iter().map(|(v, l)| option(v, l, &q.kind)).collect::<String>();
    let periods = [7, 30, 90].iter().map(|d| option(&d.to_string(), &format!("{d} days"), &days.to_string())).collect::<String>();
    let keep = match state.config.connection_log_days {
        0 => "The server keeps no connection log (connection_log_days is 0).".to_string(),
        d => format!("The server keeps the log for {d} days."),
    };
    let body = format!(
        "<p><a href=\"/admin\">Back to the users</a></p>
<p>From where and how often the users, their devices, and their AI agents connect. A row is one day, user, kind, connection, way of sign-in, and address. The log holds no content of a note and no tool call. Days in UTC. {keep}</p>
<form method=\"get\" action=\"/admin/connections\"><label>User <input name=\"user\" value=\"{user}\" size=\"12\"></label>
<label>Kind <select name=\"kind\">{kinds}</select></label> <label>Period <select name=\"days\">{periods}</select></label> <button>Show</button></form>
<h2>Users</h2>
<table><thead><tr><th>User</th><th>Addresses</th><th>Connects</th><th>Requests</th></tr></thead><tbody id=\"totals\">
{total_rows}</tbody></table>
<h2>Connections</h2>
<p>Connects: web sign-ins, live channels of devices, and the start of an AI agent. Requests: the sync requests of devices and the messages of agents.</p>
<table class=\"wide\"><thead><tr><th>Day</th><th>User</th><th>Kind</th><th>Name</th><th>Sign-in</th><th>Address</th><th>Connects</th><th>Requests</th><th>First</th><th>Last</th></tr></thead>
<tbody id=\"connections\">
{log_rows}</tbody></table>
<h2>Failed sign-ins</h2>
<table><thead><tr><th>Time</th><th>What</th><th>Name</th><th>Address</th></tr></thead><tbody id=\"failed\">
{failed_rows}</tbody></table>",
        user = esc(q.user.trim()),
    );
    Ok(page(StatusCode::OK, "Connections", &body))
}

/// The text for a query parameter of a link.
fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// ---- Actions ----

#[derive(Deserialize)]
struct StateForm {
    csrf: String,
    name: String,
    state: String,
}

async fn user_state(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<StateForm>) -> Web {
    if let Err(res) = form_session(&state, &headers, &f.csrf)? {
        return Ok(res);
    }
    let locked = match f.state.as_str() {
        "off" => true,
        "on" => false,
        _ => return Ok(message(StatusCode::BAD_REQUEST, "The request is not valid", "The state must be on or off.")),
    };
    if !state.store.set_locked(&f.name, locked)? {
        return Ok(message(StatusCode::NOT_FOUND, "No such user", "No user has this name."));
    }
    let action = if locked { "account_locked" } else { "account_unlocked" };
    state.store.audit(&f.name, &addr.0.to_string(), action, "by the administrator")?;
    Ok(see_other("/admin"))
}

#[derive(Deserialize)]
struct LimitForm {
    csrf: String,
    name: String,
    limit: String,
}

async fn user_limit(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<LimitForm>) -> Web {
    if let Err(res) = form_session(&state, &headers, &f.csrf)? {
        return Ok(res);
    }
    let limit = match f.limit.trim() {
        "" | "default" => None,
        text => match parse_size(text) {
            Some(b) => Some(b),
            None => return Ok(message(StatusCode::BAD_REQUEST, "The request is not valid", "The limit must be a size, for example 500 MiB or 2 GiB, or empty for the default.")),
        },
    };
    if !state.store.set_store_limit(&f.name, limit)? {
        return Ok(message(StatusCode::NOT_FOUND, "No such user", "No user has this name."));
    }
    let detail = limit.map_or_else(|| "default".to_string(), |b| format!("{b} bytes"));
    state.store.audit(&f.name, &addr.0.to_string(), "store_limit_set", &detail)?;
    Ok(see_other("/admin"))
}

#[derive(Deserialize)]
struct RegistrationForm {
    csrf: String,
    mode: String,
}

async fn registration(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<RegistrationForm>) -> Web {
    if let Err(res) = form_session(&state, &headers, &f.csrf)? {
        return Ok(res);
    }
    let Some(mode) = Registration::parse(&f.mode) else {
        return Ok(message(StatusCode::BAD_REQUEST, "The request is not valid", "The registration must be open, invite, or closed."));
    };
    state.store.set_registration(mode)?;
    state.store.audit(ADMIN_NAME, &addr.0.to_string(), "registration_set", mode.as_str())?;
    Ok(see_other("/admin"))
}

async fn invite(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<CsrfForm>) -> Web {
    if let Err(res) = form_session(&state, &headers, &f.csrf)? {
        return Ok(res);
    }
    let code = state.store.new_invite(None, web::DEFAULT_INVITE_DAYS)?;
    state.store.audit(ADMIN_NAME, &addr.0.to_string(), "invite_made", "")?;
    let link = web::invite_link(&state.origin, &code);
    let body = format!(
        "<p>Send this link to one person. It makes one account and is valid for {days} days.</p>
<p><code id=\"invite-link\">{link}</code></p>
<p><a href=\"/admin\">Back to the administration</a></p>",
        days = web::DEFAULT_INVITE_DAYS,
        link = esc(&link),
    );
    Ok(page(StatusCode::OK, "Invite link", &body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_text_for_people() {
        assert_eq!(size_text(0), "0 B");
        assert_eq!(size_text(1023), "1023 B");
        assert_eq!(size_text(1536), "1.5 KiB");
        assert_eq!(size_text(5 << 30), "5.0 GiB");
    }

    #[test]
    fn sizes_that_the_administrator_types() {
        assert_eq!(parse_size("1048576"), Some(1 << 20));
        assert_eq!(parse_size("2 GiB"), Some(2 << 30));
        assert_eq!(parse_size("500MiB"), Some(500 << 20));
        assert_eq!(parse_size("1.5 gb"), Some(3 << 29));
        assert_eq!(parse_size(" 10 k "), Some(10 << 10));
        assert_eq!(parse_size(&size_text(3 << 30)), Some(3 << 30));
        for bad in ["", "GiB", "-1 GiB", "2 PB", "two", "1e400"] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
    }
}
