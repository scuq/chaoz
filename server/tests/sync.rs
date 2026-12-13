//! F038: the sync of note batches through the server, with one encrypted store for each user.
//! Each device is a store of the core in a temporary directory, as the app and the
//! command-line tool have it. The test does the steps that a client of F031 does.

use chaoz_core::{Batch, Flag, ItemId, PersonalBatch, Position, Source, State, Store, TextChange};
use chaoz_server::accounts::{self, SignIn};
use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::MasterKey;
use chaoz_server::oauth;
use chaoz_server::serve::{self, Running};
use chaoz_server::sync::{self, BATCH_TYPE};
use futures_util::StreamExt;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CALLBACK: &str = "http://127.0.0.1/callback";
const SECRET: &str = "Zebrafish-4711";

async fn start(dir: &Path, master: &MasterKey, change: impl FnOnce(&mut Config)) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        registration: Registration::Open,
        live_heartbeat_seconds: 1,
        ..Config::default()
    };
    change(&mut config);
    serve::start(config, master).await.unwrap()
}

/// An account, made in the store as the registration page makes it.
fn account(server: &Running, name: &str) -> String {
    let id = uuid::Builder::from_random_bytes(chaoz_server::keys::random().unwrap()).into_uuid().to_string();
    let signin = SignIn::Password { hash: accounts::hash_password("correct horse battery staple").unwrap(), totp_secret: vec![1; 20], totp_step: 0 };
    server.state.store.signup(&id, name, None, true, &signin).map_err(|_| "signup").unwrap();
    id
}

/// An access token for one connection of the user, as the code flow gives it.
fn connect(server: &Running, user_id: &str, name: &str) -> String {
    let store = &server.state.store;
    let client = store.register_client(name, &[CALLBACK.to_string()]).unwrap();
    let code = store.new_code(user_id, &client, CALLBACK, &oauth::challenge(VERIFIER), oauth::SCOPE_ACCOUNT, name).unwrap();
    store.exchange_code(&code, &client, CALLBACK, VERIFIER).map_err(|_| "exchange").unwrap().access
}

fn http(server: &Running) -> reqwest::Client {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}

/// A device of a user: a store of the core and the versions that it sent and got.
struct Device {
    store: Store,
    token: String,
    http: reqwest::Client,
    origin: String,
    /// The version of this store up to which the server has the changes of this device.
    sent: u64,
    /// The version of the store of the server up to which this device has its changes.
    got: u64,
}

impl Device {
    fn new(server: &Running, dir: &Path, name: &str, token: String) -> Self {
        let store = Store::open(dir.join(format!("{name}.db"))).unwrap();
        Device { store, token, http: http(server), origin: server.state.origin.clone(), sent: 0, got: 0 }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.origin)
    }

    async fn post(&self, path: &str, body: Vec<u8>) -> (u16, Value) {
        let res = self.http.post(self.url(path)).bearer_auth(&self.token).header("content-type", BATCH_TYPE).body(body).send().await.unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }

    async fn get(&self, path: &str) -> (u16, Vec<u8>) {
        let res = self.http.get(self.url(path)).bearer_auth(&self.token).send().await.unwrap();
        (res.status().as_u16(), res.bytes().await.unwrap().to_vec())
    }

    /// Sends the changes of this device, then gets the changes of the server.
    async fn sync(&mut self) {
        let version = self.store.version().unwrap();
        for note in self.store.changed_notes(self.sent, Source::Own).unwrap() {
            let batch = self.store.export_note(note, self.sent, Source::Own).unwrap();
            if !batch.is_empty() {
                let (status, body) = self.post(&format!("/v1/sync/notes/{note}"), batch.encode()).await;
                assert_eq!(status, 200, "{body}");
            }
        }
        let personal = self.store.export_personal(self.sent, Source::Own).unwrap();
        if !personal.ops.is_empty() {
            let (status, body) = self.post("/v1/sync/personal", personal.encode()).await;
            assert_eq!(status, 200, "{body}");
        }
        self.sent = version;

        let (status, list) = self.get(&format!("/v1/sync/notes?since={}", self.got)).await;
        assert_eq!(status, 200);
        let list: Value = serde_json::from_slice(&list).unwrap();
        for note in list["notes"].as_array().unwrap() {
            let (status, bytes) = self.get(&format!("/v1/sync/notes/{}?since={}", note.as_str().unwrap(), self.got)).await;
            assert_eq!(status, 200);
            self.store.import_batch(&Batch::decode(&bytes, usize::MAX).unwrap()).unwrap();
        }
        let (status, bytes) = self.get(&format!("/v1/sync/personal?since={}", self.got)).await;
        assert_eq!(status, 200);
        self.store.import_personal(&PersonalBatch::decode(&bytes, usize::MAX).unwrap()).unwrap();
        self.got = list["version"].as_u64().unwrap();
        // The imports are not changes of this device: the next send starts after them.
        self.sent = self.sent.max(version);
    }
}

