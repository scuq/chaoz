//! F041: the admin account and the pages on /admin (ADR-033). Each test starts a server on a
//! free port of the loopback address and uses it as a browser does.

use chaoz_server::accounts::{self, SignIn};
use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::MasterKey;
use chaoz_server::serve::{self, Running};
use chaoz_server::totp;
use data_encoding::BASE32_NOPAD;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const NEW_PASSWORD: &str = "a long admin password";
const USER_PASSWORD: &str = "correct horse battery staple";

async fn start(dir: &Path, master: &MasterKey, change: impl FnOnce(&mut Config)) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        ..Config::default()
    };
    change(&mut config);
    serve::start(config, master).await.unwrap()
}

fn url(server: &Running, path: &str) -> String {
    format!("{}{path}", server.state.origin)
}

fn browser(server: &Running) -> reqwest::Client {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .cookie_store(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap_or_else(|| panic!("no {start:?} in:\n{text}")) + start.len();
    &text[from..from + text[from..].find(end).unwrap()]
}

fn field<'a>(page: &'a str, name: &str) -> &'a str {
    between(page, &format!("name=\"{name}\" value=\""), "\"")
}

fn now_step() -> u64 {
    totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs())
}

/// The authenticator app of the admin account.
struct App {
    secret: Vec<u8>,
    step: u64,
}

impl App {
    /// A code that the server did not see before.
    fn code(&mut self) -> String {
        self.step = (self.step + 1).max(now_step());
        totp::code(&self.secret, self.step)
    }
}

async fn admin_login(server: &Running, http: &reqwest::Client, password: &str, code: &str) -> reqwest::Response {
    http.post(url(server, "/admin/login")).form(&[("password", password), ("code", code)]).send().await.unwrap()
}

async fn setup(server: &Running, http: &reqwest::Client, page: &str, password: &str, code: &str) -> reqwest::Response {
    let form = [("pending", field(page, "pending")), ("password", password), ("password_again", password), ("code", code)];
    http.post(url(server, "/admin/setup")).form(&form).send().await.unwrap()
}

/// Signs in with the one-time password and sets up the account. The browser is signed in then.
async fn first_sign_in(server: &Running, http: &reqwest::Client) -> App {
    let password = server.admin_password.clone().expect("the first start prints the password");
    let res = admin_login(server, http, &password, "").await;
    assert_eq!(res.status(), 200);
    let page = res.text().await.unwrap();
    let secret = BASE32_NOPAD.decode(between(&page, "id=\"totp-secret\" class=\"secret\">", "<").as_bytes()).unwrap();
    let step = now_step();
    let res = setup(server, http, &page, NEW_PASSWORD, &totp::code(&secret, step)).await;
    assert_eq!(res.status(), 303);
    App { secret, step }
}

async fn csrf(server: &Running, http: &reqwest::Client) -> String {
    let page = http.get(url(server, "/admin")).send().await.unwrap().text().await.unwrap();
    field(&page, "csrf").to_string()
}

/// A user with a password and TOTP, made in the store as the registration does.
fn user(server: &Running, name: &str) -> AnyResult<Vec<u8>> {
    let secret = vec![7u8; 20];
    let signin = SignIn::Password { hash: accounts::hash_password(USER_PASSWORD)?, totp_secret: secret.clone(), totp_step: 0 };
    // An account id is a UUID: the name gives the last digits of a fixed one.
    let id = format!("00000000-0000-4000-8000-{:012x}", name.bytes().fold(0u64, |a, b| a * 131 + u64::from(b)) & 0xffff_ffff_ffff);
    server.state.store.signup(&id, name, None, true, &signin).map_err(|e| format!("{e:?}"))?;
    Ok(secret)
}

async fn user_login(server: &Running, http: &reqwest::Client, name: &str, password: &str, code: &str) -> reqwest::Response {
    let form = [("name", name), ("password", password), ("code", code), ("next", "")];
    http.post(url(server, "/login")).form(&form).send().await.unwrap()
}

