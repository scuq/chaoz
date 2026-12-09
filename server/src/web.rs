//! The pages of the server (ADR-028): make an account, sign in with a password and a TOTP code
//! or with a passkey, and the account page with the devices and the agent connections.
//!
//! The password steps are plain forms. The passkey steps need the script of the page. No
//! answer of a sign-in shows if an account exists.

use crate::accounts::{self, ACCOUNT_FREE_TRIES, ADDR_FREE_TRIES, Credentials, Session, SignIn, SignupError, User};
use crate::app::{AppState, ClientAddr};
use crate::config::Registration;
use crate::store::now_ms;
use crate::{Error, Result, keys, totp};
use axum::extract::{Form, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use data_encoding::{BASE64, BASE64URL_NOPAD};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential, Uuid,
};

/// The cookie of a session. The prefix makes the browser keep it for this host and HTTPS only.
const COOKIE: &str = "__Host-chaoz";
const SESSION_SECONDS: u32 = 12 * 3600;
/// A step that the user did not finish goes after this time.
const PENDING_TIME: Duration = Duration::from_secs(600);
const MAX_PENDING: usize = 10_000;
pub(crate) const MIN_PASSWORD: usize = 12;
pub(crate) const MAX_PASSWORD: usize = 200;
const INVITE_DAYS: u32 = 7;

const WRONG: &str = "The name, the password, or the code is wrong.";

/// The answer of a handler: a page, or an error of the server.
pub type Web = std::result::Result<Response, AppError>;

/// An error of the server in a handler. The client gets no detail.
pub struct AppError(Error);

impl<E: Into<Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        eprintln!("chaoz-server: {}", self.0);
        message(StatusCode::INTERNAL_SERVER_ERROR, "The server has an error", "Try again later.")
    }
}

/// A step of a registration or a sign-in that waits for the answer of the user.
pub enum Step {
    /// The user has the TOTP secret and must prove it with a code.
    Totp { user_id: String, name: String, invite: Option<String>, password_hash: String, secret: Vec<u8>, tries: u8 },
    /// The browser makes the first passkey of an account.
    PasskeyNew { user_id: String, name: String, invite: Option<String>, state: PasskeyRegistration },
    /// The browser makes one more passkey for an account.
    PasskeyAdd { user_id: String, state: PasskeyRegistration },
    PasskeyLogin { state: DiscoverableAuthentication },
    /// The admin account signed in with its one-time password and must set a new password and
    /// a TOTP secret (ADR-033).
    AdminSetup { secret: Vec<u8>, tries: u8 },
}

/// The steps that wait, in memory. A restart of the server ends them.
#[derive(Default)]
pub struct Pending {
    steps: Mutex<HashMap<String, (Instant, Step)>>,
}

impl Pending {
    pub(crate) fn put(&self, step: Step) -> Result<String> {
        let id = accounts::token()?;
        let mut steps = self.steps.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        steps.retain(|_, (at, _)| now.duration_since(*at) < PENDING_TIME);
        if steps.len() >= MAX_PENDING {
            return Err(Error::Store("too many sign-in steps wait at the same time".into()));
        }
        steps.insert(id.clone(), (now, step));
        Ok(id)
    }

    pub(crate) fn take(&self, id: &str) -> Option<Step> {
        let (at, step) = self.steps.lock().unwrap_or_else(|e| e.into_inner()).remove(id)?;
        (at.elapsed() < PENDING_TIME).then_some(step)
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(|| async { see_other("/account") }))
        .route("/assets/app.css", get(|| async { asset("text/css; charset=utf-8", include_str!("../assets/app.css")) }))
        .route("/favicon.ico", get(|| async { icon("image/png", ICON_192) }))
        .route("/favicon.svg", get(|| async { icon("image/svg+xml", ICON_SVG) }))
        .route("/icon-192.png", get(|| async { icon("image/png", ICON_192) }))
        .route("/icon-512.png", get(|| async { icon("image/png", ICON_512) }))
        .route("/apple-touch-icon.png", get(|| async { icon("image/png", ICON_180) }))
        .route("/assets/passkey.js", get(|| async { asset("text/javascript; charset=utf-8", include_str!("../assets/passkey.js")) }))
        .route("/register", get(register_page).post(register))
        .route("/register/totp", post(register_totp))
        .route("/register/passkey/start", post(register_passkey_start))
        .route("/register/passkey/finish", post(register_passkey_finish))
        .route("/login", get(login_page).post(login))
        .route("/login/passkey/start", post(login_passkey_start))
        .route("/login/passkey/finish", post(login_passkey_finish))
        .route("/logout", post(logout))
        .route("/account", get(account_page))
        .route("/account/revoke", post(account_revoke))
        .route("/account/recovery", post(account_recovery))
        .route("/account/passkey/start", post(account_passkey_start))
        .route("/account/passkey/finish", post(account_passkey_finish))
        .route("/account/passkey/remove", post(account_passkey_remove))
}

// ---- The parts of each page ----

/// Text as HTML text and as the value of an attribute.
pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Text as the value of a query parameter.
pub fn query_value(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

fn asset(kind: &'static str, text: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "public, max-age=3600"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], text).into_response()
}

const ICON_SVG: &[u8] = include_bytes!("../../web/app/public/icon.svg");
const ICON_180: &[u8] = include_bytes!("../../web/app/public/icon-180.png");
const ICON_192: &[u8] = include_bytes!("../../web/app/public/icon-192.png");
const ICON_512: &[u8] = include_bytes!("../../web/app/public/icon-512.png");

/// The icon of chaoz at the root of the site: a browser, a favicon service, and an MCP client
/// such as ChatGPT ask for /favicon.ico. That answer is a PNG; each of them accepts it.
fn icon(kind: &'static str, bytes: &'static [u8]) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "public, max-age=86400"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], bytes).into_response()
}

