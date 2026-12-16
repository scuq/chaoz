//! Tests against a deployed server with two test accounts. Each test is ignored: it needs the
//! network, the accounts, and in the storage tests a limit that the administrator sets.
//!
//! - `CHAOZ_LIVE_FILE`: the credentials file that gpg encrypted, with the passphrase in the
//!   keychain item `chaoz-test-credentials`: `{"server": URL, "accounts": [{"name", "password",
//!   "totp_secret", ...}]}`. The first account owns the notes, the second gets the shares.
//! - `CHAOZ_LIVE_DIR`: a directory for the state between runs: the last TOTP step of each
//!   account, and the device of the storage tests.
//!
//! Run them one after the other, because each sign-in needs a TOTP step of its own:
//!
//!     CHAOZ_LIVE_FILE=.secrets/test-accounts.json.gpg CHAOZ_LIVE_DIR=/tmp/live \
//!       cargo test -p chaoz-sync --test live -- --ignored --test-threads 1 --nocapture live_sync
//!
//! `live_storage_full` needs a limit on the first account that its storage passes, for example
//! 1 MiB. `live_storage_room` needs the limit removed again.

use chaoz_core::{ItemId, Position, Store, TextChange};
use chaoz_sync::{Client, FileVault, MemoryVault, Tls, Vault, begin_login};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct Account {
    name: String,
    password: String,
    secret: Vec<u8>,
}

struct Live {
    origin: String,
    owner: Account,
    member: Account,
    dir: PathBuf,
}

fn base32(text: &str) -> Vec<u8> {
    let (mut bits, mut value, mut out) = (0u32, 0u64, Vec::new());
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'2'..=b'7' => c - b'2' + 26,
            _ => panic!("not base32"),
        };
        value = (value << 5) | u64::from(v);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
        }
    }
    out
}

