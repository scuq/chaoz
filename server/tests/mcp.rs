//! F035: MCP endpoints of the server. An MCP client speaks JSON-RPC over HTTP/1.1, HTTP/2, and
//! HTTP/3 to an endpoint, with the long token and with an OAuth token of the endpoint.

use bytes::Buf;
use chaoz_core::{Batch, ItemId, Position, Source, State, Store, TextChange};
use chaoz_server::accounts::{self, SignIn};
use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::MasterKey;
use chaoz_server::oauth;
use chaoz_server::serve::{self, Running};
use chaoz_server::sync::BATCH_TYPE;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CALLBACK: &str = "http://127.0.0.1/callback";

async fn start(dir: &Path) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        registration: Registration::Open,
        live_heartbeat_seconds: 1,
        ..Config::default()
    };
    serve::start(config, &MasterKey::generate().unwrap()).await.unwrap()
}

fn account(server: &Running, name: &str) -> String {
    let id = uuid::Builder::from_random_bytes(chaoz_server::keys::random().unwrap()).into_uuid().to_string();
    let signin = SignIn::Password { hash: accounts::hash_password("correct horse battery staple").unwrap(), totp_secret: vec![1; 20], totp_step: 0 };
    server.state.store.signup(&id, name, None, true, &signin).map_err(|_| "signup").unwrap();
    id
}

fn connect(server: &Running, user_id: &str, name: &str, scope: &str) -> String {
    let store = &server.state.store;
    let client = store.register_client(name, &[CALLBACK.to_string()]).unwrap();
    let code = store.new_code(user_id, &client, CALLBACK, &oauth::challenge(VERIFIER), scope, name).unwrap();
    store.exchange_code(&code, &client, CALLBACK, VERIFIER).map_err(|_| "exchange").unwrap().access
}

fn http(server: &Running, h1: bool) -> reqwest::Client {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let b = reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .timeout(Duration::from_secs(30));
    if h1 { b.http1_only() } else { b }.build().unwrap()
}

fn url(server: &Running, path: &str) -> String {
    format!("{}{path}", server.state.origin)
}

/// One JSON-RPC message over HTTP/1.1 or HTTP/2. Gives the status, the HTTP version, and the answer.
async fn post(c: &reqwest::Client, server: &Running, path: &str, token: &str, msg: &Value) -> (u16, reqwest::Version, Value, Option<String>) {
    let res = c.post(url(server, path)).bearer_auth(token).header("accept", "application/json, text/event-stream").json(msg).send().await.unwrap();
    let (status, version) = (res.status().as_u16(), res.version());
    let challenge = res.headers().get("www-authenticate").map(|v| v.to_str().unwrap().to_string());
    (status, version, res.json().await.unwrap_or(Value::Null), challenge)
}

/// One JSON-RPC message over HTTP/3 with quinn and h3.
async fn post_h3(server: &Running, path: &str, token: &str, msg: &Value) -> AnyResult<(u16, Value)> {
    let mut roots = rustls::RootCertStore::empty();
    use rustls::pki_types::pem::PemObject;
    for cert in rustls::pki_types::CertificateDer::pem_slice_iter(server.cert_pem.as_bytes()) {
        roots.add(cert?)?;
    }
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider)).with_safe_default_protocol_versions()?.with_root_certificates(roots).with_no_client_auth();
    tls.alpn_protocols = vec![b"h3".to_vec()];
    let quic = quinn::crypto::rustls::QuicClientConfig::try_from(tls)?;
    let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse()?)?;
    endpoint.set_default_client_config(quinn::ClientConfig::new(Arc::new(quic)));
    let conn = endpoint.connect(server.addr, "localhost")?.await?;
    let (mut driver, mut sender) = h3::client::new(h3_quinn::Connection::new(conn)).await?;
    let drive = tokio::spawn(async move { std::future::poll_fn(|cx| driver.poll_close(cx)).await });
    let body = serde_json::to_vec(msg)?;
    let req = http::Request::post(url(server, path))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body(())?;
    let mut stream = sender.send_request(req).await?;
    stream.send_data(bytes::Bytes::from(body)).await?;
    stream.finish().await?;
    let res = stream.recv_response().await?;
    assert_eq!(res.version(), http::Version::HTTP_3);
    let mut out = Vec::new();
    while let Some(mut chunk) = stream.recv_data().await? {
        out.extend_from_slice(&chunk.copy_to_bytes(chunk.remaining()));
    }
    drop(sender);
    drive.abort();
    endpoint.close(0u32.into(), b"done");
    Ok((res.status().as_u16(), serde_json::from_slice(&out).unwrap_or(Value::Null)))
}