#[tokio::test]
async fn the_first_sign_in_sets_a_new_password_and_totp() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let master = MasterKey::generate()?;
    let server = start(dir.path(), &master, |_| {}).await;
    let one_time = server.admin_password.clone().unwrap();
    let http = browser(&server);
    let res = http.get(url(&server, "/admin")).send().await?;
    assert_eq!(res.status(), 303);
    assert_eq!(res.headers()["location"], "/admin/login");
    assert_eq!(res.headers()["x-robots-tag"], "noindex, nofollow");

    let res = admin_login(&server, &http, "not the password", "").await;
    assert_eq!(res.status(), 401);
    assert!(res.text().await?.contains("The password or the code is wrong."));

    // The one-time password leads to the setup, not to a session.
    let page = admin_login(&server, &http, &one_time, "").await.text().await?;
    assert!(page.contains("Set up the admin account"), "{page}");
    assert_eq!(http.get(url(&server, "/admin")).send().await?.status(), 303, "no session before the setup");
    let secret = BASE32_NOPAD.decode(between(&page, "id=\"totp-secret\" class=\"secret\">", "<").as_bytes())?;
    let res = setup(&server, &http, &page, "short", &totp::code(&secret, now_step())).await;
    assert_eq!(res.status(), 400);
    let page = res.text().await?;
    assert!(page.contains("12 to 200 characters"), "{page}");
    let res = setup(&server, &http, &page, &one_time, &totp::code(&secret, now_step())).await;
    let page = res.text().await?;
    assert!(page.contains("must not be the one-time password"), "{page}");
    let res = setup(&server, &http, &page, NEW_PASSWORD, "000000").await;
    let page = res.text().await?;
    assert!(page.contains("The code is wrong"), "{page}");
    let mut app = App { secret: secret.clone(), step: now_step() };
    let res = setup(&server, &http, &page, NEW_PASSWORD, &totp::code(&secret, app.step)).await;
    assert_eq!(res.status(), 303);
    let cookie = res.headers()["set-cookie"].to_str()?.to_string();
    assert!(cookie.starts_with("__Host-chaoz-admin=") && cookie.contains("SameSite=Strict") && cookie.contains("Max-Age=1800"), "{cookie}");
    let page = http.get(url(&server, "/admin")).send().await?.text().await?;
    assert!(page.contains("<h2>Users</h2>") && page.contains("Signed in as <strong>admin</strong>"), "{page}");

    // The one-time password works no more. The new password needs a TOTP code.
    let other = browser(&server);
    assert_eq!(admin_login(&server, &other, &one_time, "").await.status(), 401);
    assert_eq!(admin_login(&server, &other, NEW_PASSWORD, "").await.status(), 401, "TOTP is necessary");
    let res = admin_login(&server, &other, NEW_PASSWORD, &app.code()).await;
    assert_eq!(res.status(), 303);
    assert_eq!(res.headers()["location"], "/admin");

    // The admin account has no user session: not on /login, and not with its cookie.
    let res = user_login(&server, &browser(&server), "admin", NEW_PASSWORD, &app.code()).await;
    assert_eq!(res.status(), 401);
    let value = between(&cookie, "__Host-chaoz-admin=", ";");
    let res = browser(&server).get(url(&server, "/account")).header("cookie", format!("__Host-chaoz={value}")).send().await?;
    assert_eq!(res.status(), 303, "the admin cookie is no user session");
    assert!(server.state.store.users()?.is_empty(), "the admin account is not a user");

    // The next start prints no password.
    server.stop().await;
    let server = start(dir.path(), &master, |_| {}).await;
    assert!(server.admin_password.is_none());
    let log = server.state.store.audit_log(50)?;
    for action in ["admin_account_created", "admin_one_time_password_used", "admin_sign_in_set", "admin_signed_in", "admin_sign_in_failed"] {
        assert!(log.iter().any(|e| e.action == action), "no {action} in the audit log");
    }
    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn the_administrator_sees_users_turns_them_off_and_opens_the_registration() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), &MasterKey::generate()?, |c| c.registration = Registration::Invite).await;
    let admin = browser(&server);
    first_sign_in(&server, &admin).await;
    let secret = user(&server, "alice")?;
    user(&server, "bob")?;
    let alice = browser(&server);
    assert_eq!(user_login(&server, &alice, "alice", USER_PASSWORD, &totp::code(&secret, now_step())).await.status(), 303);

    let page = admin.get(url(&server, "/admin")).send().await?.text().await?;
    assert!(page.contains("2 users"), "{page}");
    let row = between(&page, "<tr data-user=\"alice\">", "</tr>");
    assert!(row.contains("<td>on</td><td>yes</td><td>1</td>"), "alice is on and signed in with one session: {row}");
    assert!(row.contains("<td class=\"num\">") && row.contains(" B of 1.0 GiB</td>"), "the use against the default limit: {row}");
    assert!(page.contains("Storage of all users: ") && page.contains("with no total limit"), "{page}");
    let row = between(&page, "<tr data-user=\"bob\">", "</tr>");
    assert!(row.contains("<td>on</td><td>no</td><td>0</td>"), "{row}");
    assert!(!page.contains("data-user=\"admin\""), "the admin account is not in the list");

    // Turn alice off: her session ends and she cannot sign in. Then turn her on again.
    let token = csrf(&server, &admin).await;
    let res = admin.post(url(&server, "/admin/users/state")).form(&[("csrf", token.as_str()), ("name", "alice"), ("state", "off")]).send().await?;
    assert_eq!(res.status(), 303);
    assert_eq!(alice.get(url(&server, "/account")).send().await?.status(), 303, "the session ended");
    // A turned-off account checks no code, so the next sign-in can use the same code.
    let next = totp::code(&secret, now_step() + 1);
    assert_eq!(user_login(&server, &alice, "alice", USER_PASSWORD, &next).await.status(), 401);
    let page = admin.get(url(&server, "/admin")).send().await?.text().await?;
    assert!(between(&page, "<tr data-user=\"alice\">", "</tr>").contains("<td>off</td>"));
    admin.post(url(&server, "/admin/users/state")).form(&[("csrf", token.as_str()), ("name", "alice"), ("state", "on")]).send().await?;
    assert_eq!(user_login(&server, &alice, "alice", USER_PASSWORD, &next).await.status(), 303);
    let res = admin.post(url(&server, "/admin/users/state")).form(&[("csrf", token.as_str()), ("name", "admin"), ("state", "off")]).send().await?;
    assert_eq!(res.status(), 404, "the admin account cannot turn itself off");

    // The storage limit of one account (F042): a size, the default again, and a wrong text.
    let limit = |name: &'static str, value: &'static str| {
        let (admin, token, server_url) = (admin.clone(), token.clone(), url(&server, "/admin/users/limit"));
        async move { admin.post(server_url).form(&[("csrf", token.as_str()), ("name", name), ("limit", value)]).send().await.unwrap().status().as_u16() }
    };
    assert_eq!(limit("alice", "2 GiB").await, 303);
    let alice_id = server.state.store.users()?.into_iter().find(|u| u.name == "alice").unwrap().id;
    assert_eq!(server.state.store.store_limit(&alice_id)?, Some(2 << 30));
    let page = admin.get(url(&server, "/admin")).send().await?.text().await?;
    let row = between(&page, "<tr data-user=\"alice\">", "</tr>");
    assert!(row.contains(" of 2.0 GiB</td>") && row.contains("value=\"2.0 GiB\""), "{row}");
    assert_eq!(limit("alice", "lots").await, 400);
    assert_eq!(limit("admin", "1 GiB").await, 404, "the admin account has no notes");
    assert_eq!(limit("alice", "").await, 303);
    assert_eq!(server.state.store.store_limit(&alice_id)?, None);

    // The registration: an invite is necessary, then the administrator opens it.
    let visitor = browser(&server);
    assert_eq!(visitor.get(url(&server, "/register")).send().await?.status(), 403);
    let res = admin.post(url(&server, "/admin/registration")).form(&[("csrf", token.as_str()), ("mode", "open")]).send().await?;
    assert_eq!(res.status(), 303);
    assert_eq!(res.headers()["location"], "/admin");
    assert_eq!(visitor.get(url(&server, "/register")).send().await?.status(), 200);
    assert_eq!(server.state.registration()?, Registration::Open);
    let res = admin.post(url(&server, "/admin/registration")).form(&[("csrf", token.as_str()), ("mode", "everyone")]).send().await?;
    assert_eq!(res.status(), 400);
    admin.post(url(&server, "/admin/registration")).form(&[("csrf", token.as_str()), ("mode", "closed")]).send().await?;
    assert_eq!(visitor.get(url(&server, "/register")).send().await?.status(), 403);

    // An invite link.
    let page = admin.post(url(&server, "/admin/invite")).form(&[("csrf", token.as_str())]).send().await?.text().await?;
    assert!(between(&page, "<code id=\"invite-link\">", "</code>").contains("/register?invite="), "{page}");

    // A form with no token of the session, or from a different site, changes nothing.
    let res = admin.post(url(&server, "/admin/registration")).form(&[("csrf", "wrong"), ("mode", "open")]).send().await?;
    assert_eq!(res.status(), 403);
    let res = admin
        .post(url(&server, "/admin/registration"))
        .header("origin", "https://cyberdyne.example")
        .form(&[("csrf", token.as_str()), ("mode", "open")])
        .send()
        .await?;
    assert_eq!(res.status(), 403);
    let res = alice.post(url(&server, "/admin/registration")).form(&[("csrf", token.as_str()), ("mode", "open")]).send().await?;
    assert_eq!(res.status(), 303, "a user session is no admin session");
    assert_eq!(server.state.registration()?, Registration::Closed);

    let log = server.state.store.audit_log(100)?;
    for action in ["account_locked", "account_unlocked", "store_limit_set", "registration_set", "invite_made"] {
        assert!(log.iter().any(|e| e.action == action), "no {action} in the audit log");
    }
    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn wrong_sign_ins_lock_the_address_out_of_admin() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), &MasterKey::generate()?, |c| {
        c.limits.admin_failures = 3;
        c.limits.admin_lockout_seconds = 3600;
    })
    .await;
    let one_time = server.admin_password.clone().unwrap();
    let http = browser(&server);
    for _ in 0..3 {
        assert_eq!(admin_login(&server, &http, "wrong password", "").await.status(), 401);
    }
    let res = http.get(url(&server, "/admin/login")).send().await?;
    assert_eq!(res.status(), 403);
    assert_eq!(res.headers()["retry-after"], "3600");
    assert_eq!(admin_login(&server, &http, &one_time, "").await.status(), 403, "the right password also waits");
    assert_eq!(http.get(url(&server, "/login")).send().await?.status(), 200, "the pages of the users stay open");
    assert!(server.state.store.audit_log(50)?.iter().any(|e| e.action == "admin_address_locked_out"));
    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn admin_has_its_own_rate_limit_and_list_of_networks() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), &MasterKey::generate()?, |c| c.limits.admin_requests_per_minute = 3).await;
    let http = browser(&server);
    for _ in 0..3 {
        assert_eq!(http.get(url(&server, "/admin/login")).send().await?.status(), 200);
    }
    let res = http.get(url(&server, "/admin/login")).send().await?;
    assert_eq!(res.status(), 429);
    assert!(res.headers().contains_key("retry-after"));
    assert_eq!(http.get(url(&server, "/login")).send().await?.status(), 200, "the limit is for /admin only");
    server.stop().await;

    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), &MasterKey::generate()?, |c| c.admin_allow = vec!["10.0.0.0/8".parse().unwrap()]).await;
    let http = browser(&server);
    assert_eq!(http.get(url(&server, "/admin/login")).send().await?.status(), 404, "the loopback address is not in the list");
    assert_eq!(http.get(url(&server, "/login")).send().await?.status(), 200);
    server.stop().await;
    Ok(())
}