fn live() -> Live {
    let file = std::env::var("CHAOZ_LIVE_FILE").expect("set CHAOZ_LIVE_FILE");
    let dir = PathBuf::from(std::env::var("CHAOZ_LIVE_DIR").expect("set CHAOZ_LIVE_DIR"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg("security find-generic-password -s chaoz-test-credentials -w | gpg --batch --quiet --pinentry-mode loopback --passphrase-fd 0 -d \"$0\"")
        .arg(&file)
        .output()
        .unwrap();
    assert!(out.status.success(), "the credentials file does not open");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let account = |a: &Value| Account {
        name: a["name"].as_str().unwrap().into(),
        password: a["password"].as_str().unwrap().into(),
        secret: base32(a["totp_secret"].as_str().unwrap()),
    };
    Live { origin: v["server"].as_str().unwrap().trim_end_matches('/').into(), owner: account(&v["accounts"][0]), member: account(&v["accounts"][1]), dir }
}

/// A TOTP step that the account did not use yet: waits for the next step if necessary.
fn fresh_step(dir: &std::path::Path, name: &str) -> u64 {
    let path = dir.join(format!("step-{name}"));
    let last: u64 = std::fs::read_to_string(&path).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    loop {
        let step = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() / 30;
        if step > last {
            std::fs::write(&path, step.to_string()).unwrap();
            return step;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn field<'a>(page: &'a str, name: &str) -> &'a str {
    let start = format!("name=\"{name}\" value=\"");
    let from = page.find(&start).unwrap_or_else(|| panic!("no {name} in the page")) + start.len();
    &page[from..from + page[from..].find('"').unwrap()]
}

/// A device that signs in through the pages of the server, as a browser does.
async fn sign_in(live: &Live, account: &Account, device: &str, vault: Arc<dyn Vault>) -> Arc<Client> {
    let (origin, dev) = (live.origin.clone(), device.to_string());
    let login = tokio::task::spawn_blocking(move || begin_login(&origin, &dev, &Tls::default())).await.unwrap().unwrap();
    let consent = login.url.clone();
    let waiting = tokio::task::spawn_blocking(move || login.finish(Duration::from_secs(60)));

    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let web = reqwest::Client::builder().cookie_store(true).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(30)).build().unwrap();
    let (dir, name) = (live.dir.clone(), account.name.clone());
    let step = run(move || fresh_step(&dir, &name)).await;
    let code = chaoz_server::totp::code(&account.secret, step);
    let res = web.post(format!("{}/login", live.origin)).form(&[("name", account.name.as_str()), ("password", &account.password), ("code", &code), ("next", "")]).send().await.unwrap();
    assert_eq!(res.status(), 303, "the sign-in of {}", account.name);
    let page = web.get(&consent).send().await.unwrap().text().await.unwrap();
    let mut form: Vec<(&str, &str)> =
        ["response_type", "client_id", "redirect_uri", "code_challenge", "code_challenge_method", "scope", "state", "csrf"].iter().map(|n| (*n, field(&page, n))).collect();
    form.extend([("name", device), ("decision", "allow")]);
    let res = web.post(format!("{}/oauth/authorize", live.origin)).form(&form).send().await.unwrap();
    assert_eq!(res.status(), 303, "the consent");
    let back = res.headers()["location"].to_str().unwrap().to_string();
    reqwest::get(back).await.unwrap();
    let account_data = waiting.await.unwrap().unwrap();
    vault.save(&account_data).unwrap();
    Arc::new(Client::restore(vault, Tls::default()).unwrap().unwrap())
}

type Shared = Arc<Mutex<Store>>;

/// Runs a blocking call off the runtime. It starts at the first poll: spawn a task that must
/// run while the test goes on with `tokio::task::spawn_blocking`.
async fn run<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.unwrap()
}

async fn sync(client: &Arc<Client>, store: &Shared) -> chaoz_sync::Report {
    let (c, s) = (client.clone(), store.clone());
    let t = Instant::now();
    let r = run(move || c.sync(&s)).await.unwrap();
    eprintln!("    sync of {}: {} ms, sent {}, changed {}, attachments {}/{}", client.user(), t.elapsed().as_millis(), r.sent, r.changed.len(), r.attachments_sent, r.attachments_got);
    r
}

fn text(store: &Shared, id: ItemId) -> String {
    store.lock().unwrap().get(id).unwrap().text
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the live server and the test accounts"]
async fn live_sync_attachments_shares_versions_and_mcp() {
    let live = live();
    let tmp = tempfile::tempdir().unwrap();
    let open = |name: &str| -> Shared { Arc::new(Mutex::new(Store::open(tmp.path().join(name)).unwrap())) };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();

    eprintln!("1. sign-in of three devices");
    let laptop = sign_in(&live, &live.owner, "live-laptop", Arc::new(MemoryVault::default())).await;
    let member = sign_in(&live, &live.member, "live-laptop", Arc::new(MemoryVault::default())).await;
    let phone = sign_in(&live, &live.owner, "live-phone", Arc::new(MemoryVault::default())).await;
    let (l, p, m) = (open("laptop.db"), open("phone.db"), open("member.db"));
    let lc = laptop.clone();
    let usage = run(move || lc.usage()).await.unwrap();
    eprintln!("    storage of {}: {} of {} bytes", laptop.user(), usage.used, usage.limit);

    eprintln!("2. two devices of one user");
    let (note, milk, bread) = {
        let mut s = l.lock().unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), &format!("Live test {stamp}")).unwrap();
        (note, s.create(Position::LastIn(note), "milk").unwrap(), s.create(Position::LastIn(note), "bread").unwrap())
    };
    assert_eq!(sync(&laptop, &l).await.sent, 1);
    assert!(sync(&phone, &p).await.changed.contains(&note));
    assert_eq!(text(&p, milk), "milk");
    // Both devices change the note while the other does not sync.
    l.lock().unwrap().save_text(milk, TextChange::Replace("milk, 2 l")).unwrap();
    p.lock().unwrap().save_text(bread, TextChange::Replace("rye bread")).unwrap();
    sync(&laptop, &l).await;
    sync(&phone, &p).await;
    sync(&laptop, &l).await;
    for s in [&l, &p] {
        assert_eq!((text(s, milk), text(s, bread)), ("milk, 2 l".to_string(), "rye bread".to_string()));
    }

    eprintln!("3. the live channel through the proxy");
    let stop = Arc::new(AtomicBool::new(false));
    let heard = {
        let (c, stop) = (laptop.clone(), stop.clone());
        tokio::task::spawn_blocking(move || {
            let t = Instant::now();
            let mut at = None;
            let r = c.listen(&stop, Duration::from_secs(40), |e| {
                if e == chaoz_sync::Event::Alive {
                    return;
                }
                eprintln!("    event {e:?} at {} ms", t.elapsed().as_millis());
                at = Some(t.elapsed());
                stop.store(true, Ordering::Relaxed);
            });
            eprintln!("    listen ended at {} ms: {r:?}", t.elapsed().as_millis());
            r.map(|_| at)
        })
    };
    tokio::time::sleep(Duration::from_secs(2)).await;
    p.lock().unwrap().create(Position::LastIn(note), "eggs").unwrap();
    let sent = Instant::now();
    sync(&phone, &p).await;
    let at = heard.await.unwrap().unwrap();
    assert!(at.is_some(), "the laptop heard no change in 40 s");
    eprintln!("    the laptop heard the change at most {} ms after the sync of the phone started", sent.elapsed().as_millis());

    eprintln!("4. attachments of 1 MB and 20 MB");
    let small: Vec<u8> = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &vec![7u8; 1 << 20][..], &stamp.to_be_bytes()[..]].concat();
    let big: Vec<u8> = (0..20 * 1024 * 1024u32).map(|i| (i.wrapping_mul(2_654_435_761).wrapping_add(stamp as u32) >> 13) as u8).collect();
    let (files, small_hash, big_hash) = {
        let mut s = l.lock().unwrap();
        let a = s.put_attachment(&small).unwrap();
        let b = s.put_attachment(&big).unwrap();
        let text = format!("Files {stamp}\n\n![shot.png](att:{})\n\n[video.bin](att:{})\n", a.hash, b.hash);
        (s.create(Position::LastIn(ItemId::ROOT), &text).unwrap(), a.hash, b.hash)
    };
    let t = Instant::now();
    let r = sync(&laptop, &l).await;
    assert_eq!((r.sent, r.attachments_sent), (1, 2), "{r:?}");
    eprintln!("    upload of 21 MB: {} ms", t.elapsed().as_millis());
    let r = sync(&phone, &p).await;
    assert_eq!(r.attachments_got, 1, "{r:?}");
    assert_eq!(r.attachments_missing, vec![(files, big_hash.clone())]);
    assert!(p.lock().unwrap().attachment_path(&small_hash).is_some());
    let (pc, ps, h) = (phone.clone(), p.clone(), big_hash.clone());
    let t = Instant::now();
    assert!(run(move || pc.fetch_attachment(&ps, files, &h)).await.unwrap());
    eprintln!("    download of 20 MB: {} ms", t.elapsed().as_millis());
    assert!(std::fs::read(p.lock().unwrap().attachment_path(&big_hash).unwrap()).unwrap() == big);
    let (mc, ms, h) = (member.clone(), m.clone(), big_hash.clone());
    assert!(!run(move || mc.fetch_attachment(&ms, files, &h)).await.unwrap(), "the other user gets no attachment");

    eprintln!("5. a share with the roles read and write");
    let member_name = live.member.name.clone();
    let (lc, n) = (laptop.clone(), member_name.clone());
    run(move || lc.share(note, &n, "read")).await.unwrap();
    assert!(sync(&member, &m).await.changed.contains(&note));
    assert!(m.lock().unwrap().is_read_only(note).unwrap());
    assert_eq!(text(&m, milk), "milk, 2 l");
    // A device that does not obey the mark: the server refuses its change.
    m.lock().unwrap().set_read_only(note, false).unwrap();
    m.lock().unwrap().save_text(milk, TextChange::Replace("member was here")).unwrap();
    let r = sync(&member, &m).await;
    assert_eq!(r.refused, vec![note]);
    assert_eq!(text(&m, milk), "milk, 2 l");
    let (lc, n) = (laptop.clone(), member_name.clone());
    run(move || lc.share(note, &n, "write")).await.unwrap();
    sync(&member, &m).await;
    assert!(!m.lock().unwrap().is_read_only(note).unwrap());
    m.lock().unwrap().save_text(bread, TextChange::Replace("rye bread from the member")).unwrap();
    let r = sync(&member, &m).await;
    assert!(r.refused.is_empty() && r.waiting.is_empty(), "{r:?}");
    sync(&laptop, &l).await;
    assert_eq!(text(&l, bread), "rye bread from the member");
    let (lc, n) = (laptop.clone(), member_name.clone());
    run(move || lc.unshare(note, &n)).await.unwrap();
    sync(&member, &m).await;
    assert!(m.lock().unwrap().is_read_only(note).unwrap(), "the copy of an ended share is read-only");

    eprintln!("6. versions and a restore");
    let lc = laptop.clone();
    let saved = run(move || lc.save_version(note)).await.unwrap();
    eprintln!("    saved version {saved:?}");
    let before = text(&l, milk);
    l.lock().unwrap().save_text(milk, TextChange::Replace("oat milk")).unwrap();
    sync(&laptop, &l).await;
    let lc = laptop.clone();
    let (versions, old) = run(move || {
        let versions = lc.versions(note).unwrap();
        let seq = saved.unwrap_or(versions.last().unwrap().seq);
        (versions, lc.version(note, seq).unwrap())
    })
    .await;
    assert!(!versions.is_empty());
    eprintln!("    {} versions, the newest by {}", versions.len(), versions[0].author);
    l.lock().unwrap().restore_note(&old).unwrap();
    sync(&laptop, &l).await;
    assert_eq!(text(&l, milk), before);
    sync(&phone, &p).await;
    assert_eq!(text(&p, milk), before);

    eprintln!("7. an MCP endpoint with a long token");
    let lc = laptop.clone();
    let (id, url, token) = run(move || {
        let e = lc.create_endpoint(json!({ "name": "live test", "scope": "notes", "notes": [note.to_string()], "write": true })).unwrap();
        let id = e["id"].as_str().unwrap().to_string();
        let t = lc.endpoint_token(&id).unwrap();
        (id, e["url"].as_str().unwrap().to_string(), t)
    })
    .await;
    let web = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().unwrap();
    let rpc = |method: &str, params: Value| {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let req = web.post(&url).bearer_auth(&token).header("content-type", "application/json").header("accept", "application/json, text/event-stream").body(body.to_string());
        async move { serde_json::from_str::<Value>(&req.send().await.unwrap().text().await.unwrap()).unwrap() }
    };
    let init = rpc("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "live", "version": "1" } })).await;
    eprintln!("    server {} {}", init["result"]["serverInfo"]["name"], init["result"]["serverInfo"]["version"]);
    let tools = rpc("tools/list", json!({})).await;
    eprintln!("    {} tools", tools["result"]["tools"].as_array().map_or(0, Vec::len));
    let read = rpc("tools/call", json!({ "name": "read_note", "arguments": { "note": note.to_string() } })).await;
    assert_eq!(read["result"]["isError"], false, "{read}");
    assert!(read.to_string().contains("rye bread from the member"));
    let other = rpc("tools/call", json!({ "name": "read_note", "arguments": { "note": files.to_string() } })).await;
    assert!(other["result"]["isError"] == true || other["error"].is_object(), "a note outside the scope: {other}");
    let add = rpc("tools/call", json!({ "name": "add_item", "arguments": { "note": note.to_string(), "text": "added by the agent" } })).await;
    assert_eq!(add["result"]["isError"], false, "{add}");
    sync(&laptop, &l).await;
    let children = l.lock().unwrap().children(note).unwrap();
    assert!(children.iter().any(|c| text(&l, *c) == "added by the agent"));
    let lc = laptop.clone();
    run(move || lc.delete_endpoint(&id)).await.unwrap();

    eprintln!("8. sign-out");
    for (c, s) in [(&laptop, &l), (&phone, &p), (&member, &m)] {
        let (c, s) = (c.clone(), s.clone());
        run(move || c.sign_out(&s, false)).await.unwrap();
    }
    eprintln!("all steps passed");
}

