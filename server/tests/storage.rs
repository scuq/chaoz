//! F042: the storage limit of each account and the total limit of the server, and the use and
//! the limit in the answers of the server.

use chaoz_core::{ItemId, Position, Source, Store};
use chaoz_server::accounts::{self, SignIn};
use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::MasterKey;
use chaoz_server::oauth;
use chaoz_server::serve::{self, Running};
use chaoz_server::sync::BATCH_TYPE;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CALLBACK: &str = "http://127.0.0.1/callback";

async fn start(dir: &Path, change: impl FnOnce(&mut Config)) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        registration: Registration::Open,
        ..Config::default()
    };
    change(&mut config);
    serve::start(config, &MasterKey::generate().unwrap()).await.unwrap()
}

/// An account and an access token for one connection of it.
fn account(server: &Running, name: &str) -> (String, String) {
    let id = uuid::Builder::from_random_bytes(chaoz_server::keys::random().unwrap()).into_uuid().to_string();
    let signin = SignIn::Password { hash: accounts::hash_password("correct horse battery staple").unwrap(), totp_secret: vec![1; 20], totp_step: 0 };
    let store = &server.state.store;
    store.signup(&id, name, None, true, &signin).map_err(|_| "signup").unwrap();
    let client = store.register_client("Laptop", &[CALLBACK.to_string()]).unwrap();
    let code = store.new_code(&id, &client, CALLBACK, &oauth::challenge(VERIFIER), oauth::SCOPE_ACCOUNT, "Laptop").unwrap();
    let token = store.exchange_code(&code, &client, CALLBACK, VERIFIER).map_err(|_| "exchange").unwrap().access;
    (id, token)
}

struct Device {
    store: Store,
    token: String,
    http: reqwest::Client,
    origin: String,
}

impl Device {
    fn new(server: &Running, dir: &Path, name: &str, token: String) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
            .resolve("localhost", server.addr)
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap();
        Device { store: Store::open(dir.join(format!("{name}.db"))).unwrap(), token, http, origin: server.state.origin.clone() }
    }

    async fn get(&self, path: &str) -> (u16, Value) {
        let res = self.http.get(format!("{}{path}", self.origin)).bearer_auth(&self.token).send().await.unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }

    /// Makes a note and sends its batch.
    async fn send_note(&mut self, text: &str) -> (u16, Value, ItemId) {
        let note = self.store.create(Position::LastIn(ItemId::ROOT), text).unwrap();
        let batch = self.store.export_note(note, 0, Source::Own).unwrap().encode();
        let res = self.http.post(format!("{}/v1/sync/notes/{note}", self.origin)).bearer_auth(&self.token).header("content-type", BATCH_TYPE).body(batch).send().await.unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null), note)
    }

    /// Sends the first part of an attachment of `total` bytes for a note.
    async fn send_part(&self, note: ItemId, total: u64) -> (u16, Value) {
        let hash = "ab".repeat(32);
        let res = self
            .http
            .put(format!("{}/v1/sync/attachments/{hash}?note={note}&offset=0&total={total}", self.origin))
            .bearer_auth(&self.token)
            .body(vec![0u8; 16])
            .send()
            .await
            .unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }
}

fn number(v: &Value) -> u64 {
    v.as_u64().unwrap_or_else(|| panic!("not a number: {v}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_limit_of_an_account_refuses_batches_and_attachments_and_the_answers_give_the_use() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server"), |_| {}).await;
    let (alice, token) = account(&server, "alice");
    let (_, bob_token) = account(&server, "bob");
    let mut a = Device::new(&server, dir.path(), "alice", token);
    let mut b = Device::new(&server, dir.path(), "bob", bob_token);

    // The answer of a batch, the list of changes, and the account give the use and the limit.
    let (status, body, first) = a.send_note("Plans").await;
    assert_eq!(status, 200, "{body}");
    let used = number(&body["storage"]["used"]);
    assert!(used > 0, "{body}");
    assert_eq!(number(&body["storage"]["limit"]), 1 << 30, "the default limit");
    assert_eq!(number(&body["storage"]["room"]), (1 << 30) - used);
    let (status, list) = a.get("/v1/sync/notes?since=0").await;
    assert_eq!(status, 200);
    assert_eq!(list["storage"], body["storage"]);
    let (status, account) = a.get("/v1/account").await;
    assert_eq!(status, 200);
    assert_eq!(account["storage"], body["storage"]);

    // The administrator sets the limit of alice to her use: the next batch and an attachment
    // get a refusal, and the store does not change. Bob has the default limit.
    assert!(server.state.store.set_store_limit("alice", Some(used))?);
    let (status, body, refused) = a.send_note("More plans").await;
    assert_eq!((status, body["error"].as_str()), (507, Some("limit_store")), "{body}");
    assert!(body["reason"].as_str().unwrap().contains("full"), "{body}");
    assert_eq!(server.state.store.note_owner(refused)?, None);
    let (status, body) = a.send_part(first, 1024).await;
    assert_eq!((status, body["error"].as_str()), (507, Some("limit_store")), "{body}");
    let (_, account) = a.get("/v1/account").await;
    assert_eq!((number(&account["storage"]["limit"]), number(&account["storage"]["room"])), (used, 0));
    assert_eq!(b.send_note("Bob").await.0, 200);

    // With the default limit again, the same batch goes in.
    assert!(server.state.store.set_store_limit("alice", None)?);
    let batch = a.store.export_note(refused, 0, Source::Own)?.encode();
    let res = a.http.post(format!("{}/v1/sync/notes/{refused}", a.origin)).bearer_auth(&a.token).header("content-type", BATCH_TYPE).body(batch).send().await?;
    assert_eq!(res.status(), 200);
    assert_eq!(server.state.store.note_owner(refused)?.as_deref(), Some(alice.as_str()));

    let log = server.state.store.audit_for("alice", 20)?;
    assert!(log.iter().any(|e| e.action == "batch_refused" && e.detail.starts_with("limit_store")), "{log:?}");
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_total_limit_of_the_server_refuses_also_an_account_under_its_own_limit() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    // A total limit of 1 byte: the server has no room for a note.
    let server = start(&dir.path().join("server"), |c| c.limits.total_bytes = 1).await;
    let (_, token) = account(&server, "alice");
    let mut a = Device::new(&server, dir.path(), "alice", token);

    let (status, body, note) = a.send_note("Plans").await;
    assert_eq!((status, body["error"].as_str()), (507, Some("limit_server")), "{body}");
    assert_eq!(body["reason"], "The server is full. The changes stay on the device until there is room.");
    assert_eq!(server.state.store.note_owner(note)?, None);
    let (status, account) = a.get("/v1/account").await;
    assert_eq!(status, 200);
    assert_eq!(number(&account["storage"]["limit"]), 1 << 30, "the limit of the account stays");
    assert_eq!(number(&account["storage"]["room"]), 1, "the room of the server, not of the account");
    server.stop().await;
    Ok(())
}