/// The notes of a store as text: each item with its depth, state, and text, and the pins.
fn dump(s: &Store) -> String {
    fn walk(s: &Store, id: ItemId, depth: usize, out: &mut String) {
        for c in s.children(id).unwrap() {
            let item = s.get(c).unwrap();
            out.push_str(&format!("{}{:?} {}\n", "  ".repeat(depth), item.state, item.text));
            walk(s, c, depth + 1, out);
        }
    }
    let mut out = String::new();
    for note in s.children(ItemId::ROOT).unwrap() {
        out.push_str(&format!("pinned={}\n", s.flag(note, Flag::Pinned).unwrap().0));
        walk(s, note, 0, &mut out);
    }
    out
}

/// The live channel of one connection, as a WebSocket with its token.
async fn live(server: &Running, token: &str) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_pemfile::certs(&mut server.cert_pem.as_bytes()) {
        roots.add(cert.unwrap()).unwrap();
    }
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    let mut req = format!("wss://localhost:{}/v1/live", server.addr.port()).into_client_request().unwrap();
    req.headers_mut().insert("authorization", format!("Bearer {token}").parse().unwrap());
    let tcp = tokio::net::TcpStream::connect(server.addr).await.unwrap();
    let (mut ws, _) =
        tokio_tungstenite::client_async_tls_with_config(req, tcp, None, Some(tokio_tungstenite::Connector::Rustls(Arc::new(tls)))).await.unwrap();
    let hello = ws.next().await.unwrap().unwrap();
    assert_eq!(hello.into_text().unwrap().as_str(), r#"{"type":"hello"}"#);
    ws
}