/// The device of the storage tests: kept in `CHAOZ_LIVE_DIR` between the two runs.
async fn storage_device(live: &Live) -> (Arc<Client>, Shared) {
    let dir = live.dir.join("storage");
    std::fs::create_dir_all(&dir).unwrap();
    let vault: Arc<dyn Vault> = Arc::new(FileVault(dir.join("vault.json")));
    let store: Shared = Arc::new(Mutex::new(Store::open(dir.join("device.db")).unwrap()));
    let client = match Client::restore(vault.clone(), Tls::default()).unwrap() {
        Some(c) => Arc::new(c),
        None => sign_in(live, &live.owner, "live-storage", vault).await,
    };
    (client, store)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the live server and a small storage limit on the first account"]
async fn live_storage_full() {
    let live = live();
    let (client, store) = storage_device(&live).await;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let note = store.lock().unwrap().create(Position::LastIn(ItemId::ROOT), &format!("Waits for room {stamp}")).unwrap();
    std::fs::write(live.dir.join("storage/waiting-note"), note.to_string()).unwrap();
    let r = sync(&client, &store).await;
    assert!(r.full && r.sent == 0, "{r:?}");
    let u = r.usage.expect("the server gives the storage");
    eprintln!("    full: {} of {} bytes, room {}, near {}", u.used, u.limit, u.room, u.near());
    eprintln!("    waits: {:?}", r.waiting);
    assert_eq!(text(&store, note), format!("Waits for room {stamp}"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the live server and the default limit on the first account again"]
async fn live_storage_room() {
    let live = live();
    let (client, store) = storage_device(&live).await;
    let r = sync(&client, &store).await;
    assert!(!r.full && r.waiting.is_empty() && r.sent >= 1, "{r:?}");
    let u = r.usage.unwrap();
    eprintln!("    room again: {} of {} bytes", u.used, u.limit);
    let (c, s) = (client.clone(), store.clone());
    run(move || c.sign_out(&s, false)).await.unwrap();
    std::fs::remove_dir_all(live.dir.join("storage")).unwrap();
}