/// The icons of chaoz for `serverInfo.icons` of MCP, with the full address.
pub fn icons(origin: &str) -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({ "src": format!("{origin}/favicon.svg"), "mimeType": "image/svg+xml", "sizes": ["any"] }),
        serde_json::json!({ "src": format!("{origin}/icon-192.png"), "mimeType": "image/png", "sizes": ["192x192"] }),
        serde_json::json!({ "src": format!("{origin}/icon-512.png"), "mimeType": "image/png", "sizes": ["512x512"] }),
    ]
}

/// The headers of each page: the browser loads scripts and styles only from this server, shows
/// the page in no frame, and keeps no copy.
const PAGE_HEADERS: [(header::HeaderName, &str); 6] = [
    (header::CONTENT_TYPE, "text/html; charset=utf-8"),
    (header::CACHE_CONTROL, "no-store"),
    (
        header::CONTENT_SECURITY_POLICY,
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'",
    ),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::X_FRAME_OPTIONS, "DENY"),
    // With no-referrer a browser sends "Origin: null" with each form, also to this site, and
    // the origin check refuses the form. same-origin gives the origin only to this site.
    (header::REFERRER_POLICY, "same-origin"),
];

/// A page. `body` is HTML: each value in it must come through `esc`.
pub fn page(status: StatusCode, title: &str, body: &str) -> Response {
    page_with(status, title, "", body)
}

fn page_with(status: StatusCode, title: &str, head: &str, body: &str) -> Response {
    let html = format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<title>{title} - chaoz</title><link rel=\"icon\" href=\"/favicon.svg\" type=\"image/svg+xml\"><link rel=\"icon\" href=\"/favicon.ico\" sizes=\"192x192\"><link rel=\"apple-touch-icon\" href=\"/apple-touch-icon.png\"><link rel=\"stylesheet\" href=\"/assets/app.css\">{head}</head>\n<body><main>\n<h1>{title}</h1>\n{body}\n</main></body></html>\n",
        title = esc(title)
    );
    (status, PAGE_HEADERS, html).into_response()
}

/// A page with one paragraph of text.
pub fn message(status: StatusCode, title: &str, text: &str) -> Response {
    page(status, title, &format!("<p>{}</p>", esc(text)))
}

pub fn see_other(location: &str) -> Response {
    match HeaderValue::from_str(location) {
        Ok(v) => (StatusCode::SEE_OTHER, [(header::LOCATION, v), (header::CACHE_CONTROL, HeaderValue::from_static("no-store"))]).into_response(),
        Err(_) => message(StatusCode::BAD_REQUEST, "The request is not valid", "The address has a character that is not permitted."),
    }
}

fn json_error(status: StatusCode, text: &str) -> Response {
    (status, Json(json!({ "error": text }))).into_response()
}

pub(crate) fn error_line(error: Option<&str>) -> String {
    error.map(|e| format!("<p class=\"error\" role=\"alert\">{}</p>", esc(e))).unwrap_or_default()
}

pub(crate) fn too_many(wait: i64) -> Response {
    let mut res = message(StatusCode::TOO_MANY_REQUESTS, "Too many wrong tries", &format!("Wait {wait} seconds, then try again."));
    res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(wait.max(1)));
    res
}

pub(crate) fn time_text(ms: i64) -> String {
    match time::OffsetDateTime::from_unix_timestamp(ms / 1000) {
        Ok(t) => format!("{:04}-{:02}-{:02} {:02}:{:02} UTC", t.year(), u8::from(t.month()), t.day(), t.hour(), t.minute()),
        Err(_) => String::new(),
    }
}

// ---- Sessions ----

fn cookie_value(headers: &HeaderMap) -> Option<&str> {
    headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|pair| {
        let (name, value) = pair.trim().split_once('=')?;
        (name == COOKIE).then_some(value)
    })
}

/// The session of the cookie of a request.
pub fn session(state: &AppState, headers: &HeaderMap) -> Result<Option<Session>> {
    match cookie_value(headers) {
        Some(value) => state.store.session(value),
        None => Ok(None),
    }
}

/// False if a different site sent the request. A browser gives the origin with each form.
pub(crate) fn origin_ok(state: &AppState, headers: &HeaderMap) -> bool {
    // A current browser tells the relation of the page to the target. Only a page of this site
    // or a direct request of the user (an address that the user typed) may send a form.
    if let Some(site) = headers.get("sec-fetch-site") {
        if !matches!(site.as_bytes(), b"same-origin" | b"none") {
            return false;
        }
    }
    headers.get(header::ORIGIN).is_none_or(|o| o.as_bytes() == state.origin.as_bytes())
}

/// True if a form comes from a page of this session: the origin is this server, and the form
/// has the token of the session.
pub fn form_ok(state: &AppState, headers: &HeaderMap, session: &Session, csrf: Option<&str>) -> bool {
    let csrf = csrf.or(headers.get("x-csrf").and_then(|v| v.to_str().ok())).unwrap_or("");
    origin_ok(state, headers) && bool::from(subtle::ConstantTimeEq::ct_eq(csrf.as_bytes(), session.csrf.as_bytes()))
}

fn set_cookie(res: &mut Response, value: &str, seconds: u32) {
    let text = format!("{COOKIE}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={seconds}");
    if let Ok(v) = HeaderValue::from_str(&text) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
}