/// A browser sends the origin of the page and Sec-Fetch-Site with each form. With the
/// referrer policy no-referrer it sent "Origin: null", and the server refused each form (F043).
#[tokio::test]
async fn forms_with_the_headers_of_a_browser_work() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), &MasterKey::generate()?, |_| {}).await;
    let one_time = server.admin_password.clone().unwrap();
    let http = browser(&server);
    let page = http.get(url(&server, "/admin/login")).send().await?;
    assert_eq!(page.headers()["referrer-policy"], "same-origin", "the browser sends the origin to this site");
    let origin = server.state.origin.clone();
    let post = |path: &str, origin: &str, site: &str| {
        http.post(url(&server, path))
            .header("origin", origin)
            .header("sec-fetch-site", site)
            .form(&[("password", one_time.as_str()), ("code", "")])
    };
    assert_eq!(post("/admin/login", "null", "same-origin").send().await?.status(), 403, "no origin is no proof");
    assert_eq!(post("/admin/login", &origin, "cross-site").send().await?.status(), 403);
    assert_eq!(post("/admin/login", &origin, "same-site").send().await?.status(), 403, "a different host of the same site");
    let res = post("/admin/login", &origin, "same-origin").send().await?;
    assert_eq!(res.status(), 200);
    assert!(res.text().await?.contains("Set up the admin account"));
    // The same check holds for the sign-in of the users.
    let res = http
        .post(url(&server, "/login"))
        .header("origin", &origin)
        .header("sec-fetch-site", "same-origin")
        .form(&[("name", "nobody"), ("password", "x"), ("code", ""), ("next", "")])
        .send()
        .await?;
    assert_eq!(res.status(), 401, "the form reaches the check of the password");
    server.stop().await;
    Ok(())
}