fn call(name: &str, args: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": name, "arguments": args } })
}

/// A device: sends the batches of its notes.
async fn send(c: &reqwest::Client, server: &Running, token: &str, s: &mut Store) {
    for note in s.changed_notes(0, Source::Own).unwrap() {
        let batch = s.export_note(note, 0, Source::Own).unwrap();
        let res = c.post(url(server, &format!("/v1/sync/notes/{note}"))).bearer_auth(token).header("content-type", BATCH_TYPE).body(batch.encode()).send().await.unwrap();
        assert_eq!(res.status(), 200);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_works_on_the_notes_in_the_scope_of_an_endpoint_over_each_http_version() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server")).await;
    let alice = account(&server, "alice");
    let bob = account(&server, "bob");
    let laptop = connect(&server, &alice, "Laptop", oauth::SCOPE_ACCOUNT);
    let bobs = connect(&server, &bob, "Laptop", oauth::SCOPE_ACCOUNT);
    let (h1, h2) = (http(&server, true), http(&server, false));

    // Alice has a note with the tag #work and a diary. Bob shares a note #work with her.
    let mut a = Store::open(dir.path().join("a.db"))?;
    let plan = a.create(Position::LastIn(ItemId::ROOT), "Plan #work\n\nship it")?;
    let task = a.create(Position::LastIn(plan), "write the release notes")?;
    a.set_state(task, State::Open)?;
    let diary = a.create(Position::LastIn(ItemId::ROOT), "Diary\n\nsecret")?;
    // F092: AI memory, one note in the scope #work and one out of it.
    a.create(Position::LastIn(ItemId::ROOT), "Memory: work\n#ai-memory #work\n\n- the agents keep it")?;
    a.create(Position::LastIn(ItemId::ROOT), "Memory: home\n#ai-memory\n\n- the agents keep it")?;
    send(&h2, &server, &laptop, &mut a).await;
    let mut b = Store::open(dir.path().join("b.db"))?;
    let team = b.create(Position::LastIn(ItemId::ROOT), "Team #work")?;
    send(&h2, &server, &bobs, &mut b).await;
    let res = h2.put(url(&server, &format!("/v1/shares/{team}/members/alice"))).bearer_auth(&bobs).json(&json!({ "role": "write" })).send().await?;
    assert_eq!(res.status(), 200);

    // The app makes an endpoint: the notes #work with shared notes, with write and create.
    let res = h2.post(url(&server, "/v1/endpoints")).bearer_auth(&laptop).json(&json!({ "name": "Claude", "scope": "tag", "tag": "work", "shared": true, "write": true, "create": true })).send().await?;
    let ep: Value = res.json().await?;
    let id = ep["id"].as_str().unwrap().to_string();
    assert_eq!(ep["url"], format!("{}/mcp/{id}", server.state.origin));
    let res = h2.post(url(&server, &format!("/v1/endpoints/{id}/token"))).bearer_auth(&laptop).send().await?;
    let token = res.json::<Value>().await?["token"].as_str().unwrap().to_string();
    let path = format!("/mcp/{id}");

    // initialize over the three HTTP versions.
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } } });
    let (status, version, answer, _) = post(&h1, &server, &path, &token, &init).await;
    assert_eq!((status, version), (200, reqwest::Version::HTTP_11));
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
    let (status, version, answer, _) = post(&h2, &server, &path, &token, &init).await;
    assert_eq!((status, version), (200, reqwest::Version::HTTP_2));
    assert_eq!(answer["result"]["serverInfo"]["name"], "chaoz");
    // F102: the instructions list the AI memory of the scope, not the one out of it.
    let told = answer["result"]["instructions"].as_str().unwrap();
    assert!(told.contains("- Memory: work | #ai-memory #work | ") && !told.contains("Memory: home"), "{told}");
    // The version of the server, not of the client core (ADR-032).
    assert_eq!(answer["result"]["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    // F082: the icon that a client such as ChatGPT shows, and the server serves it.
    let icon = answer["result"]["serverInfo"]["icons"][0]["src"].as_str().unwrap().to_string();
    assert_eq!(icon, format!("{}/favicon.svg", server.state.origin));
    let res = h2.get(&icon).send().await?;
    assert_eq!((res.status().as_u16(), res.headers()["content-type"].to_str()?), (200, "image/svg+xml"));
    let res = h2.get(url(&server, "/favicon.ico")).send().await?;
    assert_eq!((res.status().as_u16(), res.headers()["content-type"].to_str()?), (200, "image/png"));
    assert!(res.bytes().await?.starts_with(b"\x89PNG"));
    let (status, answer) = post_h3(&server, &path, &token, &init).await?;
    assert_eq!(status, 200);
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
    let res = h2.post(url(&server, &path)).bearer_auth(&token).json(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).send().await?;
    assert_eq!(res.status(), 202);

    // The scope: the notes #work of Alice and the shared note of Bob, not the diary.
    let (_, _, list, _) = post(&h2, &server, &path, &token, &call("list_notes", json!({}))).await;
    let titles: Vec<&str> = list["result"]["structuredContent"]["notes"].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap()).collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    assert!(titles.contains(&"Plan #work") && titles.contains(&"Team #work") && titles.contains(&"Memory: work"));
    // F092: the AI memory of the scope, and not the one out of it.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("list_notes", json!({ "tag": "ai-memory" }))).await;
    let memory = out["result"]["structuredContent"]["notes"].as_array().unwrap().clone();
    assert_eq!(memory.len(), 1, "{out}");
    assert_eq!((memory[0]["title"].as_str(), memory[0]["memory"].as_bool()), (Some("Memory: work"), Some(true)));
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("search", json!({ "query": "agents keep" }))).await;
    let hits = out["result"]["structuredContent"]["hits"].as_array().unwrap().clone();
    assert_eq!(hits.len(), 1, "{out}");
    assert_eq!(hits[0]["memory"], true);
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": diary.to_string() }))).await;
    assert_eq!(out["result"]["isError"], true, "a call out of the scope fails");
    // F102: the index and a note by its title stay in the scope.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("index", json!({}))).await;
    let titles: Vec<&str> = out["result"]["structuredContent"]["notes"].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap()).collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    assert!(!titles.contains(&"Diary") && !titles.contains(&"Memory: home"));
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": "Diary" }))).await;
    assert_eq!(out["result"]["isError"], true, "a title out of the scope is not found");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": "Plan", "item": task.to_string() }))).await;
    assert_eq!(out["result"]["structuredContent"]["item"]["text"], "write the release notes", "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("search", json!({ "query": "secret" }))).await;
    assert!(out["result"]["structuredContent"]["hits"].as_array().unwrap().is_empty());
    let (_, _, out, _) = post(&h1, &server, &path, &token, &call("search", json!({ "query": "release" }))).await;
    assert_eq!(out["result"]["structuredContent"]["hits"][0]["item"], task.to_string());

    // Changes: each is a change set with a version before and after it.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("check_item", json!({ "note": plan.to_string(), "item": task.to_string(), "done": true }))).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let (_, out) = post_h3(&server, &path, &token, &call("change_text", json!({ "note": team.to_string(), "text": "Team #work\n\nAI: agenda added" }))).await?;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("create_note", json!({ "text": "Release checklist #work" }))).await;
    let created = out["result"]["structuredContent"]["id"].as_str().unwrap().to_string();
    // A new note with no tag gets the tag of the scope, so the agent reads it after the call.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("create_note", json!({ "text": "Notes of the call" }))).await;
    let untagged = out["result"]["structuredContent"]["id"].as_str().unwrap().to_string();
    // A second note with the same title: the call makes nothing and names the note (F087).
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("create_note", json!({ "text": "notes of the call #work" }))).await;
    assert_eq!(out["result"]["isError"], true, "{out}");
    assert!(out["result"]["content"][0]["text"].as_str().unwrap().contains(&untagged), "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": untagged }))).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    assert!(out["result"]["structuredContent"]["text"].as_str().unwrap().ends_with("\n#work"), "{out}");
    // F061: an outline in one call is one version, and gets the tag of the scope too.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("create_note", json!({ "text": "Sprint", "outline": "- Plan\n  - [ ] Review\n- [x] Demo" }))).await;
    assert_eq!(out["result"]["structuredContent"]["items"], 3, "{out}");
    let sprint = out["result"]["structuredContent"]["id"].as_str().unwrap().to_string();
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": sprint }))).await;
    let note = &out["result"]["structuredContent"];
    assert_eq!(note["text"], "Sprint\n#work", "{out}");
    assert_eq!((note["items"][1]["depth"].as_u64(), note["items"][1]["state"].as_str()), (Some(2), Some("open")));
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("list_versions", json!({ "note": sprint }))).await;
    assert_eq!(out["result"]["structuredContent"]["versions"].as_array().unwrap().len(), 1, "{out}");
    // add_items on the shared note of Bob: the items are in the store of Bob.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("add_items", json!({ "note": team.to_string(), "outline": "- agenda\n  - [ ] budget" }))).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("list_versions", json!({ "note": plan.to_string() }))).await;
    let v = out["result"]["structuredContent"]["versions"].as_array().unwrap().clone();
    assert_eq!(v.len(), 2, "{v:?}");
    assert_eq!((v[0]["author"].as_str(), v[0]["agent"].as_bool()), (Some("Claude"), Some(true)));
    assert_eq!(v[1]["author"], "alice on Laptop");

    // The devices get the changes: the shared note of Bob is in the store of Bob.
    let res = h2.get(url(&server, &format!("/v1/sync/notes/{team}?since=0"))).bearer_auth(&bobs).send().await?;
    let batch = Batch::decode(&res.bytes().await?, usize::MAX)?;
    b.import_batch(&batch)?;
    assert_eq!(b.get(team)?.text, "Team #work\n\nAI: agenda added");
    let agenda = b.children(team)?.into_iter().find(|c| b.get(*c).is_ok_and(|i| i.text == "agenda")).expect("the items of add_items");
    assert_eq!(b.get(b.children(agenda)?[0])?.state, chaoz_core::State::Open);
    let res = h2.get(url(&server, "/v1/sync/notes?since=0")).bearer_auth(&laptop).send().await?;
    let changed: Value = res.json().await?;
    assert!(changed["notes"].as_array().unwrap().iter().any(|n| n == &json!(created)));

    // F098: a cover for an item from bytes, which a device of the owner then downloads. An
    // address into the network of the server is refused, and a note out of the scope takes none.
    let png = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[7u8; 64][..]].concat();
    let cover = json!({ "note": plan.to_string(), "item": task.to_string(), "data": chaoz_mcp::base64(&png) });
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("add_image", cover)).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let hash = out["result"]["structuredContent"]["hash"].as_str().unwrap().to_string();
    let res = h2.get(url(&server, &format!("/v1/sync/attachments/{hash}?note={plan}&length=1000"))).bearer_auth(&laptop).send().await?;
    assert_eq!(res.status(), 200);
    assert_eq!(res.bytes().await?.to_vec(), png);
    for addr in ["https://127.0.0.1/a.png", "https://169.254.169.254/latest/meta-data", "https://localhost/a.png", "http://example.com/a.png"] {
        let (_, _, out, _) = post(&h2, &server, &path, &token, &call("add_image", json!({ "note": plan.to_string(), "item": task.to_string(), "url": addr }))).await;
        assert_eq!(out["result"]["isError"], true, "{addr}: {out}");
    }
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("add_image", json!({ "note": diary.to_string(), "data": chaoz_mcp::base64(&png) }))).await;
    assert_eq!(out["result"]["isError"], true, "{out}");

    // A read-only endpoint has no tool that writes, and the note does not change.
    let res = h2.post(url(&server, "/v1/endpoints")).bearer_auth(&laptop).json(&json!({ "name": "Reader" })).send().await?;
    let reader: Value = res.json().await?;
    let rid = reader["id"].as_str().unwrap().to_string();
    assert_eq!((reader["write"].as_bool(), reader["scope"].as_str()), (Some(false), Some("all")));
    // An agent with OAuth: a token with the scope of this endpoint.
    let oauth_token = connect(&server, &alice, "ChatGPT", &format!("mcp:{rid}"));
    let rpath = format!("/mcp/{rid}");
    let (_, _, out, _) = post(&h2, &server, &rpath, &oauth_token, &call("change_text", json!({ "note": plan.to_string(), "text": "x" }))).await;
    assert_eq!(out["error"]["code"], -32602);
    let ro = json!({ "note": plan.to_string(), "data": chaoz_mcp::base64(b"\x89PNG") });
    let (_, _, out, _) = post(&h2, &server, &rpath, &oauth_token, &call("add_image", ro)).await;
    assert_eq!(out["error"]["code"], -32602);
    let (_, _, out, _) = post(&h2, &server, &rpath, &oauth_token, &call("read_note", json!({ "note": diary.to_string() }))).await;
    assert_eq!(out["result"]["structuredContent"]["text"], "Diary\n\nsecret");
    // The token of an endpoint works only there. The audit log keeps the refusal (F108).
    let (status, _, _, challenge) = post(&h2, &server, &path, &oauth_token, &init).await;
    assert_eq!(status, 401);
    let log = server.state.store.audit_log(20)?;
    assert!(log.iter().any(|e| e.action == "mcp_token_refused" && e.detail.contains("ChatGPT") && e.detail.contains(&format!("mcp:{rid}"))), "{:?}", log.iter().map(|e| &e.detail).collect::<Vec<_>>());
    // The token answer gives the scope mcp that the client asked for, not mcp:<id> (F108).
    let store = &server.state.store;
    let client = store.register_client("Claude", &[CALLBACK.to_string()]).unwrap();
    let code = store.new_code(&alice, &client, CALLBACK, &oauth::challenge(VERIFIER), &format!("mcp:{rid}"), "Claude").unwrap();
    let form = [("grant_type", "authorization_code"), ("code", code.as_str()), ("redirect_uri", CALLBACK), ("client_id", client.as_str()), ("code_verifier", VERIFIER)];
    let answer: Value = h2.post(url(&server, "/oauth/token")).form(&form).send().await?.json().await?;
    assert_eq!(answer["scope"], "mcp");
    let (status, _, _, _) = post(&h2, &server, &rpath, answer["access_token"].as_str().unwrap(), &init).await;
    assert_eq!(status, 200, "the token works at its endpoint");
    let form = [("grant_type", "authorization_code"), ("code", code.as_str()), ("redirect_uri", CALLBACK), ("client_id", client.as_str())];
    assert_eq!(h2.post(url(&server, "/oauth/token")).form(&form).send().await?.status(), 400);
    assert!(store.audit_log(5)?.iter().any(|e| e.action == "token_refused" && e.detail.contains("no code_verifier")));
    assert!(challenge.unwrap().contains(&format!("/.well-known/oauth-protected-resource/mcp/{id}")));
    let res = h2.get(url(&server, "/v1/sync/notes?since=0")).bearer_auth(&oauth_token).send().await?;
    assert_eq!(res.status(), 403);
    let res = h2.get(url(&server, &format!("/.well-known/oauth-protected-resource/mcp/{rid}"))).send().await?;
    assert_eq!(res.json::<Value>().await?["resource"], format!("{}/mcp/{rid}", server.state.origin));

    // The switch turns the endpoint off at once.
    let res = h2.patch(url(&server, &format!("/v1/endpoints/{rid}"))).bearer_auth(&laptop).json(&json!({ "enabled": false })).send().await?;
    assert_eq!(res.status(), 200);
    let (status, ..) = post(&h2, &server, &rpath, &oauth_token, &init).await;
    assert_eq!(status, 403);
    // Bob cannot see or change the endpoints of Alice.
    let res = h2.get(url(&server, &format!("/v1/endpoints/{id}/log"))).bearer_auth(&bobs).send().await?;
    assert_eq!(res.status(), 404);

    // The log of the endpoint: each call, with the tool and the note.
    let res = h2.get(url(&server, &format!("/v1/endpoints/{id}/log"))).bearer_auth(&laptop).send().await?;
    let calls: Value = res.json().await?;
    let tools: Vec<&str> = calls["calls"].as_array().unwrap().iter().map(|c| c["tool"].as_str().unwrap()).collect();
    assert!(tools.contains(&"check_item") && tools.contains(&"read_note"), "{tools:?}");
    assert!(calls["calls"].as_array().unwrap().iter().any(|c| c["note"] == json!(diary.to_string())), "the refused call is in the log too");
    let _ = TextChange::Replace("");
    server.stop().await;
    Ok(())
}

