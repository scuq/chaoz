//! F062: the welcome notes of a new account. A sign-up over the pages of the server makes three
//! notes, and a device gets them with its first sync.

use chaoz_core::{Batch, NoteFilter, State, Store};
use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::MasterKey;
use chaoz_server::serve::{self, Running};
use chaoz_server::{oauth, totp};
use data_encoding::BASE32_NOPAD;
use serde_json::Value;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const PASSWORD: &str = "correct horse battery staple";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CALLBACK: &str = "http://127.0.0.1/callback";

async fn start(dir: &Path, notes_per_account: u64) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        registration: Registration::Open,
        ..Config::default()
    };
    config.limits.notes_per_account = notes_per_account;
    serve::start(config, &MasterKey::generate().unwrap()).await.unwrap()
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

/// A sign-up with a password and an authenticator app, as a user in a browser.
async fn signup(server: &Running, name: &str, invite: &str) {
    let http = browser(server);
    let form = [("invite", invite), ("name", name), ("password", PASSWORD), ("password_again", PASSWORD)];
    let page = http.post(url(server, "/register")).form(&form).send().await.unwrap().text().await.unwrap();
    let secret = BASE32_NOPAD.decode(between(&page, "id=\"totp-secret\" class=\"secret\">", "<").as_bytes()).unwrap();
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let pending = between(&page, "name=\"pending\" value=\"", "\"").to_string();
    let form = [("pending", pending.as_str()), ("code", &totp::code(&secret, step))];
    let res = http.post(url(server, "/register/totp")).form(&form).send().await.unwrap();
    assert_eq!(res.status(), 200);
}

/// A device of the user: a token with the scope of the account.
fn device(server: &Running, user_id: &str) -> String {
    let store = &server.state.store;
    let client = store.register_client("Laptop", &[CALLBACK.to_string()]).unwrap();
    let code = store.new_code(user_id, &client, CALLBACK, &oauth::challenge(VERIFIER), "account", "Laptop").unwrap();
    store.exchange_code(&code, &client, CALLBACK, VERIFIER).map_err(|_| "exchange").unwrap().access
}

/// The first sync of a new device: the changed notes, then the batch of each one.
async fn first_sync(server: &Running, token: &str, s: &mut Store) -> AnyResult<usize> {
    let http = browser(server);
    let changed: Value = http.get(url(server, "/v1/sync/notes?since=0")).bearer_auth(token).send().await?.json().await?;
    let notes = changed["notes"].as_array().unwrap().clone();
    for n in &notes {
        let res = http.get(url(server, &format!("/v1/sync/notes/{}?since=0", n.as_str().unwrap()))).bearer_auth(token).send().await?;
        s.import_batch(&Batch::decode(&res.bytes().await?, usize::MAX)?)?;
    }
    Ok(notes.len())
}

fn audit_actions(server: &Running, name: &str) -> Vec<String> {
    server.state.store.audit_for(name, 100).unwrap().into_iter().map(|e| e.action).collect()
}

#[tokio::test]
async fn a_new_account_gets_the_welcome_notes() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), 100_000).await;
    signup(&server, "alice", "").await;
    let alice = server.state.store.user_named("alice")?.unwrap();
    assert_eq!(server.state.store.note_count(&alice.id)?, 3);
    assert!(audit_actions(&server, "alice").contains(&"welcome_notes".to_string()));

    // A device gets the notes, the welcome note first.
    let laptop = device(&server, &alice.id);
    let local = tempfile::tempdir()?;
    let mut s = Store::open(local.path().join("s.db"))?;
    assert_eq!(first_sync(&server, &laptop, &mut s).await?, 3);
    let titles: Vec<String> = s.notes(&NoteFilter::All, 10)?.iter().map(|n| s.get(*n).unwrap().text.lines().next().unwrap().to_string()).collect();
    assert_eq!(titles, ["# Welcome to chaoz", "Welcome: the outline #welcome", "# Connect ChatGPT or Claude"]);
    assert_eq!(s.notes(&NoteFilter::Tag("welcome".into()), 10)?.len(), 3);

    // The outline has items in two levels, with open and done tasks.
    let outline = s.notes(&NoteFilter::All, 10)?[1];
    let items = s.subtree(outline)?;
    assert!(items.len() > 10);
    assert!(items.iter().any(|i| i.3 == State::Open) && items.iter().any(|i| i.3 == State::Done));
    assert!(items.iter().any(|i| i.1 != outline), "items below items");
    // The welcome note is a text note.
    assert!(s.children(s.notes(&NoteFilter::All, 10)?[0])?.is_empty());

    // A new way to sign in for the same account makes no more notes.
    let invite = server.state.store.reset_signin("alice", 7)?.unwrap();
    signup(&server, "alice", &invite).await;
    assert_eq!(server.state.store.note_count(&alice.id)?, 3);

    // An account that the store of the server makes, as the operator or the tests do, gets none.
    let signin = chaoz_server::accounts::SignIn::Password { hash: chaoz_server::accounts::hash_password(PASSWORD)?, totp_secret: vec![1; 20], totp_step: 0 };
    let id = "00000000-0000-4000-8000-000000000009";
    server.state.store.signup(id, "bob", None, true, &signin).unwrap();
    assert_eq!(server.state.store.note_count(id)?, 0);
    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn a_failed_welcome_does_not_stop_the_sign_up() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(dir.path(), 2).await;
    signup(&server, "carol", "").await;
    let carol = server.state.store.user_named("carol")?.unwrap();
    assert_eq!(server.state.store.note_count(&carol.id)?, 0);
    assert!(audit_actions(&server, "carol").contains(&"welcome_failed".to_string()));
    server.stop().await;
    Ok(())
}
