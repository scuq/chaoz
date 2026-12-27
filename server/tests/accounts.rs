//! F030: accounts, sign-in, and OAuth. Each test starts a server on a free port of the loopback
//! address and uses it as a browser, a client, or an agent does: with requests only.

use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::{self, MasterKey};
use chaoz_server::serve::{self, Running};
use chaoz_server::{oauth, totp};
use data_encoding::{BASE32_NOPAD, BASE64URL_NOPAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const PASSWORD: &str = "correct horse battery staple";
const WRONG: &str = "The name, the password, or the code is wrong.";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CALLBACK: &str = "http://127.0.0.1:51234/callback";

/// The public address must have the port of the listener: the test takes a free port first.
async fn start(dir: &Path, registration: Registration) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        registration,
        ..Config::default()
    };
    serve::start(config, &MasterKey::generate().unwrap()).await.unwrap()
}

fn url(server: &Running, path: &str) -> String {
    format!("{}{path}", server.state.origin)
}

/// A browser: it keeps cookies, follows no redirect, and trusts only the certificate of the server.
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

/// The text between two marks of a page.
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

fn location(res: &reqwest::Response) -> String {
    res.headers()["location"].to_str().unwrap().to_string()
}

/// An account with a password and an authenticator app.
struct Account {
    name: String,
    secret: Vec<u8>,
    codes: Vec<String>,
    /// The step of the last TOTP code that the test used. Each code works one time.
    step: u64,
}

impl Account {
    /// A code that the server did not see before.
    fn code(&mut self) -> String {
        self.step = (self.step + 1).max(now_step());
        totp::code(&self.secret, self.step)
    }
}

/// The first form of the registration. Gives the answer.
async fn register_form(server: &Running, http: &reqwest::Client, name: &str, invite: &str, password: &str) -> reqwest::Response {
    let form = [("invite", invite), ("name", name), ("password", password), ("password_again", password)];
    http.post(url(server, "/register")).form(&form).send().await.unwrap()
}

/// Makes an account with a password and a TOTP secret, as a user with an authenticator app.
/// The browser is signed in then.
async fn signup(server: &Running, http: &reqwest::Client, name: &str, invite: &str) -> Account {
    let res = register_form(server, http, name, invite, PASSWORD).await;
    assert_eq!(res.status(), 200);
    let page = res.text().await.unwrap();
    assert!(page.contains("data:image/svg+xml;base64,"), "the page shows the QR code");
    let secret = BASE32_NOPAD.decode(between(&page, "id=\"totp-secret\" class=\"secret\">", "<").as_bytes()).unwrap();
    let step = now_step();
    let form = [("pending", field(&page, "pending")), ("code", &totp::code(&secret, step))];
    let res = http.post(url(server, "/register/totp")).form(&form).send().await.unwrap();
    assert_eq!(res.status(), 200);
    let page = res.text().await.unwrap();
    let codes: Vec<String> = between(&page, "<ul class=\"codes\">", "</ul>").split("<li>").skip(1).map(|c| c.trim_end_matches("</li>").to_string()).collect();
    assert_eq!(codes.len(), 10, "{page}");
    Account { name: name.into(), secret, codes, step }
}

async fn login(server: &Running, http: &reqwest::Client, name: &str, password: &str, code: &str) -> reqwest::Response {
    let form = [("name", name), ("password", password), ("code", code), ("next", "")];
    http.post(url(server, "/login")).form(&form).send().await.unwrap()
}

async fn logout(server: &Running, http: &reqwest::Client) {
    let page = http.get(url(server, "/account")).send().await.unwrap().text().await.unwrap();
    let res = http.post(url(server, "/logout")).form(&[("csrf", field(&page, "csrf"))]).send().await.unwrap();
    assert_eq!(res.status(), 303);
    assert_eq!(http.get(url(server, "/account")).send().await.unwrap().status(), 303, "no session after the sign-out");
}

async fn register_client(server: &Running, http: &reqwest::Client, name: &str) -> String {
    let body = json!({ "client_name": name, "redirect_uris": ["http://127.0.0.1/callback"], "token_endpoint_auth_method": "none" });
    let res = http.post(url(server, "/oauth/register")).json(&body).send().await.unwrap();
    assert_eq!(res.status(), 201);
    res.json::<Value>().await.unwrap()["client_id"].as_str().unwrap().to_string()
}

fn authorize_path(client_id: &str) -> String {
    let mut u = url::Url::parse("https://localhost/oauth/authorize").unwrap();
    u.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", CALLBACK)
        .append_pair("code_challenge", &oauth::challenge(VERIFIER))
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", "state-4711");
    format!("{}?{}", u.path(), u.query().unwrap())
}

/// The consent step of a browser that is signed in. Gives the authorization code.
async fn approve(server: &Running, http: &reqwest::Client, client_id: &str, name: &str) -> String {
    let res = http.get(url(server, &authorize_path(client_id))).send().await.unwrap();
    assert_eq!(res.status(), 200);
    let page = res.text().await.unwrap();
    let mut form: Vec<(&str, &str)> =
        ["response_type", "client_id", "redirect_uri", "code_challenge", "code_challenge_method", "scope", "state", "csrf"].iter().map(|n| (*n, field(&page, n))).collect();
    form.extend([("name", name), ("decision", "allow")]);
    let res = http.post(url(server, "/oauth/authorize")).form(&form).send().await.unwrap();
    assert_eq!(res.status(), 303);
    let back = url::Url::parse(&location(&res)).unwrap();
    assert!(back.as_str().starts_with(CALLBACK), "{back}");
    let pairs: std::collections::HashMap<String, String> = back.query_pairs().into_owned().collect();
    assert_eq!(pairs["state"], "state-4711");
    assert_eq!(pairs["iss"], server.state.origin);
    pairs["code"].clone()
}