/// The next text message of the live channel. Pings do not count.
async fn next_text(ws: &mut (impl futures_util::Stream<Item = Result<tokio_tungstenite::tungstenite::Message, tokio_tungstenite::tungstenite::Error>> + Unpin), wait: Duration) -> Option<Value> {
    let until = tokio::time::Instant::now() + wait;
    loop {
        let msg = tokio::time::timeout_at(until, ws.next()).await.ok()??.ok()?;
        if msg.is_text() {
            return serde_json::from_str(msg.to_text().unwrap()).ok();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_of_one_user_get_the_same_notes_through_the_server() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server"), &MasterKey::generate()?, |_| {}).await;
    let alice = account(&server, "alice");
    let mut laptop = Device::new(&server, dir.path(), "laptop", connect(&server, &alice, "Laptop"));
    let mut phone = Device::new(&server, dir.path(), "phone", connect(&server, &alice, "Phone"));
    let mut phone_live = live(&server, &phone.token).await;
    let mut laptop_live = live(&server, &laptop.token).await;

    let shopping = laptop.store.create(Position::LastIn(ItemId::ROOT), "Shopping")?;
    let milk = laptop.store.create(Position::LastIn(shopping), "milk")?;
    let bread = laptop.store.create(Position::LastIn(shopping), "bread")?;
    laptop.sync().await;
    let told = next_text(&mut phone_live, Duration::from_secs(5)).await.expect("the phone hears of the change");
    assert_eq!(told["type"], "note");
    assert_eq!(told["note"], shopping.to_string());
    assert!(next_text(&mut laptop_live, Duration::from_millis(1500)).await.is_none(), "the sender hears nothing of its own change");
    phone.sync().await;
    assert_eq!(dump(&phone.store), dump(&laptop.store));

    // The network is off: both devices work.
    laptop.store.save_text(milk, TextChange::Replace("milk, 2 l"))?;
    let eggs = laptop.store.create(Position::LastIn(shopping), "eggs")?;
    laptop.store.move_to(eggs, Position::FirstIn(bread))?;
    phone.store.set_state(bread, State::Done)?;
    phone.store.save_text(milk, TextChange::Replace("oat milk"))?;
    let ideas = phone.store.create(Position::LastIn(ItemId::ROOT), "Ideas")?;
    phone.store.create(Position::LastIn(ideas), "a boat")?;
    phone.store.set_flag(shopping, Flag::Pinned, true)?;
    phone.store.delete(milk)?;

    // The network is on again.
    laptop.sync().await;
    phone.sync().await;
    laptop.sync().await;
    assert_eq!(dump(&phone.store), dump(&laptop.store));
    assert!(dump(&laptop.store).contains("Done bread"), "{}", dump(&laptop.store));
    assert!(dump(&laptop.store).contains("pinned=true"));
    assert!(laptop.store.children(ItemId::ROOT)?.contains(&ideas));

    // A new device gets the notes from the snapshots.
    let mut tablet = Device::new(&server, dir.path(), "tablet", connect(&server, &alice, "Tablet"));
    tablet.sync().await;
    assert_eq!(dump(&tablet.store), dump(&laptop.store));
    let (status, bytes) = tablet.get(&format!("/v1/sync/notes/{shopping}/snapshot")).await;
    assert_eq!(status, 200);
    assert_eq!(Batch::decode(&bytes, usize::MAX)?.note, shopping);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_user_gets_nothing_of_a_different_user() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server"), &MasterKey::generate()?, |c| {
        c.limits.batch_bytes = 64 * 1024;
        c.limits.notes_per_account = 2;
    })
    .await;
    let alice = account(&server, "alice");
    let bob = account(&server, "bob");
    let mut a = Device::new(&server, dir.path(), "alice", connect(&server, &alice, "Laptop"));
    let mut b = Device::new(&server, dir.path(), "bob", connect(&server, &bob, "Laptop"));
    let note = a.store.create(Position::LastIn(ItemId::ROOT), &format!("Plans {SECRET}"))?;
    let item = a.store.create(Position::LastIn(note), "a task")?;
    a.sync().await;
    let before = dump(&a.store);

    // Bob knows the ids of the note and of its item.
    for path in [format!("/v1/sync/notes/{note}?since=0"), format!("/v1/sync/notes/{note}/snapshot")] {
        let (status, bytes) = b.get(&path).await;
        assert_eq!(status, 404, "{path}");
        assert!(!String::from_utf8_lossy(&bytes).contains(SECRET));
    }
    let (_, list) = b.get("/v1/sync/notes?since=0").await;
    assert_eq!(serde_json::from_slice::<Value>(&list)?["notes"], serde_json::json!([]));

    // A batch for the note of Alice, made in a store of Bob with the same ids.
    let mut forged = a.store.snapshot_note(note)?;
    forged.texts.clear();
    let (status, body) = b.post(&format!("/v1/sync/notes/{note}"), forged.encode()).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("no_right")));
    // A note of Bob that takes the item of Alice: the move names the note of Alice.
    let own = b.store.create(Position::LastIn(ItemId::ROOT), "Mine")?;
    let mut steal = b.store.export_note(own, 0, Source::Own)?;
    let mut m = forged.moves.iter().find(|m| m.item == item).unwrap().clone();
    m.parent = own;
    m.from = Some(note);
    m.to = Some(own);
    m.stamp.ts += 1 << 16;
    steal.moves.push(m);
    let (status, body) = b.post(&format!("/v1/sync/notes/{own}"), steal.encode()).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("no_right")));
    // A task state of an item that is in no note of Bob.
    let mut foreign = b.store.export_note(own, 0, Source::Own)?;
    foreign.states.push(chaoz_core::StateOp { item, state: State::Done, stamp: forged.moves[0].stamp });
    let (status, body) = b.post(&format!("/v1/sync/notes/{own}"), foreign.encode()).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("foreign_item")));
    // Damaged, too large, for a different note, and with a clock far ahead.
    let good = b.store.export_note(own, 0, Source::Own)?;
    let bytes = good.encode();
    let (status, body) = b.post(&format!("/v1/sync/notes/{own}"), bytes[..bytes.len() - 3].to_vec()).await;
    assert_eq!((status, body["error"].as_str()), (400, Some("damaged")));
    let (status, _) = b.post(&format!("/v1/sync/notes/{own}"), vec![0; 65 * 1024]).await;
    assert_eq!(status, 413);
    let (status, body) = b.post(&format!("/v1/sync/notes/{note}"), bytes.clone()).await;
    assert_eq!((status, body["error"].as_str()), (400, Some("wrong_note")));
    let mut late = good.clone();
    late.moves[0].stamp.ts += (3_600_000u64) << 16;
    let (status, body) = b.post(&format!("/v1/sync/notes/{own}"), late.encode()).await;
    assert_eq!((status, body["error"].as_str()), (422, Some("clock")));
    // Personal data for the note of Alice.
    let pin = PersonalBatch { since: 0, version: 1, ops: vec![chaoz_core::PersonalOp { note, value: chaoz_core::PersonalValue::Flag(Flag::Pinned, true), stamp: forged.moves[0].stamp }] };
    let (status, _) = b.post("/v1/sync/personal", pin.encode()).await;
    assert_eq!(status, 403);

    // The refusals changed nothing: not the notes of Alice, and not the store of Bob.
    a.sync().await;
    assert_eq!(dump(&a.store), before);
    assert_eq!(server.state.store.note_owner(note)?.as_deref(), Some(alice.as_str()));
    assert_eq!(server.state.store.note_owner(own)?, None);
    let bob_store = server.state.stores.get(&bob)?;
    assert!(sync::lock(&bob_store).children(ItemId::ROOT)?.is_empty());
    drop(bob_store);
    // The good batch of Bob goes in, and the limit of notes holds.
    let (status, body) = b.post(&format!("/v1/sync/notes/{own}"), bytes).await;
    assert_eq!(status, 200, "{body}");
    for i in 0..2 {
        let n = b.store.create(Position::LastIn(ItemId::ROOT), &format!("note {i}"))?;
        let body = b.store.export_note(n, 0, Source::Own)?.encode();
        let (status, body) = b.post(&format!("/v1/sync/notes/{n}"), body).await;
        assert_eq!(status, if i == 0 { 200 } else { 403 }, "{body}");
        if i == 1 {
            assert_eq!(body["error"], "limit_notes");
        }
    }

    // The audit log names each refusal, with no content of a note.
    let log = server.state.store.audit_for("bob", 50)?;
    assert!(log.iter().filter(|e| e.action == "batch_refused").count() >= 8, "{log:?}");
    assert!(log.iter().all(|e| !e.detail.contains(SECRET)));

    // A revoked connection and a locked account get nothing.
    let grants = server.state.store.grants(&alice)?;
    server.state.store.revoke_grant(&alice, &grants[0].id)?;
    assert_eq!(a.get("/v1/sync/notes?since=0").await.0, 401);
    let c = Device::new(&server, dir.path(), "alice2", connect(&server, &alice, "Phone"));
    assert_eq!(c.get("/v1/sync/notes?since=0").await.0, 200);
    server.state.store.set_locked("alice", true)?;
    assert_eq!(c.get(&format!("/v1/sync/notes/{note}?since=0")).await.0, 401);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_data_directory_shows_no_text_and_one_busy_store_stops_no_other_user() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("server");
    let master = MasterKey::generate()?;
    let server = start(&data, &master, |c| c.limits.open_stores = 1).await;
    let alice = account(&server, "alice");
    let bob = account(&server, "bob");
    let mut a = Device::new(&server, dir.path(), "alice", connect(&server, &alice, "Laptop"));
    let mut b = Device::new(&server, dir.path(), "bob", connect(&server, &bob, "Laptop"));
    let note = a.store.create(Position::LastIn(ItemId::ROOT), &format!("Diary {SECRET}"))?;
    a.store.create(Position::LastIn(note), &format!("item {SECRET}"))?;
    a.sync().await;
    b.store.create(Position::LastIn(ItemId::ROOT), "Bob")?;
    b.sync().await;
    assert_eq!(server.state.stores.open_count(), 1, "the limit of open stores holds");

    // The store of Alice is busy, as with the replay of a late move. Bob does not wait for it.
    let busy = server.state.stores.get(&alice)?;
    let held = std::thread::spawn(move || {
        let _guard = sync::lock(&busy);
        std::thread::sleep(Duration::from_secs(3));
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let t = Instant::now();
    b.store.create(Position::LastIn(ItemId::ROOT), "Bob again")?;
    b.sync().await;
    assert!(t.elapsed() < Duration::from_secs(2), "Bob waited {:?}", t.elapsed());
    let t = Instant::now();
    a.store.create(Position::LastIn(note), "after the wait")?;
    a.sync().await;
    assert!(t.elapsed() > Duration::from_millis(1500), "Alice waits for her own store");
    held.join().unwrap();
    server.stop().await;

    // A copy of the data directory shows no text. The connections of the test can keep the
    // stores of the stopped server open: the steps of the operator use the copy.
    let copy = dir.path().join("copy");
    let mut files = 0;
    let mut stack = vec![data.clone()];
    while let Some(d) = stack.pop() {
        std::fs::create_dir_all(copy.join(d.strip_prefix(&data)?))?;
        for entry in std::fs::read_dir(d)? {
            let path = entry?.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            files += 1;
            std::fs::copy(&path, copy.join(path.strip_prefix(&data)?))?;
            let bytes = std::fs::read(&path)?;
            assert!(!bytes.windows(SECRET.len()).any(|w| w == SECRET.as_bytes()), "{} shows the text", path.display());
        }
    }
    assert!(files >= 3, "the stores of both users are files: {files}");
    assert!(sync::store_path(&data, &alice)?.exists());
    let data = copy;

    // The backup has each store with its key. A new master key opens each store.
    let backup = dir.path().join("backup");
    assert_eq!(sync::backup_all(&data, &backup, &master)?, 2);
    let open = |dir: &Path, key: &MasterKey, id: &str| {
        Store::open_with(sync::store_path(dir, id).unwrap(), chaoz_core::Options { key: Some(sync::store_key(key, id)), no_checkpoint_thread: true, ..Default::default() })
    };
    assert_eq!(open(&backup, &master, &alice)?.children(note)?.len(), 2);
    let new = MasterKey::generate()?;
    assert_eq!(sync::rekey_all(&data, &master, &new)?, 2);
    assert!(open(&data, &master, &alice).is_err());
    assert_eq!(open(&data, &new, &alice)?.children(ItemId::ROOT)?, vec![note]);
    assert!(open(&data, &new, &alice).is_ok() && open(&data, &master, &bob).is_err());

    // The deletion of an account removes its store and its notes.
    let central = chaoz_server::store::Store::open(&data, &master)?;
    assert_eq!(central.delete_user("alice")?, Some(alice.clone()));
    sync::delete_store_files(&data, &alice)?;
    assert!(!sync::store_path(&data, &alice)?.exists());
    assert_eq!(central.note_owner(note)?, None);
    Ok(())
}

/// F034: the server cuts a version when a different author edits, and before and after the
/// change set of an agent. Only a user who can read the note sees its history.
#[tokio::test(flavor = "multi_thread")]
async fn the_history_of_a_note_has_a_version_for_each_author_and_around_an_agent() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server"), &MasterKey::generate()?, |_| {}).await;
    let alice = account(&server, "alice");
    let bob = account(&server, "bob");
    let mut laptop = Device::new(&server, dir.path(), "laptop", connect(&server, &alice, "Laptop"));
    let mut phone = Device::new(&server, dir.path(), "phone", connect(&server, &alice, "Phone"));
    let bobs = Device::new(&server, dir.path(), "bob", connect(&server, &bob, "Laptop"));

    let note = laptop.store.create(Position::LastIn(ItemId::ROOT), "Plan\n\nVienna")?;
    laptop.store.create(Position::LastIn(note), "train")?;
    laptop.sync().await;
    phone.sync().await;
    phone.store.save_text(note, TextChange::Replace("Plan\n\nVienna in May"))?;
    phone.sync().await;
    // The agent works through an MCP endpoint of Alice (F035).
    let res = laptop.http.post(laptop.url("/v1/endpoints")).bearer_auth(&laptop.token).json(&serde_json::json!({ "name": "Claude", "write": true })).send().await?;
    let id = res.json::<Value>().await?["id"].as_str().unwrap().to_string();
    let res = laptop.http.post(laptop.url(&format!("/v1/endpoints/{id}/token"))).bearer_auth(&laptop.token).send().await?;
    let mcp_token = res.json::<Value>().await?["token"].as_str().unwrap().to_string();
    let call = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "change_text",
        "arguments": { "note": note.to_string(), "text": "Plan\n\nVienna in May\n\nAI: the train leaves at 8" } } });
    let res = laptop.http.post(laptop.url(&format!("/mcp/{id}"))).bearer_auth(&mcp_token).json(&call).send().await?;
    assert_eq!(res.json::<Value>().await?["result"]["isError"], false);

    let (status, body) = laptop.get(&format!("/v1/sync/notes/{note}/versions")).await;
    assert_eq!(status, 200);
    let list: Value = serde_json::from_slice(&body)?;
    let v = list["versions"].as_array().unwrap();
    let who: Vec<(&str, bool)> = v.iter().map(|v| (v["author"].as_str().unwrap(), v["agent"].as_bool().unwrap())).collect();
    assert_eq!(who, vec![("Claude", true), ("alice on Phone", false), ("alice on Laptop", false)]);
    assert_eq!(v[2]["summary"], "first version");

    // The version before the agent, as the history of the app reads it.
    let seq = v[1]["seq"].as_u64().unwrap();
    let (status, bytes) = laptop.get(&format!("/v1/sync/notes/{note}/versions/{seq}")).await;
    assert_eq!(status, 200);
    let before_agent = chaoz_core::NoteContent::decode(&bytes, usize::MAX)?;
    assert_eq!(before_agent.markdown(), "Plan\n\nVienna in May\n\n- train");

    // Bob knows the note id: the history answers as for a note that does not exist.
    for path in [format!("/v1/sync/notes/{note}/versions"), format!("/v1/sync/notes/{note}/versions/{seq}")] {
        assert_eq!(bobs.get(&path).await.0, 404, "{path}");
    }
    assert_eq!(bobs.post(&format!("/v1/sync/notes/{note}/versions"), Vec::new()).await.0, 404);

    // The laptop takes the change of the agent back with a restore, then saves a version.
    laptop.sync().await;
    laptop.store.restore_note(&before_agent)?;
    laptop.sync().await;
    let (status, saved) = laptop.post(&format!("/v1/sync/notes/{note}/versions"), Vec::new()).await;
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["new"], true);
    let (_, again) = laptop.post(&format!("/v1/sync/notes/{note}/versions"), Vec::new()).await;
    assert_eq!(again["new"], false, "no change after the last version: no new version");
    phone.sync().await;
    assert_eq!(dump(&phone.store), dump(&laptop.store));
    assert!(!dump(&phone.store).contains("AI:"));
    server.stop().await;
    Ok(())
}