/// Starts the session of a user and adds its cookie to the answer.
fn sign_in(state: &AppState, addr: &ClientAddr, user: &User, how: &str, mut res: Response) -> Web {
    let cookie = state.store.new_session(&user.id)?;
    state.store.audit(&user.name, &addr.0.to_string(), "signed_in", how)?;
    use crate::connections::{Kind, Seen};
    crate::connections::seen(state, Seen { user_id: &user.id, kind: Kind::Web, source: "", name: "", addr: addr.0, how, connect: true });
    set_cookie(&mut res, &cookie, SESSION_SECONDS);
    Ok(res)
}

/// Where the browser goes after the sign-in: the account page, or the consent page that sent it.
fn safe_next(next: Option<&str>) -> &str {
    match next {
        Some(n) if n.starts_with("/oauth/authorize?") => n,
        _ => "/account",
    }
}

/// Makes the welcome notes of a new account (F062). A failure goes to the log and the audit log
/// only: the sign-up goes on.
async fn welcome(state: &AppState, user: &User, addr: &ClientAddr) {
    let (st, u) = (state.clone(), user.clone());
    let result = match blocking(move || crate::welcome::make(&st, &u)).await {
        Ok(r) => r,
        Err(e) => Err(e.to_string()),
    };
    let (action, detail) = match result {
        Ok(n) => ("welcome_notes", n.to_string()),
        Err(reason) => {
            eprintln!("chaoz-server: the welcome notes of {}: {reason}", user.name);
            ("welcome_failed", reason)
        }
    };
    let _ = state.store.audit(&user.name, &addr.0.to_string(), action, &detail);
}

pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await.map_err(|e| Error::Store(format!("a task stopped: {e}")))
}

fn new_user_id() -> Result<String> {
    Ok(uuid::Builder::from_random_bytes(keys::random()?).into_uuid().to_string())
}

pub(crate) fn unix_seconds() -> u64 {
    (now_ms() / 1000).max(0) as u64
}

// ---- Make an account ----

/// Who can use the registration page with this invite.
enum Gate {
    Closed,
    NeedInvite,
    /// A new account. The invite is there if the registration needs one.
    New(Option<String>),
    /// An account that the operator reset gets a new way to sign in.
    Reset(User, String),
}

fn gate(state: &AppState, invite: Option<&str>) -> Result<Gate> {
    let invite = invite.map(str::trim).filter(|i| !i.is_empty());
    let target = match invite {
        Some(code) => state.store.invite(code)?.map(|user| (code.to_string(), user)),
        None => None,
    };
    Ok(match (target, state.registration()?) {
        (Some((code, Some(user))), _) => Gate::Reset(user, code),
        (_, Registration::Closed) => Gate::Closed,
        (Some((code, None)), _) => Gate::New(Some(code)),
        (None, Registration::Open) => Gate::New(None),
        (None, Registration::Invite) => Gate::NeedInvite,
    })
}

fn gate_refusal(gate: &Gate) -> Option<Response> {
    match gate {
        Gate::Closed => Some(message(StatusCode::FORBIDDEN, "Registration is closed", "This server makes no new accounts.")),
        Gate::NeedInvite => Some(message(
            StatusCode::FORBIDDEN,
            "You need an invite",
            "This server makes an account only with an invite link of its operator. The link is not valid, was used, or is too old.",
        )),
        _ => None,
    }
}

fn register_form(gate: &Gate, name: &str, error: Option<&str>) -> Response {
    let (title, invite, name_field) = match gate {
        Gate::Reset(user, code) => (
            "Set a new way to sign in",
            code.as_str(),
            format!("<p>Account: <strong>{}</strong></p><input type=\"hidden\" name=\"name\" value=\"{}\">", esc(&user.name), esc(&user.name)),
        ),
        Gate::New(code) => (
            "Make an account",
            code.as_deref().unwrap_or(""),
            format!(
                "<label>Name <input name=\"name\" value=\"{}\" autocomplete=\"username\" minlength=\"3\" maxlength=\"32\" pattern=\"[a-z0-9._\\-]+\" required autofocus>\
<small>3 to 32 characters: small letters, digits, period, hyphen, underscore.</small></label>",
                esc(name)
            ),
        ),
        _ => ("Make an account", "", String::new()),
    };
    let body = format!(
        "{error}<form method=\"post\" action=\"/register\"><input type=\"hidden\" name=\"invite\" value=\"{invite}\">
{name_field}
<h2>With a passkey</h2>
<p>A passkey is in your device or your password manager. You need no password.</p>
<p><button type=\"button\" data-passkey=\"register\">Continue with a passkey</button></p>
<p id=\"passkey-status\" class=\"quiet-text\" role=\"status\"></p>
<h2>With a password and an authenticator app</h2>
<label>Password <input type=\"password\" name=\"password\" autocomplete=\"new-password\" minlength=\"{MIN_PASSWORD}\" maxlength=\"{MAX_PASSWORD}\">
<small>{MIN_PASSWORD} characters or more.</small></label>
<label>Password again <input type=\"password\" name=\"password_again\" autocomplete=\"new-password\"></label>
<p><button>Continue with a password</button></p>
</form>
<p><a href=\"/login\">Sign in to an account</a></p>
<script src=\"/assets/passkey.js\" defer></script>",
        error = error_line(error),
        invite = esc(invite),
    );
    page(if error.is_some() { StatusCode::BAD_REQUEST } else { StatusCode::OK }, title, &body)
}

#[derive(Deserialize)]
struct InviteQuery {
    invite: Option<String>,
}