async fn token(server: &Running, http: &reqwest::Client, form: &[(&str, &str)]) -> (reqwest::StatusCode, Value) {
    let res = http.post(url(server, "/oauth/token")).form(form).send().await.unwrap();
    let status = res.status();
    assert_eq!(res.headers()["cache-control"], "no-store");
    (status, res.json().await.unwrap())
}

async fn exchange(server: &Running, http: &reqwest::Client, client_id: &str, code: &str, verifier: &str) -> (reqwest::StatusCode, Value) {
    let form = [("grant_type", "authorization_code"), ("code", code), ("redirect_uri", CALLBACK), ("client_id", client_id), ("code_verifier", verifier)];
    token(server, http, &form).await
}

async fn refresh(server: &Running, http: &reqwest::Client, client_id: &str, refresh_token: &str) -> (reqwest::StatusCode, Value) {
    token(server, http, &[("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("client_id", client_id)]).await
}

/// Connects a client for the user of the browser. Gives the client id and the tokens.
async fn connect(server: &Running, http: &reqwest::Client, name: &str) -> (String, Value) {
    let client_id = register_client(server, http, name).await;
    let code = approve(server, http, &client_id, name).await;
    let (status, tokens) = exchange(server, http, &client_id, &code, VERIFIER).await;
    assert_eq!(status, 200, "{tokens}");
    (client_id, tokens)
}

/// The status of a request with an access token, with no cookie.
async fn with_token(server: &Running, access: &str) -> reqwest::StatusCode {
    browser(server).get(url(server, "/v1/account")).bearer_auth(access).send().await.unwrap().status()
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_else(|| panic!("no {key} in {v}")).to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn registration_follows_the_setting_of_the_operator() -> AnyResult<()> {
    // Closed: no account, also with an invite.
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Closed).await;
    let http = browser(&server);
    let invite = server.state.store.new_invite(None, 7)?;
    assert_eq!(http.get(url(&server, "/register")).send().await?.status(), 403);
    assert_eq!(register_form(&server, &http, "alice", &invite, PASSWORD).await.status(), 403);
    assert!(server.state.store.users()?.is_empty());
    assert!(!http.get(url(&server, "/login")).send().await?.text().await?.contains("/register"), "no link to a closed registration");
    server.stop().await;

    // Invite: one account for each invite of the operator.
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Invite).await;
    let http = browser(&server);
    assert_eq!(http.get(url(&server, "/register")).send().await?.status(), 403);
    assert_eq!(register_form(&server, &http, "alice", "", PASSWORD).await.status(), 403);
    assert_eq!(register_form(&server, &http, "alice", "not-an-invite", PASSWORD).await.status(), 403);
    let invite = server.state.store.new_invite(None, 7)?;
    assert_eq!(http.get(url(&server, &format!("/register?invite={invite}"))).send().await?.status(), 200);
    signup(&server, &http, "alice", &invite).await;
    assert_eq!(register_form(&server, &browser(&server), "bob", &invite, PASSWORD).await.status(), 403, "an invite makes one account");
    assert_eq!(server.state.store.users()?.len(), 1);
    server.stop().await;

    // Open: each visitor. The first account is an ordinary account (ADR-033).
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    signup(&server, &browser(&server), "alice", "").await;
    signup(&server, &browser(&server), "bob", "").await;
    let users = server.state.store.users()?;
    assert_eq!(users.iter().map(|u| (u.name.as_str(), u.admin)).collect::<Vec<_>>(), [("alice", false), ("bob", false)]);

    let http = browser(&server);
    for (name, password, why) in [("alice", PASSWORD, "not free"), ("Al ice", PASSWORD, "3 to 32 characters"), ("carol", "short", "12 to 200 characters")] {
        let res = register_form(&server, &http, name, "", password).await;
        assert_eq!(res.status(), 400);
        assert!(res.text().await?.contains(why), "{name}: {why}");
    }
    let form = [("invite", ""), ("name", "carol"), ("password", PASSWORD), ("password_again", "a different password")];
    assert_eq!(http.post(url(&server, "/register")).form(&form).send().await?.status(), 400);

    // A password with no second factor makes no account: a wrong code at the TOTP step ends it.
    let page = register_form(&server, &http, "carol", "", PASSWORD).await.text().await?;
    let mut pending = field(&page, "pending").to_string();
    for n in 0..5 {
        let res = http.post(url(&server, "/register/totp")).form(&[("pending", pending.as_str()), ("code", "000000")]).send().await?;
        assert_eq!(res.status(), 400);
        let page = res.text().await?;
        if n < 4 {
            pending = field(&page, "pending").to_string();
        } else {
            assert!(page.contains("Start the registration again"), "{page}");
        }
    }
    assert_eq!(server.state.store.users()?.len(), 2, "carol has no account");
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_user_signs_in_with_a_password_and_a_second_factor() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    let mut alice = signup(&server, &http, "alice", "").await;
    let page = http.get(url(&server, "/account")).send().await?;
    assert_eq!(page.headers()["cache-control"], "no-store");
    assert!(page.headers()["content-security-policy"].to_str()?.contains("script-src 'self'"));
    let page = page.text().await?;
    assert!(page.contains("signed in as <strong>alice</strong>."), "{page}");
    logout(&server, &http).await;

    // The cookie of the session is for this host, HTTPS, and no script.
    let code = alice.code();
    let res = login(&server, &http, "alice", PASSWORD, &code).await;
    assert_eq!((res.status(), location(&res).as_str()), (reqwest::StatusCode::SEE_OTHER, "/account"));
    let cookie = res.headers()["set-cookie"].to_str()?.to_string();
    for part in ["__Host-chaoz=", "Secure", "HttpOnly", "SameSite=Lax", "Path=/"] {
        assert!(cookie.contains(part), "{cookie}");
    }
    assert_eq!(http.get(url(&server, "/account")).send().await?.status(), 200);

    // A code works one time. A password with no code, and a code with a wrong password, fail.
    let other = browser(&server);
    for (password, second) in [(PASSWORD, code.as_str()), (PASSWORD, ""), (PASSWORD, "000000"), ("a wrong password", alice.codes[0].as_str())] {
        let res = login(&server, &other, "alice", password, second).await;
        assert_eq!(res.status(), 401, "{password} / {second}");
        assert!(res.text().await?.contains(WRONG));
    }
    assert_eq!(other.get(url(&server, "/account")).send().await?.status(), 303, "no session after a wrong try");

    // A recovery code is the second factor one time.
    assert_eq!(login(&server, &other, "alice", PASSWORD, &alice.codes[0]).await.status(), 303);
    assert_eq!(other.get(url(&server, "/account")).send().await?.status(), 200);
    assert_eq!(login(&server, &browser(&server), "alice", PASSWORD, &alice.codes[0]).await.status(), 401);

    // New recovery codes: the old codes stop.
    let page = other.get(url(&server, "/account")).send().await?.text().await?;
    let res = other.post(url(&server, "/account/recovery")).form(&[("csrf", field(&page, "csrf"))]).send().await?;
    let new_code = between(&res.text().await?, "<ul class=\"codes\"><li>", "</li>").to_string();
    assert_eq!(login(&server, &browser(&server), "alice", PASSWORD, &alice.codes[1]).await.status(), 401);
    assert_eq!(login(&server, &browser(&server), "alice", PASSWORD, &new_code).await.status(), 303);

    // A form with no token of the session, or from a different site, does nothing.
    assert_eq!(other.post(url(&server, "/account/recovery")).form(&[("csrf", "wrong")]).send().await?.status(), 403);
    let res = other.post(url(&server, "/account/recovery")).header("origin", "https://cyberdyne.example").form(&[("csrf", field(&page, "csrf"))]).send().await?;
    assert_eq!(res.status(), 403);

    let log = server.state.store.audit_for("alice", 50)?;
    assert!(log.iter().any(|e| e.action == "signed_in" && e.detail == "password" && e.addr == "127.0.0.1"));
    assert!(log.iter().any(|e| e.action == "sign_in_failed"));
    assert!(log.iter().all(|e| !e.detail.contains(PASSWORD)), "the audit log has no password");
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_passwords_slow_the_next_try_and_show_no_account() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let mut alice = signup(&server, &browser(&server), "alice", "").await;
    let http = browser(&server);

    // An account that is there and a name with no account give the same answer.
    let known = login(&server, &http, "alice", "a wrong password", "123456").await;
    let unknown = login(&server, &http, "nobody", "a wrong password", "123456").await;
    assert_eq!((known.status(), unknown.status()), (reqwest::StatusCode::UNAUTHORIZED, reqwest::StatusCode::UNAUTHORIZED));
    assert_eq!(known.text().await?, unknown.text().await?);

    let mut statuses = vec![401];
    for _ in 1..20 {
        statuses.push(login(&server, &http, "alice", "a wrong password", "123456").await.status().as_u16());
    }
    assert_eq!(statuses[..5], [401; 5], "the first tries have no delay");
    assert_eq!(statuses[5..], [429; 15], "then each try must wait");

    // After 20 wrong passwords the right password must wait also, for minutes.
    let code = alice.code();
    let res = login(&server, &http, "alice", PASSWORD, &code).await;
    assert_eq!(res.status(), 429);
    let wait: u64 = res.headers()["retry-after"].to_str()?.parse()?;
    assert!((60..=900).contains(&wait), "{wait}");
    assert!(res.text().await?.contains("Wait"));

    // A name with no account gets the same delay.
    let other = browser(&server);
    let mut last = 0;
    for _ in 0..7 {
        last = login(&server, &other, "nobody", "a wrong password", "123456").await.status().as_u16();
    }
    assert_eq!(last, 429);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_gets_tokens_with_the_code_flow_and_pkce() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    let origin = server.state.origin.clone();

    // Discovery: a client finds each endpoint from the public address.
    let meta: Value = http.get(url(&server, "/.well-known/oauth-authorization-server")).send().await?.json().await?;
    assert_eq!(meta["issuer"], origin);
    assert_eq!(meta["authorization_endpoint"], format!("{origin}/oauth/authorize"));
    assert_eq!(meta["token_endpoint"], format!("{origin}/oauth/token"));
    assert_eq!(meta["registration_endpoint"], format!("{origin}/oauth/register"));
    assert_eq!(meta["code_challenge_methods_supported"], json!(["S256"]));
    assert_eq!(meta["token_endpoint_auth_methods_supported"], json!(["none"]));
    let res = http.get(url(&server, "/.well-known/oauth-protected-resource")).header("origin", "https://cyberdyne.example").send().await?;
    assert_eq!(res.headers()["access-control-allow-origin"], "*", "a client in a browser reads the metadata");
    assert_eq!(res.json::<Value>().await?["authorization_servers"], json!([origin]));
    let res = http.get(url(&server, "/v1/account")).send().await?;
    assert_eq!(res.status(), 401);
    assert_eq!(res.headers()["www-authenticate"], format!("Bearer resource_metadata=\"{origin}/.well-known/oauth-protected-resource\""));

    // Registration of a client at run time.
    for bad in [json!({ "redirect_uris": [] }), json!({ "redirect_uris": ["http://cyberdyne.example/cb"] }), json!({ "redirect_uris": ["javascript:alert(1)"] })] {
        assert_eq!(http.post(url(&server, "/oauth/register")).json(&bad).send().await?.status(), 400, "{bad}");
    }
    let secret = json!({ "redirect_uris": [CALLBACK], "token_endpoint_auth_method": "client_secret_basic" });
    assert_eq!(http.post(url(&server, "/oauth/register")).json(&secret).send().await?.status(), 400);
    let client_id = register_client(&server, &http, "chaoz <for> macOS").await;

    // A wrong client or redirect address stays on the server. Each other error goes to the client.
    let path = authorize_path(&client_id);
    assert_eq!(http.get(url(&server, &authorize_path("no-such-client"))).send().await?.status(), 400);
    assert_eq!(http.get(url(&server, &path.replace("127.0.0.1", "cyberdyne.example"))).send().await?.status(), 400);
    for (change, error) in [(("S256", "plain"), "invalid_request"), (("response_type=code", "response_type=token"), "unsupported_response_type")] {
        let res = http.get(url(&server, &path.replace(change.0, change.1))).send().await?;
        assert_eq!(res.status(), 303);
        assert!(location(&res).starts_with(CALLBACK) && location(&res).contains(&format!("error={error}")), "{}", location(&res));
    }
    let res = http.get(url(&server, &format!("{path}&scope=everything"))).send().await?;
    assert!(location(&res).contains("error=invalid_scope"));

    // With no session the browser goes to the sign-in page and comes back to the consent page.
    let res = http.get(url(&server, &path)).send().await?;
    assert_eq!(res.status(), 303);
    let to_login = location(&res);
    assert!(to_login.starts_with("/login?next=%2Foauth%2Fauthorize%3F"), "{to_login}");
    let mut alice = signup(&server, &browser(&server), "alice", "").await;
    let page = http.get(url(&server, &to_login)).send().await?.text().await?;
    let next = field(&page, "next").replace("&amp;", "&");
    assert_eq!(next, path);
    let code = alice.code();
    let form = [("name", "alice"), ("password", PASSWORD), ("code", code.as_str()), ("next", next.as_str())];
    let res = http.post(url(&server, "/login")).form(&form).send().await?;
    assert_eq!(location(&res), path);
    let consent = http.get(url(&server, &path)).send().await?.text().await?;
    assert!(consent.contains("chaoz &lt;for&gt; macOS") && !consent.contains("<for>"), "the name of the client is text");
    assert!(consent.contains("<strong>127.0.0.1</strong>"), "the page shows where the browser goes");

    // Refuse: the client gets an error and no code.
    let mut form: Vec<(&str, &str)> = ["response_type", "client_id", "redirect_uri", "code_challenge", "code_challenge_method", "scope", "state", "csrf"].iter().map(|n| (*n, field(&consent, n))).collect();
    form.push(("decision", "deny"));
    let res = http.post(url(&server, "/oauth/authorize")).form(&form).send().await?;
    assert!(location(&res).contains("error=access_denied") && !location(&res).contains("code="));
    form.retain(|(k, _)| *k != "csrf" && *k != "decision");
    form.extend([("csrf", "wrong"), ("decision", "allow")]);
    assert_eq!(http.post(url(&server, "/oauth/authorize")).form(&form).send().await?.status(), 403, "a form from a different page");

    // A wrong verifier gets no token and ends the code.
    let code = approve(&server, &http, &client_id, "Laptop").await;
    let (status, body) = exchange(&server, &http, &client_id, &code, &"x".repeat(43)).await;
    assert_eq!((status.as_u16(), body["error"].as_str()), (400, Some("invalid_grant")));
    assert_eq!(exchange(&server, &http, &client_id, &code, VERIFIER).await.0, 400);

    // The right verifier gets the tokens. The code works one time: a second use revokes them.
    let code = approve(&server, &http, &client_id, "Laptop").await;
    assert_eq!(exchange(&server, &http, "a-different-client", &code, VERIFIER).await.0, 400);
    let code = approve(&server, &http, &client_id, "Laptop").await;
    let (status, tokens) = exchange(&server, &http, &client_id, &code, VERIFIER).await;
    assert_eq!(status, 200);
    assert_eq!((tokens["token_type"].as_str(), tokens["expires_in"].as_i64(), tokens["scope"].as_str()), (Some("Bearer"), Some(600), Some("account")));
    let res = browser(&server).get(url(&server, "/v1/account")).bearer_auth(text(&tokens, "access_token")).send().await?;
    assert_eq!(res.status(), 200);
    let me: Value = res.json().await?;
    assert_eq!((me["name"].as_str(), me["connection"]["name"].as_str()), (Some("alice"), Some("Laptop")));
    assert_eq!(exchange(&server, &http, &client_id, &code, VERIFIER).await.0, 400, "a code works one time");
    assert_eq!(with_token(&server, &text(&tokens, "access_token")).await, 401, "the second use revoked the grant");
    assert_eq!(refresh(&server, &http, &client_id, &text(&tokens, "refresh_token")).await.0, 400);
    assert!(server.state.store.grants(&server.state.store.user_named("alice")?.unwrap().id)?.is_empty());
    server.stop().await;
    Ok(())
}

/// F113: the iOS app registers chaoz://callback, and the browser of ASWebAuthenticationSession
/// comes back to exactly this address with the code (ADR-048).
#[tokio::test(flavor = "multi_thread")]
async fn the_ios_app_signs_in_with_its_custom_scheme_redirect() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    signup(&server, &http, "alice", "").await;
    for bad in ["chaoz://callback/x", "chaoz://callback?x=1", "chaoz://other", "evil://callback"] {
        let body = json!({ "client_name": "chaoz on iPhone", "redirect_uris": [bad], "token_endpoint_auth_method": "none" });
        assert_eq!(http.post(url(&server, "/oauth/register")).json(&body).send().await?.status(), 400, "{bad}");
    }
    let app = oauth::APP_CALLBACK;
    let body = json!({ "client_name": "chaoz on iPhone", "redirect_uris": [app], "token_endpoint_auth_method": "none" });
    let res = http.post(url(&server, "/oauth/register")).json(&body).send().await?;
    assert_eq!(res.status(), 201);
    let client_id = text(&res.json::<Value>().await?, "client_id");

    // A different redirect stays on the server; the registered one goes back to the app.
    let path = authorize_path(&client_id);
    assert_eq!(http.get(url(&server, &path)).send().await?.status(), 400, "the loopback address is not registered");
    let path = path.replace(&format!("redirect_uri={}", url::form_urlencoded::byte_serialize(CALLBACK.as_bytes()).collect::<String>()),
                            &format!("redirect_uri={}", url::form_urlencoded::byte_serialize(app.as_bytes()).collect::<String>()));
    assert_eq!(http.get(url(&server, &path.replace("callback", "callback%2Fx"))).send().await?.status(), 400);
    let consent = || async {
        let page = http.get(url(&server, &path)).send().await.unwrap().text().await.unwrap();
        assert_eq!(field(&page, "redirect_uri"), app);
        assert!(page.contains("the browser goes to <strong>the chaoz app</strong>"), "{page}");
        let mut form: Vec<(&str, &str)> =
            ["response_type", "client_id", "redirect_uri", "code_challenge", "code_challenge_method", "scope", "state", "csrf"].iter().map(|n| (*n, field(&page, n))).collect();
        form.extend([("name", "chaoz on iPhone"), ("decision", "allow")]);
        let res = http.post(url(&server, "/oauth/authorize")).form(&form).send().await.unwrap();
        assert_eq!(res.status(), 303);
        let back = location(&res);
        assert!(back.starts_with("chaoz://callback?"), "{back}");
        let pairs: std::collections::HashMap<String, String> = url::Url::parse(&back).unwrap().query_pairs().into_owned().collect();
        assert_eq!(pairs["state"], "state-4711");
        pairs["code"].clone()
    };
    let form = |code: &str, redirect: &str| -> Vec<(String, String)> {
        [("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect), ("client_id", &client_id), ("code_verifier", VERIFIER)]
            .iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    };

    // The code is good only with the redirect of the app.
    let wrong = form(&consent().await, CALLBACK);
    let wrong: Vec<(&str, &str)> = wrong.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(token(&server, &http, &wrong).await.0, 400);
    let good = form(&consent().await, app);
    let good: Vec<(&str, &str)> = good.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let (status, tokens) = token(&server, &http, &good).await;
    assert_eq!(status, 200, "{tokens}");
    assert_eq!(with_token(&server, &text(&tokens, "access_token")).await, 200);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reused_refresh_token_revokes_the_grant() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    signup(&server, &http, "alice", "").await;
    let (client_id, first) = connect(&server, &http, "Laptop").await;

    // A refresh gives new tokens. The old access token stops.
    let (status, second) = refresh(&server, &http, &client_id, &text(&first, "refresh_token")).await;
    assert_eq!(status, 200);
    assert_ne!(second["refresh_token"], first["refresh_token"], "the refresh token rotates");
    assert_ne!(second["access_token"], first["access_token"]);
    assert_eq!(with_token(&server, &text(&first, "access_token")).await, 401);
    assert_eq!(with_token(&server, &text(&second, "access_token")).await, 200);
    assert_eq!(refresh(&server, &http, "a-different-client", &text(&second, "refresh_token")).await.0, 400);
    let (status, third) = refresh(&server, &http, &client_id, &text(&second, "refresh_token")).await;
    assert_eq!(status, 200, "the token of a different client changed nothing");

    // A thief uses the first refresh token again: the grant ends for the thief and the client.
    let (status, body) = refresh(&server, &http, &client_id, &text(&first, "refresh_token")).await;
    assert_eq!((status.as_u16(), body["error"].as_str()), (400, Some("invalid_grant")));
    assert_eq!(with_token(&server, &text(&third, "access_token")).await, 401);
    assert_eq!(refresh(&server, &http, &client_id, &text(&third, "refresh_token")).await.0, 400);
    let page = http.get(url(&server, "/account")).send().await?.text().await?;
    assert!(page.contains("No device and no agent is connected."), "{page}");
    assert!(server.state.store.audit_log(20)?.iter().any(|e| e.action == "token_refused" && e.detail.contains("used a second time")));
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_user_sees_each_connection_and_revokes_one() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    signup(&server, &http, "alice", "").await;
    let (laptop_client, laptop) = connect(&server, &http, "Laptop").await;
    let (_, phone) = connect(&server, &http, "Phone").await;
    let (agent_client, agent) = connect(&server, &http, "Agent").await;

    // A different user sees no connection of alice and revokes none.
    let bob = browser(&server);
    signup(&server, &bob, "bob", "").await;
    let bob_page = bob.get(url(&server, "/account")).send().await?.text().await?;
    assert!(bob_page.contains("No device and no agent is connected."));

    let page = http.get(url(&server, "/account")).send().await?.text().await?;
    for name in ["Laptop", "Phone", "Agent"] {
        assert!(page.contains(&format!("<td>{name}</td><td>Device: the account</td>")), "{name}");
    }
    let row = between(&page, "<td>Laptop</td>", "</tr>");
    let grant = between(row, "name=\"id\" value=\"", "\"");
    let res = bob.post(url(&server, "/account/revoke")).form(&[("csrf", field(&bob_page, "csrf")), ("id", grant)]).send().await?;
    assert_eq!(res.status(), 303);
    assert_eq!(with_token(&server, &text(&laptop, "access_token")).await, 200, "bob cannot revoke a connection of alice");
    assert_eq!(http.post(url(&server, "/account/revoke")).form(&[("csrf", "wrong"), ("id", grant)]).send().await?.status(), 403);

    let res = http.post(url(&server, "/account/revoke")).form(&[("csrf", field(&page, "csrf")), ("id", grant)]).send().await?;
    assert_eq!(res.status(), 303);
    assert_eq!(with_token(&server, &text(&laptop, "access_token")).await, 401);
    assert_eq!(refresh(&server, &http, &laptop_client, &text(&laptop, "refresh_token")).await.0, 400);
    assert_eq!(with_token(&server, &text(&phone, "access_token")).await, 200, "the other connections stay");

    // A client ends its own connection with its refresh token.
    let res = http.post(url(&server, "/oauth/revoke")).form(&[("token", text(&agent, "refresh_token"))]).send().await?;
    assert_eq!(res.status(), 200);
    assert_eq!(http.post(url(&server, "/oauth/revoke")).form(&[("token", "no-such-token")]).send().await?.status(), 200);
    assert_eq!(with_token(&server, &text(&agent, "access_token")).await, 401);
    assert_eq!(refresh(&server, &http, &agent_client, &text(&agent, "refresh_token")).await.0, 400);
    let page = http.get(url(&server, "/account")).send().await?.text().await?;
    let connections = between(&page, "<h2>Devices and agent connections</h2>", "<h2>");
    assert!(connections.contains("<td>Phone</td>") && !connections.contains("<td>Laptop</td>") && !connections.contains("<td>Agent</td>"), "{connections}");
    assert!(page.contains("connection revoked"), "the page shows the activity");
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_account_gets_no_token() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    let mut alice = signup(&server, &http, "alice", "").await;
    let (client_id, tokens) = connect(&server, &http, "Laptop").await;
    let waiting_client = register_client(&server, &http, "Phone").await;
    let waiting_code = approve(&server, &http, &waiting_client, "Phone").await;

    assert!(server.state.store.set_locked("alice", true)?);
    assert!(!server.state.store.set_locked("nobody", true)?);
    assert_eq!(with_token(&server, &text(&tokens, "access_token")).await, 401, "the access token stops");
    assert_eq!(refresh(&server, &http, &client_id, &text(&tokens, "refresh_token")).await.0, 400, "no new token");
    assert_eq!(exchange(&server, &http, &waiting_client, &waiting_code, VERIFIER).await.0, 400, "no token for a code from before");
    assert_eq!(http.get(url(&server, "/account")).send().await?.status(), 303, "the session ended");
    let res = http.get(url(&server, &authorize_path(&client_id))).send().await?;
    assert!(location(&res).starts_with("/login"), "no consent page");
    let code = alice.code();
    let res = login(&server, &http, "alice", PASSWORD, &code).await;
    assert_eq!(res.status(), 401);
    assert!(res.text().await?.contains(WRONG), "the answer does not show the lock");

    // The operator opens the account: the connection works again.
    assert!(server.state.store.set_locked("alice", false)?);
    let (status, again) = refresh(&server, &http, &client_id, &text(&tokens, "refresh_token")).await;
    assert_eq!(status, 200);
    assert_eq!(with_token(&server, &text(&again, "access_token")).await, 200);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_operator_resets_a_lost_second_factor() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Closed).await;
    let store = &server.state.store;
    let http = browser(&server);
    // The registration is closed: the operator made the account with the store of the server.
    let hash = chaoz_server::accounts::hash_password(PASSWORD)?;
    let secret = vec![7u8; 20];
    let signin = chaoz_server::accounts::SignIn::Password { hash, totp_secret: secret.clone(), totp_step: 0 };
    let (before, codes, _) = store.signup("00000000-0000-4000-8000-000000000001", "alice", None, true, &signin).unwrap();
    assert_eq!(login(&server, &http, "alice", PASSWORD, &totp::code(&secret, now_step())).await.status(), 303);

    assert!(store.reset_signin("nobody", 7)?.is_none());
    let invite = store.reset_signin("alice", 7)?.unwrap();
    assert_eq!(http.get(url(&server, "/account")).send().await?.status(), 303, "the sessions ended");
    for second in [totp::code(&secret, now_step() + 1), codes[0].clone()] {
        assert_eq!(login(&server, &http, "alice", PASSWORD, &second).await.status(), 401, "the old way to sign in is gone");
    }

    // The link of the operator sets a new password and a new app, for this account only.
    let page = http.get(url(&server, &format!("/register?invite={invite}"))).send().await?.text().await?;
    assert!(page.contains("Set a new way to sign in") && page.contains("<strong>alice</strong>"), "{page}");
    let mut alice = signup(&server, &http, "mallory", &invite).await;
    assert_eq!(alice.name, "mallory", "the form asked for a different name");
    let after = store.user_named("alice")?.unwrap();
    assert_eq!(after, before, "the same account as before");
    assert!(store.user_named("mallory")?.is_none());
    assert_ne!(alice.secret, secret);
    logout(&server, &http).await;
    let code = alice.code();
    assert_eq!(login(&server, &http, "alice", PASSWORD, &code).await.status(), 303);
    assert_eq!(http.get(url(&server, &format!("/register?invite={invite}"))).send().await?.status(), 403, "the link works one time");
    server.stop().await;
    Ok(())
}

/// A passkey authenticator in software: an ES256 key that answers as a browser with a platform
/// authenticator does. It checks nothing: the server must.
struct Authenticator {
    key: p256::ecdsa::SigningKey,
    credential: Vec<u8>,
    user: Vec<u8>,
    origin: String,
    count: u32,
}

impl Authenticator {
    fn new(server: &Running) -> Self {
        let key = loop {
            if let Ok(key) = p256::ecdsa::SigningKey::from_slice(&keys::random::<32>().unwrap()) {
                break key;
            }
        };
        Self { key, credential: keys::random::<16>().unwrap().to_vec(), user: Vec::new(), origin: server.state.origin.clone(), count: 0 }
    }

    fn client_data(&self, kind: &str, options: &Value) -> Vec<u8> {
        json!({ "type": kind, "challenge": options["challenge"], "origin": self.origin, "crossOrigin": false }).to_string().into_bytes()
    }

    /// The authenticator data: the hash of the host, the flags, the count, and for a new
    /// passkey the credential with its public key.
    fn authenticator_data(&mut self, options_rp: &str, attested: bool) -> Vec<u8> {
        use ciborium::Value as C;
        self.count += 1;
        let mut data = Sha256::digest(options_rp.as_bytes()).to_vec();
        // User present and user verified, and with a new passkey: credential data follows.
        data.push(if attested { 0x45 } else { 0x05 });
        data.extend(self.count.to_be_bytes());
        if attested {
            data.extend([0u8; 16]);
            data.extend((self.credential.len() as u16).to_be_bytes());
            data.extend(&self.credential);
            let point = self.key.verifying_key().to_sec1_point(false);
            let int = |n: i64| C::Integer(n.into());
            let cose = C::Map(vec![
                (int(1), int(2)),
                (int(3), int(-7)),
                (int(-1), int(1)),
                (int(-2), C::Bytes(point.x().unwrap().to_vec())),
                (int(-3), C::Bytes(point.y().unwrap().to_vec())),
            ]);
            ciborium::into_writer(&cose, &mut data).unwrap();
        }
        data
    }

    /// The answer of `navigator.credentials.create`.
    fn create(&mut self, options: &Value) -> Value {
        use ciborium::Value as C;
        let options = &options["publicKey"];
        assert_eq!(options["authenticatorSelection"]["residentKey"], "required", "the passkey must work with no name");
        assert_eq!(options["authenticatorSelection"]["userVerification"], "required");
        assert!(options["pubKeyCredParams"].as_array().unwrap().iter().any(|p| p["alg"] == -7));
        self.user = BASE64URL_NOPAD.decode(options["user"]["id"].as_str().unwrap().as_bytes()).unwrap();
        let auth_data = self.authenticator_data(options["rp"]["id"].as_str().unwrap(), true);
        let object = C::Map(vec![
            (C::Text("fmt".into()), C::Text("none".into())),
            (C::Text("attStmt".into()), C::Map(vec![])),
            (C::Text("authData".into()), C::Bytes(auth_data)),
        ]);
        let mut attestation = Vec::new();
        ciborium::into_writer(&object, &mut attestation).unwrap();
        let id = BASE64URL_NOPAD.encode(&self.credential);
        json!({
            "id": id, "rawId": id, "type": "public-key", "clientExtensionResults": {},
            "response": {
                "attestationObject": BASE64URL_NOPAD.encode(&attestation),
                "clientDataJSON": BASE64URL_NOPAD.encode(&self.client_data("webauthn.create", options)),
                "transports": ["internal"],
            },
        })
    }

    /// The answer of `navigator.credentials.get`.
    fn get(&mut self, options: &Value) -> Value {
        use p256::ecdsa::signature::Signer;
        assert!(options.get("mediation").is_none(), "the button starts the step");
        let options = &options["publicKey"];
        assert!(options["allowCredentials"].as_array().is_none_or(|a| a.is_empty()), "the server names no account");
        let auth_data = self.authenticator_data(options["rpId"].as_str().unwrap(), false);
        let client_data = self.client_data("webauthn.get", options);
        let mut signed = auth_data.clone();
        signed.extend(Sha256::digest(&client_data));
        let signature: p256::ecdsa::Signature = self.key.sign(&signed);
        let id = BASE64URL_NOPAD.encode(&self.credential);
        json!({
            "id": id, "rawId": id, "type": "public-key", "clientExtensionResults": {},
            "response": {
                "authenticatorData": BASE64URL_NOPAD.encode(&auth_data),
                "clientDataJSON": BASE64URL_NOPAD.encode(&client_data),
                "signature": BASE64URL_NOPAD.encode(&signature.to_der().to_bytes()),
                "userHandle": BASE64URL_NOPAD.encode(&self.user),
            },
        })
    }
}

async fn post_json(server: &Running, http: &reqwest::Client, path: &str, csrf: &str, body: Value) -> (u16, Value) {
    let res = http.post(url(server, path)).header("x-csrf", csrf).json(&body).send().await.unwrap();
    (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
}

/// The passkey sign-in of a browser. Gives the status of the last step.
async fn passkey_login(server: &Running, http: &reqwest::Client, key: &mut Authenticator, change: impl FnOnce(&mut Value)) -> u16 {
    let (status, start) = post_json(server, http, "/login/passkey/start", "", json!({})).await;
    assert_eq!(status, 200);
    let mut credential = key.get(&start["options"]);
    change(&mut credential);
    post_json(server, http, "/login/passkey/finish", "", json!({ "id": start["id"], "credential": credential, "next": "" })).await.0
}

#[tokio::test(flavor = "multi_thread")]
async fn a_passkey_makes_an_account_and_signs_in() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), Registration::Open).await;
    let http = browser(&server);
    let mut key = Authenticator::new(&server);

    // The account starts with the passkey: no password is there.
    let (status, start) = post_json(&server, &http, "/register/passkey/start", "", json!({ "name": "alice", "invite": "" })).await;
    assert_eq!(status, 200, "{start}");
    assert_eq!(start["options"]["publicKey"]["rp"]["id"], "localhost");
    let credential = key.create(&start["options"]);
    let (status, done) = post_json(&server, &http, "/register/passkey/finish", "", json!({ "id": start["id"], "credential": credential })).await;
    assert_eq!(status, 200, "{done}");
    let codes: Vec<String> = done["recovery_codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
    assert_eq!(codes.len(), 10);
    let page = http.get(url(&server, "/account")).send().await?.text().await?;
    assert!(page.contains("Password with an authenticator app: no.") && page.contains("<td>Passkey 1</td>"), "{page}");
    let (status, _) = post_json(&server, &http, "/register/passkey/finish", "", json!({ "id": start["id"], "credential": credential })).await;
    assert_eq!(status, 400, "a step works one time");
    logout(&server, &http).await;

    // The sign-in needs no name. The signature of the passkey proves the user.
    assert_eq!(passkey_login(&server, &http, &mut key, |_| {}).await, 200);
    assert_eq!(http.get(url(&server, "/account")).send().await?.status(), 200);

    // A changed signature, a passkey that the server does not know, and an answer for a
    // different site sign no one in.
    let other = browser(&server);
    let flip = |c: &mut Value| {
        let mut bytes = BASE64URL_NOPAD.decode(c["response"]["authenticatorData"].as_str().unwrap().as_bytes()).unwrap();
        bytes[36] ^= 1;
        c["response"]["authenticatorData"] = json!(BASE64URL_NOPAD.encode(&bytes));
    };
    assert_eq!(passkey_login(&server, &other, &mut key, flip).await, 401);
    let mut stranger = Authenticator::new(&server);
    stranger.user = key.user.clone();
    assert_eq!(passkey_login(&server, &other, &mut stranger, |_| {}).await, 401);
    let mut thief = Authenticator { key: stranger.key.clone(), credential: key.credential.clone(), user: key.user.clone(), origin: key.origin.clone(), count: 50 };
    assert_eq!(passkey_login(&server, &other, &mut thief, |_| {}).await, 401, "the id of a passkey with a different key");
    let mut phish = Authenticator { key: key.key.clone(), credential: key.credential.clone(), user: key.user.clone(), origin: "https://cyberdyne.example".into(), count: 60 };
    assert_eq!(passkey_login(&server, &other, &mut phish, |_| {}).await, 401, "an answer that a different site got");
    assert_eq!(other.get(url(&server, "/account")).send().await?.status(), 303);
    key.count = 100;

    // The user adds a second passkey on the account page and removes the first one. The last
    // passkey stays, because the account has no other way to sign in.
    let page = http.get(url(&server, "/account")).send().await?.text().await?;
    let csrf = between(&page, "<meta name=\"csrf\" content=\"", "\"").to_string();
    assert_eq!(post_json(&server, &http, "/account/passkey/start", "wrong", json!({})).await.0, 403);
    let (status, start) = post_json(&server, &http, "/account/passkey/start", &csrf, json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(start["options"]["publicKey"]["excludeCredentials"][0]["id"], BASE64URL_NOPAD.encode(&key.credential));
    let mut second = Authenticator::new(&server);
    let credential = second.create(&start["options"]);
    assert_eq!(post_json(&server, &http, "/account/passkey/finish", &csrf, json!({ "id": start["id"], "credential": credential })).await.0, 200);
    let page = http.get(url(&server, "/account")).send().await?.text().await?;
    assert!(page.contains("<td>Passkey 2</td>"));
    let first_id = BASE64URL_NOPAD.encode(&key.credential);
    let second_id = BASE64URL_NOPAD.encode(&second.credential);
    let remove = |id: String| http.post(url(&server, "/account/passkey/remove")).form(&[("csrf", csrf.clone()), ("id", id)]).send();
    assert_eq!(remove(first_id).await?.status(), 303);
    assert_eq!(remove(second_id).await?.status(), 400, "the last way to sign in stays");
    logout(&server, &http).await;
    assert_eq!(passkey_login(&server, &http, &mut key, |_| {}).await, 401, "the passkey is gone");
    assert_eq!(passkey_login(&server, &http, &mut second, |_| {}).await, 200);
    logout(&server, &http).await;

    // The user lost each passkey: a recovery code signs in one time.
    assert_eq!(login(&server, &http, "alice", "", &codes[0]).await.status(), 303);
    assert_eq!(login(&server, &browser(&server), "alice", "", &codes[0]).await.status(), 401);
    assert_eq!(login(&server, &browser(&server), "alice", "", "").await.status(), 401);
    server.stop().await;
    Ok(())
}