/// F063: the connection log. A web sign-in, a device with its sync requests and its live
/// channel, and an AI agent show on /admin/connections with the address and the counts, and
/// with no content: no tool and no note.
#[tokio::test]
async fn the_administrator_sees_from_where_and_how_often_users_connect() -> AnyResult<()> {
    use serde_json::{Value, json};
    const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const CALLBACK: &str = "http://127.0.0.1/callback";
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), &MasterKey::generate()?, |_| {}).await;
    let admin = browser(&server);
    first_sign_in(&server, &admin).await;
    let secret = user(&server, "alice")?;
    user(&server, "bob")?;
    let web = browser(&server);
    assert_eq!(user_login(&server, &web, "alice", USER_PASSWORD, &totp::code(&secret, now_step())).await.status(), 303);

    // A device: two sync requests, one with a forwarded address that the server must not trust,
    // and its live channel.
    let alice_id = server.state.store.user_named("alice")?.unwrap().id;
    let store = &server.state.store;
    let client = store.register_client("Laptop", &[CALLBACK.to_string()])?;
    let code = store.new_code(&alice_id, &client, CALLBACK, &chaoz_server::oauth::challenge(VERIFIER), "account", "Laptop")?;
    let laptop = store.exchange_code(&code, &client, CALLBACK, VERIFIER).map_err(|_| "exchange")?.access;
    let http = browser(&server);
    assert_eq!(http.get(url(&server, "/v1/sync/notes?since=0")).bearer_auth(&laptop).send().await?.status(), 200);
    let res = http.get(url(&server, "/v1/sync/notes?since=0")).bearer_auth(&laptop).header("x-forwarded-for", "203.0.113.9").send().await?;
    assert_eq!(res.status(), 200);
    let live = http.get(url(&server, "/v1/live/events")).bearer_auth(&laptop).send().await?;
    assert_eq!(live.status(), 200);
    drop(live);

    // An AI agent with the long token of an endpoint: initialize and one call.
    let res = http.post(url(&server, "/v1/endpoints")).bearer_auth(&laptop).json(&json!({ "name": "Claude" })).send().await?;
    let id = res.json::<Value>().await?["id"].as_str().unwrap().to_string();
    let res = http.post(url(&server, &format!("/v1/endpoints/{id}/token"))).bearer_auth(&laptop).send().await?;
    let token = res.json::<Value>().await?["token"].as_str().unwrap().to_string();
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude-code", "title": "Claude Code" } } });
    let call = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "list_notes", "arguments": {} } });
    for msg in [init, call] {
        assert_eq!(http.post(url(&server, &format!("/mcp/{id}"))).bearer_auth(&token).json(&msg).send().await?.status(), 200);
    }

    let page = admin.get(url(&server, "/admin/connections?days=7")).send().await?.text().await?;
    let rows = between(&page, "<tbody id=\"connections\">", "</tbody>");
    let row = |kind: &str| rows.split("</tr>").find(|r| r.contains(&format!("data-kind=\"{kind}\""))).unwrap_or_else(|| panic!("no {kind} row: {rows}")).to_string();
    // The user, the kind, the name, the sign-in, the address, the connects, and the requests.
    assert!(row("web").contains("<td>alice</td><td>web</td><td>-</td><td>password</td><td>127.0.0.1</td><td class=\"num\">1</td><td class=\"num\">0</td>"), "{rows}");
    let device = row("device");
    assert!(device.contains("<td>Laptop</td><td>oauth</td><td>127.0.0.1</td><td class=\"num\">1</td>"), "the live channel is a connect: {device}");
    assert!(!device.contains("<td class=\"num\">1</td><td class=\"num\">1</td>"), "the device made more requests than one: {device}");
    assert!(row("agent").contains("<td>Claude Code</td><td>token</td><td>127.0.0.1</td><td class=\"num\">1</td><td class=\"num\">2</td>"), "{rows}");
    assert!(!page.contains("203.0.113.9"), "a forwarded address counts only from a trusted proxy");
    assert!(!page.contains("list_notes"), "no tool in the log");
    assert!(between(&page, "<tbody id=\"totals\">", "</tbody>").contains(">alice</a></td><td class=\"num\">1</td>"), "{page}");

    // The filters: a user, and a kind.
    let page = admin.get(url(&server, "/admin/connections?user=bob")).send().await?.text().await?;
    assert_eq!(between(&page, "<tbody id=\"connections\">", "</tbody>").trim(), "");
    let page = admin.get(url(&server, "/admin/connections?kind=agent")).send().await?.text().await?;
    assert!(!between(&page, "<tbody id=\"connections\">", "</tbody>").contains("data-kind=\"web\""));

    // A failed sign-in shows with its address.
    assert_eq!(user_login(&server, &browser(&server), "alice", "wrong password", "000000").await.status(), 401);
    let page = admin.get(url(&server, "/admin/connections")).send().await?.text().await?;
    assert!(between(&page, "<tbody id=\"failed\">", "</tbody>").contains("sign_in_failed"), "{page}");

    // The user sees the own connections on the account page (F064), and not those of bob.
    let page = web.get(url(&server, "/account")).send().await?.text().await?;
    let own = between(&page, "<tbody id=\"connections\">", "</tbody>");
    assert!(own.contains("<td>Claude Code</td><td>token</td><td>127.0.0.1</td><td class=\"num\">1</td><td class=\"num\">2</td>"), "{own}");
    assert!(own.contains("data-kind=\"device\""));

    // Only the administrator sees the page.
    assert_eq!(web.get(url(&server, "/admin/connections")).send().await?.status(), 303);

    // Rows older than the days of the configuration go.
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64;
    let old = chaoz_server::connections::Seen { user_id: &alice_id, kind: chaoz_server::connections::Kind::Web, source: "", name: "", addr: "127.0.0.2".parse()?, how: "password", connect: true };
    store.connection(&old, now - 100 * 24 * 3600 * 1000)?;
    store.flush_connections(now)?;
    assert!(store.connections(366, Some("alice"), None, 100)?.iter().any(|r| r.addr == "127.0.0.2"));
    assert!(store.prune_connections(90, now)? >= 1);
    assert!(!store.connections(366, Some("alice"), None, 100)?.iter().any(|r| r.addr == "127.0.0.2"));
    server.stop().await;
    Ok(())
}