async fn register_page(State(state): State<AppState>, Query(q): Query<InviteQuery>) -> Web {
    let gate = gate(&state, q.invite.as_deref())?;
    Ok(gate_refusal(&gate).unwrap_or_else(|| register_form(&gate, "", None)))
}

#[derive(Deserialize)]
struct RegisterForm {
    invite: Option<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    password_again: String,
}

/// The account id, the name, and the invite of a registration.
type Target = (String, String, Option<String>);

/// The target of a registration, or the text that refuses it.
fn register_target(state: &AppState, gate: Gate, name: &str) -> Result<std::result::Result<Target, String>> {
    Ok(match gate {
        Gate::Reset(user, code) => Ok((user.id, user.name, Some(code))),
        Gate::New(code) => {
            let name = name.trim();
            if !accounts::valid_name(name) {
                Err("The name must have 3 to 32 characters: small letters, digits, period, hyphen, underscore.".into())
            } else if state.store.user_named(name)?.is_some() {
                Err("This name is not free.".into())
            } else {
                Ok((new_user_id()?, name.to_string(), code))
            }
        }
        _ => Err("The registration is closed.".into()),
    })
}

/// The QR code of a TOTP secret for the authenticator app, as an image in the page.
pub(crate) fn totp_qr(state: &AppState, name: &str, secret: &[u8]) -> String {
    let host = url::Url::parse(&state.origin).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    let uri = totp::uri(&format!("chaoz {host}"), name, secret);
    qrcode::QrCode::new(uri.as_bytes())
        .map(|code| code.render::<qrcode::render::svg::Color<'_>>().min_dimensions(224, 224).build())
        .map(|svg| format!("<p><img class=\"qr\" alt=\"QR code of the secret\" src=\"data:image/svg+xml;base64,{}\"></p>", BASE64.encode(svg.as_bytes())))
        .unwrap_or_default()
}

fn totp_page(state: &AppState, pending: &str, name: &str, secret: &[u8], error: Option<&str>) -> Response {
    let qr = totp_qr(state, name, secret);
    let body = format!(
        "{error}<p>Add this account to your authenticator app. Scan the QR code, or type the secret.</p>
{qr}
<p>Secret: <code id=\"totp-secret\" class=\"secret\">{secret}</code></p>
<form method=\"post\" action=\"/register/totp\"><input type=\"hidden\" name=\"pending\" value=\"{pending}\">
<label>Code of the app, 6 digits <input name=\"code\" inputmode=\"numeric\" autocomplete=\"one-time-code\" pattern=\"[0-9]{{6}}\" required autofocus></label>
<p><button>Make the account</button></p></form>",
        error = error_line(error),
        secret = totp::secret_text(secret),
        pending = esc(pending),
    );
    page(if error.is_some() { StatusCode::BAD_REQUEST } else { StatusCode::OK }, "Add the authenticator app", &body)
}

/// The password step of the registration. The account starts only after the TOTP step.
async fn register(State(state): State<AppState>, headers: HeaderMap, Form(f): Form<RegisterForm>) -> Web {
    if !origin_ok(&state, &headers) {
        return Ok(message(StatusCode::FORBIDDEN, "The request is not valid", "The form comes from a different site."));
    }
    let shown = gate(&state, f.invite.as_deref())?;
    if let Some(res) = gate_refusal(&shown) {
        return Ok(res);
    }
    let again = |text: &str| Ok(register_form(&shown, &f.name, Some(text)));
    let count = f.password.chars().count();
    if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&count) {
        return again(&format!("The password must have {MIN_PASSWORD} to {MAX_PASSWORD} characters."));
    }
    if f.password != f.password_again {
        return again("The two passwords are not the same.");
    }
    let (user_id, name, invite) = match register_target(&state, gate(&state, f.invite.as_deref())?, &f.name)? {
        Ok(t) => t,
        Err(text) => return again(&text),
    };
    let password = f.password.clone();
    let password_hash = blocking(move || accounts::hash_password(&password)).await??;
    let secret = keys::random::<{ totp::SECRET_LEN }>()?.to_vec();
    let pending = state.pending.put(Step::Totp { user_id, name: name.clone(), invite, password_hash, secret: secret.clone(), tries: 0 })?;
    Ok(totp_page(&state, &pending, &name, &secret, None))
}

fn codes_page(codes: &[String]) -> Response {
    let items: String = codes.iter().map(|c| format!("<li>{}</li>", esc(c))).collect();
    let body = format!(
        "<p>Each code signs you in one time if you lose your second factor. The server shows the codes only now.</p>
<ul class=\"codes\">{items}</ul>
<p><a href=\"/account\">Continue to your account</a></p>"
    );
    page(StatusCode::OK, "Keep your recovery codes", &body)
}

fn signup_refusal(e: SignupError) -> std::result::Result<&'static str, AppError> {
    match e {
        SignupError::NameTaken => Ok("This name is not free."),
        SignupError::Invite => Ok("The invite is not valid, was used, or is too old."),
        SignupError::Closed => Ok("The registration is closed."),
        SignupError::Other(e) => Err(e.into()),
    }
}

#[derive(Deserialize)]
struct TotpForm {
    pending: String,
    code: String,
}