/// F083: the app changes the scope and the rights of an endpoint, and its mark tag goes on each
/// note that the agent creates or changes. The address and the token stay.
#[tokio::test(flavor = "multi_thread")]
async fn a_changed_endpoint_keeps_its_address_and_marks_each_note_of_its_agent() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server")).await;
    let alice = account(&server, "alice");
    let laptop = connect(&server, &alice, "Laptop", oauth::SCOPE_ACCOUNT);
    let h2 = http(&server, false);
    let mut a = Store::open(dir.path().join("a.db"))?;
    let plan = a.create(Position::LastIn(ItemId::ROOT), "Plan #work\n\nship it")?;
    send(&h2, &server, &laptop, &mut a).await;

    // A reader of all notes, with a long token.
    let res = h2.post(url(&server, "/v1/endpoints")).bearer_auth(&laptop).json(&json!({ "name": "Claude" })).send().await?;
    let ep: Value = res.json().await?;
    let id = ep["id"].as_str().unwrap().to_string();
    assert_eq!(ep["mark"], Value::Null);
    let res = h2.post(url(&server, &format!("/v1/endpoints/{id}/token"))).bearer_auth(&laptop).send().await?;
    let token = res.json::<Value>().await?["token"].as_str().unwrap().to_string();
    let path = format!("/mcp/{id}");

    // A mark with a space is refused, and the endpoint does not change.
    let res = h2.patch(url(&server, &format!("/v1/endpoints/{id}"))).bearer_auth(&laptop).json(&json!({ "mark": "ai assisted" })).send().await?;
    assert_eq!(res.status(), 400);
    // The app changes it: the notes #work, write and create, the mark #ai-assisted.
    let change = json!({ "name": "Claude Code", "scope": "tag", "tag": "#work", "write": true, "create": true, "mark": "#ai-assisted" });
    let res = h2.patch(url(&server, &format!("/v1/endpoints/{id}"))).bearer_auth(&laptop).json(&change).send().await?;
    let ep: Value = res.json().await?;
    assert_eq!((ep["name"].as_str(), ep["scope"].as_str(), ep["tag"].as_str(), ep["mark"].as_str()), (Some("Claude Code"), Some("tag"), Some("work"), Some("ai-assisted")));
    assert_eq!((ep["write"].as_bool(), ep["create"].as_bool(), ep["url"].as_str()), (Some(true), Some(true), Some(format!("{}/mcp/{id}", server.state.origin).as_str())));

    // The old token works with the new rights. A new note gets the scope tag and the mark.
    let (status, _, out, _) = post(&h2, &server, &path, &token, &call("create_note", json!({ "text": "Notes of the call" }))).await;
    assert_eq!((status, out["result"]["isError"].as_bool()), (200, Some(false)), "{out}");
    let created = out["result"]["structuredContent"]["id"].as_str().unwrap().to_string();
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": created }))).await;
    assert_eq!(out["result"]["structuredContent"]["text"], "Notes of the call\n#work #ai-assisted", "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("list_versions", json!({ "note": created }))).await;
    assert_eq!(out["result"]["structuredContent"]["versions"].as_array().unwrap().len(), 1, "{out}");

    // A change gets the mark on the tag line (F084) in the same version, also when the new text of the agent leaves it out.
    // F103: the live channel tells the devices the name of the agent.
    let mut hub = server.state.hub.subscribe();
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("change_text", json!({ "note": plan.to_string(), "text": "Plan #work\n\nship it today" }))).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let told = hub.try_recv()?;
    assert_eq!((told.note, told.by.as_deref()), (Some(plan), Some("Claude Code")));
    assert_eq!(told.message()["by"], "Claude Code");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": plan.to_string() }))).await;
    assert_eq!(out["result"]["structuredContent"]["text"], "Plan #work\n#ai-assisted\n\nship it today", "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("change_text", json!({ "note": plan.to_string(), "text": "Plan #work\n\nshipped" }))).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": plan.to_string() }))).await;
    assert_eq!(out["result"]["structuredContent"]["text"], "Plan #work\n#ai-assisted\n\nshipped", "{out}");
    // A note that has the mark keeps its text as the agent wrote it.
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("change_text", json!({ "note": plan.to_string(), "text": "Plan #work #ai-assisted\n\ndone" }))).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": plan.to_string() }))).await;
    assert_eq!(out["result"]["structuredContent"]["text"], "Plan #work #ai-assisted\n\ndone", "{out}");

    // An empty mark clears it: a new note gets only the scope tag.
    let res = h2.patch(url(&server, &format!("/v1/endpoints/{id}"))).bearer_auth(&laptop).json(&json!({ "mark": "" })).send().await?;
    assert_eq!(res.json::<Value>().await?["mark"], Value::Null);
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("create_note", json!({ "text": "Second" }))).await;
    let second = out["result"]["structuredContent"]["id"].as_str().unwrap().to_string();
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": second }))).await;
    assert_eq!(out["result"]["structuredContent"]["text"], "Second\n#work", "{out}");
    server.stop().await;
    Ok(())
}