/// F095: Export as PDF of the web client. The server typesets a note that the user can read; a
/// different user gets 404, as for a note that does not exist.
#[tokio::test(flavor = "multi_thread")]
async fn the_server_gives_a_note_as_a_pdf_only_to_a_reader() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server"), &MasterKey::generate()?, |_| {}).await;
    let alice = account(&server, "alice");
    let bob = account(&server, "bob");
    let mut laptop = Device::new(&server, dir.path(), "laptop", connect(&server, &alice, "Laptop"));
    let bobs = Device::new(&server, dir.path(), "bob", connect(&server, &bob, "Laptop"));
    let note = laptop.store.create(Position::LastIn(ItemId::ROOT), "Plan #trip\n\n## Day 1\n\nVienna\n\n## Day 2\n\nGraz")?;
    laptop.sync().await;

    let res = laptop.http.get(laptop.url(&format!("/v1/sync/notes/{note}/pdf"))).bearer_auth(&laptop.token).send().await?;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "application/pdf");
    assert_eq!(res.headers()["cache-control"], "no-store");
    assert!(res.bytes().await?.starts_with(b"%PDF-"));
    assert_eq!(bobs.get(&format!("/v1/sync/notes/{note}/pdf")).await.0, 404);
    let res = laptop.http.get(laptop.url(&format!("/v1/sync/notes/{note}/pdf"))).send().await?;
    assert_eq!(res.status(), 401);
    Ok(())
}