/// The TOTP step: a right code proves that the app has the secret, and the account starts.
async fn register_totp(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<TotpForm>) -> Web {
    let expired = || Ok(message(StatusCode::BAD_REQUEST, "Start again", "This step is too old, or it had too many wrong codes. Start the registration again."));
    if !origin_ok(&state, &headers) {
        return expired();
    }
    let Some(Step::Totp { user_id, name, invite, password_hash, secret, tries }) = state.pending.take(&f.pending) else {
        return expired();
    };
    let Some(step) = totp::verify(&secret, &f.code, unix_seconds(), 0) else {
        if tries >= 4 {
            return expired();
        }
        let pending = state.pending.put(Step::Totp { user_id, name: name.clone(), invite, password_hash, secret: secret.clone(), tries: tries + 1 })?;
        return Ok(totp_page(&state, &pending, &name, &secret, Some("The code is wrong. Type the code that the app shows now.")));
    };
    let open = state.registration()? == Registration::Open;
    let signin = SignIn::Password { hash: password_hash, totp_secret: secret, totp_step: step };
    match state.store.signup(&user_id, &name, invite.as_deref(), open, &signin) {
        Ok((user, codes, created)) => {
            state.store.audit(&user.name, &addr.0.to_string(), "sign_in_set", "password and TOTP")?;
            if created {
                welcome(&state, &user, &addr).await;
            }
            sign_in(&state, &addr, &user, "registration", codes_page(&codes))
        }
        Err(e) => Ok(message(StatusCode::BAD_REQUEST, "The server made no account", signup_refusal(e)?)),
    }
}

#[derive(Deserialize)]
struct PasskeyStart {
    #[serde(default)]
    name: String,
    invite: Option<String>,
}

/// The options that the browser needs to make a passkey. The passkey is discoverable: the
/// sign-in needs no name then, and no answer shows which names have an account.
fn creation_options(state: &AppState, user_id: &str, name: &str, exclude: &[Passkey]) -> Result<(serde_json::Value, PasskeyRegistration)> {
    let uuid = Uuid::parse_str(user_id).map_err(|e| Error::Store(format!("an account id is not a UUID: {e}")))?;
    let exclude = (!exclude.is_empty()).then(|| exclude.iter().map(|p| p.cred_id().clone()).collect());
    let (options, reg) = state.webauthn.start_passkey_registration(uuid, name, name, exclude).map_err(webauthn_error)?;
    let mut options = serde_json::to_value(&options).map_err(|e| Error::Store(e.to_string()))?;
    let selection = &mut options["publicKey"]["authenticatorSelection"];
    selection["residentKey"] = json!("required");
    selection["requireResidentKey"] = json!(true);
    Ok((options, reg))
}

fn webauthn_error(e: webauthn_rs::prelude::WebauthnError) -> Error {
    Error::Store(format!("passkey: {e}"))
}

fn credential_id(passkey: &Passkey) -> String {
    let id: &[u8] = passkey.cred_id().as_ref();
    BASE64URL_NOPAD.encode(id)
}

async fn register_passkey_start(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<PasskeyStart>) -> Web {
    if !origin_ok(&state, &headers) {
        return Ok(json_error(StatusCode::FORBIDDEN, "The request comes from a different site."));
    }
    let gate = gate(&state, req.invite.as_deref())?;
    let (user_id, name, invite) = match register_target(&state, gate, &req.name)? {
        Ok(t) => t,
        Err(text) => return Ok(json_error(StatusCode::BAD_REQUEST, &text)),
    };
    let (options, reg) = creation_options(&state, &user_id, &name, &[])?;
    let id = state.pending.put(Step::PasskeyNew { user_id, name, invite, state: reg })?;
    Ok(Json(json!({ "id": id, "options": options })).into_response())
}

#[derive(Deserialize)]
struct PasskeyCreated {
    id: String,
    credential: RegisterPublicKeyCredential,
}

/// Checks the answer of the browser and gives the passkey with its id.
fn finish_passkey(state: &AppState, credential: &RegisterPublicKeyCredential, reg: &PasskeyRegistration) -> Result<Option<(String, String)>> {
    let Ok(passkey) = state.webauthn.finish_passkey_registration(credential, reg) else { return Ok(None) };
    let id = credential_id(&passkey);
    if state.store.passkey(&id)?.is_some() {
        return Ok(None);
    }
    Ok(Some((id, serde_json::to_string(&passkey).map_err(|e| Error::Store(e.to_string()))?)))
}

async fn register_passkey_finish(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Json(req): Json<PasskeyCreated>) -> Web {
    let refused = |text: &str| Ok(json_error(StatusCode::BAD_REQUEST, text));
    if !origin_ok(&state, &headers) {
        return refused("The request comes from a different site.");
    }
    let Some(Step::PasskeyNew { user_id, name, invite, state: reg }) = state.pending.take(&req.id) else {
        return refused("This step is too old. Start again.");
    };
    let Some((id, data)) = finish_passkey(&state, &req.credential, &reg)? else {
        return refused("The server did not accept the passkey.");
    };
    let open = state.registration()? == Registration::Open;
    match state.store.signup(&user_id, &name, invite.as_deref(), open, &SignIn::Passkey { id, data }) {
        Ok((user, codes, created)) => {
            state.store.audit(&user.name, &addr.0.to_string(), "sign_in_set", "passkey")?;
            if created {
                welcome(&state, &user, &addr).await;
            }
            sign_in(&state, &addr, &user, "registration", Json(json!({ "recovery_codes": codes, "redirect": "/account" })).into_response())
        }
        Err(e) => refused(signup_refusal(e)?),
    }
}

// ---- Sign in ----

#[derive(Deserialize)]
struct NextQuery {
    next: Option<String>,
}