/// F101: agents exchange zip and tar files on AI memory notes. A file from the endpoint and a
/// file that a device wrote with the sync both go after their time, with their lines.
#[tokio::test(flavor = "multi_thread")]
async fn files_on_ai_memory_expire_on_the_server() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let server = start(&dir.path().join("server")).await;
    let alice = account(&server, "alice");
    let laptop = connect(&server, &alice, "Laptop", oauth::SCOPE_ACCOUNT);
    let h2 = http(&server, false);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
    let day = 24 * 3600 * 1000;

    // A device writes a memory note with a tar file that expires in 2 days, and uploads the bytes.
    let mut tar = vec![1u8; 512];
    tar[257..263].copy_from_slice(b"ustar\0");
    let mut a = Store::open(dir.path().join("a.db"))?;
    let tar_hash = a.put_attachment(&tar)?.hash;
    let line = chaoz_core::expiring_line("snip.tar", &tar_hash, now + 2 * day);
    let snippets = a.create(Position::LastIn(ItemId::ROOT), &format!("Memory: snippets\n#ai-memory\n{line}"))?;
    let code = a.create(Position::LastIn(ItemId::ROOT), "Memory: code\n#ai-memory")?;
    let plain = a.create(Position::LastIn(ItemId::ROOT), "Plain")?;
    send(&h2, &server, &laptop, &mut a).await;
    let res = h2.put(url(&server, &format!("/v1/sync/attachments/{tar_hash}?note={snippets}&offset=0&total={}", tar.len()))).bearer_auth(&laptop).body(tar.clone()).send().await?;
    assert_eq!(res.status(), 200);

    let res = h2.post(url(&server, "/v1/endpoints")).bearer_auth(&laptop).json(&json!({ "name": "Claude", "write": true })).send().await?;
    let id = res.json::<Value>().await?["id"].as_str().unwrap().to_string();
    let res = h2.post(url(&server, &format!("/v1/endpoints/{id}/token"))).bearer_auth(&laptop).send().await?;
    let token = res.json::<Value>().await?["token"].as_str().unwrap().to_string();
    let path = format!("/mcp/{id}");

    // The agent adds a zip for 1 day; a note that is no AI memory takes none.
    let zip = [&b"PK\x03\x04"[..], &[2u8; 26][..], &b"PK\x05\x06"[..], &[0u8; 18][..]].concat();
    let args = json!({ "note": code.to_string(), "data": chaoz_mcp::base64(&zip), "name": "fix.zip", "days": 1 });
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("add_file", args)).await;
    assert_eq!(out["result"]["isError"], false, "{out}");
    let zip_hash = out["result"]["structuredContent"]["hash"].as_str().unwrap().to_string();
    let args = json!({ "note": plain.to_string(), "data": chaoz_mcp::base64(&zip), "name": "fix.zip" });
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("add_file", args)).await;
    assert_eq!(out["result"]["isError"], true, "{out}");
    let (_, _, out, _) = post(&h2, &server, &path, &token, &call("get_file", json!({ "note": snippets.to_string(), "hash": tar_hash }))).await;
    assert_eq!(out["result"]["content"][1]["resource"]["blob"], chaoz_mcp::base64(&tar), "{out}");

    // Before their time nothing goes; after it, the lines and the sealed bytes go.
    let state = server.state.clone();
    let gone = tokio::task::spawn_blocking(move || chaoz_server::attach::expire_files(&state, now + day / 2)).await??;
    assert_eq!(gone, 0);
    let state = server.state.clone();
    let gone = tokio::task::spawn_blocking(move || chaoz_server::attach::expire_files(&state, now + 3 * day)).await??;
    assert_eq!(gone, 2);
    for (note, hash) in [(code, &zip_hash), (snippets, &tar_hash)] {
        let (_, _, out, _) = post(&h2, &server, &path, &token, &call("read_note", json!({ "note": note.to_string() }))).await;
        let text = out["result"]["structuredContent"]["text"].as_str().unwrap().to_string();
        assert!(!text.contains(hash.as_str()) && text.contains("#ai-memory"), "{text}");
        let res = h2.get(url(&server, &format!("/v1/sync/attachments/{hash}?note={note}&length=1000"))).bearer_auth(&laptop).send().await?;
        assert_eq!(res.status(), 404);
        assert!(server.state.store.attachment(&alice, hash)?.is_none());
    }
    server.stop().await;
    Ok(())
}