fn login_form(state: &AppState, next: &str, status: StatusCode, error: Option<&str>) -> Response {
    let register = if state.config.registration == Registration::Closed { "" } else { "<p><a href=\"/register\">Make an account</a></p>" };
    let body = format!(
        "{error}<form method=\"post\" action=\"/login\"><input type=\"hidden\" name=\"next\" value=\"{next}\">
<p><button type=\"button\" data-passkey=\"login\">Sign in with a passkey</button></p>
<p id=\"passkey-status\" class=\"quiet-text\" role=\"status\"></p>
<hr>
<label>Name <input name=\"name\" autocomplete=\"username\" autocapitalize=\"none\" required></label>
<label>Password <input type=\"password\" name=\"password\" autocomplete=\"current-password\"></label>
<label>Code of the authenticator app, or a recovery code <input name=\"code\" autocomplete=\"one-time-code\" required></label>
<p><button>Sign in</button></p>
</form>
{register}
<script src=\"/assets/passkey.js\" defer></script>",
        error = error_line(error),
        next = esc(next),
    );
    page(status, "Sign in", &body)
}

async fn login_page(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<NextQuery>) -> Web {
    let next = safe_next(q.next.as_deref());
    if session(&state, &headers)?.is_some() {
        return Ok(see_other(next));
    }
    Ok(login_form(&state, next, StatusCode::OK, None))
}

#[derive(Deserialize)]
struct LoginForm {
    #[serde(default)]
    name: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    code: String,
    next: Option<String>,
}

/// The user, if the password and the second factor are right. An account with no password
/// signs in here with a recovery code only. Each path does the work of one password check.
async fn password_sign_in(state: &AppState, creds: Option<Credentials>, password: String, code: &str) -> Result<Option<User>> {
    // The admin account signs in only on /admin (ADR-033).
    let Some(c) = creds.filter(|c| !c.user.locked && !c.user.admin) else {
        blocking(move || accounts::verify_no_password(&password)).await?;
        return Ok(None);
    };
    let (Some(hash), Some(secret)) = (c.password_hash, c.totp_secret) else {
        blocking(move || accounts::verify_no_password(&password)).await?;
        return Ok(state.store.use_recovery_code(&c.user.id, code)?.then_some(c.user));
    };
    if !blocking(move || accounts::verify_password(&password, &hash)).await? {
        return Ok(None);
    }
    if let Some(step) = totp::verify(&secret, code, unix_seconds(), c.totp_step) {
        state.store.set_totp_step(&c.user.id, step)?;
        return Ok(Some(c.user));
    }
    Ok(state.store.use_recovery_code(&c.user.id, code)?.then_some(c.user))
}

async fn login(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<LoginForm>) -> Web {
    if !origin_ok(&state, &headers) {
        return Ok(message(StatusCode::FORBIDDEN, "The request is not valid", "The form comes from a different site."));
    }
    let next = safe_next(f.next.as_deref()).to_string();
    let name: String = f.name.trim().to_lowercase().chars().take(64).collect();
    let (account_key, addr_key) = (format!("account:{name}"), format!("addr:{}", addr.0));
    let now = now_ms();
    // The delay counts for a name with no account also: the answer does not show the difference.
    let wait = state.store.throttle_wait(&account_key, now)?.max(state.store.throttle_wait(&addr_key, now)?);
    let user = if wait > 0 { None } else { password_sign_in(&state, state.store.credentials(&name)?, f.password, &f.code).await? };
    let Some(user) = user else {
        // A try in the time of a delay counts also, so that the delay of an attack grows.
        state.store.throttle_fail(&account_key, ACCOUNT_FREE_TRIES, now)?;
        state.store.throttle_fail(&addr_key, ADDR_FREE_TRIES, now)?;
        if wait > 0 {
            return Ok(too_many(wait));
        }
        state.store.audit(&name, &addr.0.to_string(), "sign_in_failed", "password")?;
        return Ok(login_form(&state, &next, StatusCode::UNAUTHORIZED, Some(WRONG)));
    };
    state.store.throttle_clear(&account_key)?;
    sign_in(&state, &addr, &user, "password", see_other(&next))
}

async fn login_passkey_start(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap) -> Web {
    if !origin_ok(&state, &headers) {
        return Ok(json_error(StatusCode::FORBIDDEN, "The request comes from a different site."));
    }
    let wait = state.store.throttle_wait(&format!("addr:{}", addr.0), now_ms())?;
    if wait > 0 {
        return Ok(json_error(StatusCode::TOO_MANY_REQUESTS, &format!("Too many wrong tries. Wait {wait} seconds.")));
    }
    let (mut options, auth) = state.webauthn.start_discoverable_authentication().map_err(webauthn_error)?;
    // The button of the page starts the passkey step, not the autofill of a field.
    options.mediation = None;
    let id = state.pending.put(Step::PasskeyLogin { state: auth })?;
    Ok(Json(json!({ "id": id, "options": options })).into_response())
}

#[derive(Deserialize)]
struct PasskeyUsed {
    id: String,
    credential: PublicKeyCredential,
    next: Option<String>,
}

/// The user of a passkey answer, if the passkey is known, the signature is right, and the
/// account is not locked.
fn passkey_user(state: &AppState, credential: &PublicKeyCredential, auth: DiscoverableAuthentication) -> Result<Option<User>> {
    let Ok((uuid, cred_id)) = state.webauthn.identify_discoverable_authentication(credential) else { return Ok(None) };
    let id = BASE64URL_NOPAD.encode(cred_id);
    let Some((user, data)) = state.store.passkey(&id)? else { return Ok(None) };
    let Ok(mut passkey) = serde_json::from_str::<Passkey>(&data) else { return Ok(None) };
    if user.locked || user.id != uuid.to_string() {
        return Ok(None);
    }
    let Ok(result) = state.webauthn.finish_discoverable_authentication_v2(credential, auth, &passkey) else { return Ok(None) };
    if passkey.update_credential(&result) == Some(true) {
        state.store.update_passkey(&id, &serde_json::to_string(&passkey).map_err(|e| Error::Store(e.to_string()))?)?;
    }
    Ok(Some(user))
}

async fn login_passkey_finish(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Json(req): Json<PasskeyUsed>) -> Web {
    let user = match state.pending.take(&req.id) {
        Some(Step::PasskeyLogin { state: auth }) if origin_ok(&state, &headers) => passkey_user(&state, &req.credential, auth)?,
        _ => None,
    };
    let Some(user) = user else {
        state.store.throttle_fail(&format!("addr:{}", addr.0), ADDR_FREE_TRIES, now_ms())?;
        state.store.audit("unknown", &addr.0.to_string(), "sign_in_failed", "passkey")?;
        return Ok(json_error(StatusCode::UNAUTHORIZED, "The passkey sign-in failed."));
    };
    let next = safe_next(req.next.as_deref());
    sign_in(&state, &addr, &user, "passkey", Json(json!({ "redirect": next })).into_response())
}

#[derive(Deserialize)]
struct CsrfForm {
    csrf: Option<String>,
    /// The id of a connection or of a passkey.
    id: Option<String>,
}

async fn logout(State(state): State<AppState>, headers: HeaderMap, Form(f): Form<CsrfForm>) -> Web {
    if let Some(s) = session(&state, &headers)?
        && form_ok(&state, &headers, &s, f.csrf.as_deref())
    {
        state.store.end_session(&s.hash)?;
    }
    let mut res = see_other("/login");
    set_cookie(&mut res, "", 0);
    Ok(res)
}

// ---- The account page ----

/// The session of a form of the account page, or the answer that refuses the form.
fn account_session(state: &AppState, headers: &HeaderMap, csrf: Option<&str>) -> Result<std::result::Result<Session, Response>> {
    let Some(s) = session(state, headers)? else { return Ok(Err(see_other("/login"))) };
    if !form_ok(state, headers, &s, csrf) {
        return Ok(Err(message(StatusCode::FORBIDDEN, "The form is too old", "Go back, load the page again, and try again.")));
    }
    Ok(Ok(s))
}

async fn account_page(State(state): State<AppState>, headers: HeaderMap) -> Web {
    let Some(s) = session(&state, &headers)? else { return Ok(see_other("/login")) };
    let csrf = esc(&s.csrf);
    let button = |action: &str, id: &str, label: &str| {
        format!(
            "<form method=\"post\" action=\"{action}\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"id\" value=\"{}\"><button class=\"quiet\">{label}</button></form>",
            esc(id)
        )
    };
    let grants = state.store.grants(&s.user.id)?;
    let connections = if grants.is_empty() {
        "<p>No device and no agent is connected.</p>".to_string()
    } else {
        let rows: String = grants
            .iter()
            .map(|g| {
                let access = if g.scope == crate::oauth::SCOPE_ACCOUNT { "Device: the account" } else { "Agent: one endpoint" };
                format!(
                    "<tr><td>{}</td><td>{access}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&g.name),
                    time_text(g.created_ms),
                    time_text(g.last_used_ms),
                    button("/account/revoke", &g.id, "Revoke")
                )
            })
            .collect();
        format!("<table><tr><th>Name</th><th>Access</th><th>Since</th><th>Last new token</th><th></th></tr>{rows}</table>")
    };
    // From where and how often the devices and agents of the user connect (F064, ADR-040).
    let seen: String = state
        .store
        .connections(30, Some(&s.user.name), None, 200)?
        .iter()
        .map(|c| {
            format!(
                "<tr data-kind=\"{kind}\"><td>{day}</td><td>{kind}</td><td>{name}</td><td>{how}</td><td>{addr}</td><td class=\"num\">{connects}</td><td class=\"num\">{requests}</td><td>{last}</td></tr>",
                day = crate::connections::day_text(c.day),
                kind = esc(&c.kind),
                name = if c.name.is_empty() { "-".to_string() } else { esc(&c.name) },
                how = esc(&c.how),
                addr = esc(&c.addr),
                connects = c.connects,
                requests = c.requests,
                last = time_text(c.last_ms),
            )
        })
        .collect();
    let seen = if seen.is_empty() {
        "<p>No connection in the last 30 days.</p>".to_string()
    } else {
        format!("<table><thead><tr><th>Day</th><th>Kind</th><th>Name</th><th>Sign-in</th><th>Address</th><th>Connects</th><th>Requests</th><th>Last</th></tr></thead><tbody id=\"connections\">{seen}</tbody></table>")
    };
    let has_password = state.store.credentials(&s.user.name)?.is_some_and(|c| c.password_hash.is_some());
    let passkeys: String = state
        .store
        .passkeys(&s.user.id)?
        .iter()
        .enumerate()
        .map(|(n, (id, created, _))| format!("<tr><td>Passkey {}</td><td>{}</td><td>{}</td></tr>", n + 1, time_text(*created), button("/account/passkey/remove", id, "Remove")))
        .collect();
    let activity: String = state
        .store
        .audit_for(&s.user.name, 15)?
        .iter()
        .map(|e| format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", time_text(e.at_ms), esc(&e.action.replace('_', " ")), esc(&e.detail), esc(&e.addr)))
        .collect();
    let body = format!(
        "<p>You are signed in as <strong>{name}</strong>.</p>
<h2>Devices and agent connections</h2>
{connections}
<h2>Where they connect from</h2>
<p class=\"quiet-text\">The last 30 days, with no content. Revoke a device or an agent that you do not know.</p>
{seen}
<h2>Ways to sign in</h2>
<p>Password with an authenticator app: {password}.</p>
<table>{passkeys}</table>
<p><button type=\"button\" data-passkey=\"add\">Add a passkey</button></p>
<p id=\"passkey-status\" class=\"quiet-text\" role=\"status\"></p>
<form method=\"post\" action=\"/account/recovery\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\">
<p><button class=\"quiet\">Make new recovery codes</button> <small>The old codes stop then.</small></p></form>
<h2>Activity</h2>
<table><tr><th>Time</th><th>Event</th><th>Detail</th><th>Address</th></tr>{activity}</table>
<hr>
<form method=\"post\" action=\"/logout\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><button>Sign out</button></form>
<script src=\"/assets/passkey.js\" defer></script>",
        name = esc(&s.user.name),
        password = if has_password { "yes" } else { "no" },
    );
    Ok(page_with(StatusCode::OK, "Your account", &format!("<meta name=\"csrf\" content=\"{csrf}\">"), &body))
}

async fn account_revoke(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<CsrfForm>) -> Web {
    let s = match account_session(&state, &headers, f.csrf.as_deref())? {
        Ok(s) => s,
        Err(res) => return Ok(res),
    };
    if state.store.revoke_grant(&s.user.id, f.id.as_deref().unwrap_or(""))? {
        state.store.audit(&s.user.name, &addr.0.to_string(), "connection_revoked", "")?;
    }
    Ok(see_other("/account"))
}

async fn account_recovery(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<CsrfForm>) -> Web {
    let s = match account_session(&state, &headers, f.csrf.as_deref())? {
        Ok(s) => s,
        Err(res) => return Ok(res),
    };
    let codes = state.store.new_recovery_codes(&s.user.id)?;
    state.store.audit(&s.user.name, &addr.0.to_string(), "recovery_codes_made", "")?;
    Ok(codes_page(&codes))
}

async fn account_passkey_remove(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Form(f): Form<CsrfForm>) -> Web {
    let s = match account_session(&state, &headers, f.csrf.as_deref())? {
        Ok(s) => s,
        Err(res) => return Ok(res),
    };
    if !state.store.delete_passkey(&s.user.id, f.id.as_deref().unwrap_or(""))? {
        return Ok(message(StatusCode::BAD_REQUEST, "The passkey stays", "This passkey is your only way to sign in. Add a different passkey first."));
    }
    state.store.audit(&s.user.name, &addr.0.to_string(), "passkey_removed", "")?;
    Ok(see_other("/account"))
}

async fn account_passkey_start(State(state): State<AppState>, headers: HeaderMap) -> Web {
    let Some(s) = session(&state, &headers)?.filter(|s| form_ok(&state, &headers, s, None)) else {
        return Ok(json_error(StatusCode::FORBIDDEN, "Sign in again."));
    };
    let known: Vec<Passkey> = state.store.passkeys(&s.user.id)?.iter().filter_map(|(_, _, data)| serde_json::from_str(data).ok()).collect();
    let (options, reg) = creation_options(&state, &s.user.id, &s.user.name, &known)?;
    let id = state.pending.put(Step::PasskeyAdd { user_id: s.user.id, state: reg })?;
    Ok(Json(json!({ "id": id, "options": options })).into_response())
}

async fn account_passkey_finish(State(state): State<AppState>, Extension(addr): Extension<ClientAddr>, headers: HeaderMap, Json(req): Json<PasskeyCreated>) -> Web {
    let Some(s) = session(&state, &headers)?.filter(|s| form_ok(&state, &headers, s, None)) else {
        return Ok(json_error(StatusCode::FORBIDDEN, "Sign in again."));
    };
    let reg = match state.pending.take(&req.id) {
        Some(Step::PasskeyAdd { user_id, state: reg }) if user_id == s.user.id => reg,
        _ => return Ok(json_error(StatusCode::BAD_REQUEST, "This step is too old. Start again.")),
    };
    let Some((id, data)) = finish_passkey(&state, &req.credential, &reg)? else {
        return Ok(json_error(StatusCode::BAD_REQUEST, "The server did not accept the passkey."));
    };
    state.store.add_passkey(&s.user.id, &id, &data)?;
    state.store.audit(&s.user.name, &addr.0.to_string(), "passkey_added", "")?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The address of the registration page for an invite code.
pub fn invite_link(origin: &str, code: &str) -> String {
    format!("{origin}/register?invite={}", query_value(code))
}

/// The days that an invite of the operator is valid by default.
pub const DEFAULT_INVITE_DAYS: u32 = INVITE_DAYS;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_in_a_page_is_no_markup() {
        assert_eq!(esc("<b a=\"1\">&'"), "&lt;b a=&quot;1&quot;&gt;&amp;&#39;");
        assert_eq!(query_value("/oauth/authorize?a=1&b=2"), "%2Foauth%2Fauthorize%3Fa%3D1%26b%3D2");
    }

    #[test]
    fn the_sign_in_leads_only_to_pages_of_the_server() {
        assert_eq!(safe_next(Some("/oauth/authorize?client_id=x")), "/oauth/authorize?client_id=x");
        for other in ["https://cyberdyne.example/", "//cyberdyne.example", "/account/revoke", "/oauth/authorizex", ""] {
            assert_eq!(safe_next(Some(other)), "/account", "{other}");
        }
        assert_eq!(safe_next(None), "/account");
    }
}
