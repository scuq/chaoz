//! F031: two devices of one user sign in through the browser and sync through a test server.

use chaoz_core::{Flag, ItemId, Position, State, Store, TextChange};
use chaoz_server::accounts::{self, SignIn};
use chaoz_server::config::{Config, Registration};
use chaoz_server::keys::MasterKey;
use chaoz_server::serve::{self, Running};
use chaoz_server::totp;
use chaoz_sync::{Client, Event, MemoryVault, Tls, Vault, begin_app_login, begin_login};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PASSWORD: &str = "correct horse battery staple";
const SECRET: [u8; 20] = [7; 20];

async fn start(dir: &std::path::Path) -> Running {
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

fn account(server: &Running, name: &str) {
    let id = uuid::Builder::from_random_bytes(chaoz_server::keys::random().unwrap()).into_uuid().to_string();
    let signin = SignIn::Password { hash: accounts::hash_password(PASSWORD).unwrap(), totp_secret: SECRET.to_vec(), totp_step: 0 };
    server.state.store.signup(&id, name, None, true, &signin).map_err(|_| "signup").unwrap();
}

fn field<'a>(page: &'a str, name: &str) -> &'a str {
    let start = format!("name=\"{name}\" value=\"");
    let from = page.find(&start).unwrap_or_else(|| panic!("no {name} in {page}")) + start.len();
    &page[from..from + page[from..].find('"').unwrap()]
}

/// The user in the browser: signs in and approves the device. Gives the address that the browser goes to.
async fn browser_approves(server: &Running, name: &str, device: &str, step: u64, consent: &str) -> String {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let web = reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .cookie_store(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let code = totp::code(&SECRET, step);
    let res = web.post(format!("{}/login", server.state.origin)).form(&[("name", name), ("password", PASSWORD), ("code", &code), ("next", "")]).send().await.unwrap();
    assert_eq!(res.status(), 303, "{}", res.text().await.unwrap());
    let page = web.get(consent).send().await.unwrap().text().await.unwrap();
    let mut form: Vec<(&str, &str)> =
        ["response_type", "client_id", "redirect_uri", "code_challenge", "code_challenge_method", "scope", "state", "csrf"].iter().map(|n| (*n, field(&page, n))).collect();
    form.extend([("name", device), ("decision", "allow")]);
    let res = web.post(format!("{}/oauth/authorize", server.state.origin)).form(&form).send().await.unwrap();
    assert_eq!(res.status(), 303);
    res.headers()["location"].to_str().unwrap().to_string()
}

/// A device that signs in as `name` through the browser.
async fn sign_in(server: &Running, name: &str, device: &str, step: u64) -> (Client, Arc<MemoryVault>) {
    let tls = Tls { root_pem: Some(server.cert_pem.clone()) };
    let t = tls.clone();
    let (origin, dev) = (server.state.origin.clone(), device.to_string());
    let login = tokio::task::spawn_blocking(move || begin_login(&origin, &dev, &t)).await.unwrap().unwrap();
    let consent = login.url.clone();
    let waiting = tokio::task::spawn_blocking(move || login.finish(Duration::from_secs(30)));
    let back = browser_approves(server, name, device, step, &consent).await;
    assert!(back.starts_with("http://127.0.0.1:"), "{back}");
    let page = reqwest::get(back).await.unwrap().text().await.unwrap();
    assert!(page.contains("signed in"), "{page}");
    let account = waiting.await.unwrap().unwrap();
    assert_eq!(account.user, name);
    let vault = Arc::new(MemoryVault::default());
    vault.save(&account).unwrap();
    (Client::restore(vault.clone(), tls).unwrap().unwrap(), vault)
}

fn dump(s: &Mutex<Store>) -> String {
    fn walk(s: &Store, id: ItemId, depth: usize, out: &mut String) {
        for c in s.children(id).unwrap() {
            let item = s.get(c).unwrap();
            out.push_str(&format!("{}{:?} {}\n", "  ".repeat(depth), item.state, item.text));
            walk(s, c, depth + 1, out);
        }
    }
    let s = s.lock().unwrap();
    let mut out = String::new();
    for note in s.children(ItemId::ROOT).unwrap() {
        out.push_str(&format!("pinned={} {}\n", s.flag(note, Flag::Pinned).unwrap().0, s.get(note).unwrap().text));
        walk(&s, note, 0, &mut out);
    }
    out
}

async fn sync(client: &Arc<Client>, store: &Arc<Mutex<Store>>) -> chaoz_sync::Report {
    let (c, s) = (client.clone(), store.clone());
    tokio::task::spawn_blocking(move || c.sync(&s)).await.unwrap().unwrap()
}

/// F113: the iOS app gets the redirect itself (ADR-048). A callback of a different sign-in or to
/// a different address is refused.
#[tokio::test(flavor = "multi_thread")]
async fn an_app_signs_in_with_the_redirect_that_it_receives() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    account(&server, "alice");
    let tls = Tls { root_pem: Some(server.cert_pem.clone()) };
    let begin = || {
        let (origin, t) = (server.state.origin.clone(), tls.clone());
        tokio::task::spawn_blocking(move || begin_app_login(&origin, "chaoz on iPhone", "chaoz://callback", &t))
    };
    let first = begin().await.unwrap().unwrap();
    let second = begin().await.unwrap().unwrap();
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let back = browser_approves(&server, "alice", "chaoz on iPhone", step, &first.url).await;
    assert!(back.starts_with("chaoz://callback?"), "{back}");

    let b = back.clone();
    let err = tokio::task::spawn_blocking(move || second.finish_callback(&b)).await.unwrap().unwrap_err();
    assert!(err.to_string().contains("does not belong"), "{err}");
    let other = begin().await.unwrap().unwrap();
    let wrong = back.replace("chaoz://callback", "chaoz://other");
    let err = tokio::task::spawn_blocking(move || other.finish_callback(&wrong)).await.unwrap().unwrap_err();
    assert!(err.to_string().contains("different address"), "{err}");
    let waits = begin().await.unwrap().unwrap();
    let err = tokio::task::spawn_blocking(move || waits.finish(Duration::from_secs(1))).await.unwrap().unwrap_err();
    assert!(err.to_string().contains("waits for the app"), "{err}");

    let account = tokio::task::spawn_blocking(move || first.finish_callback(&back)).await.unwrap().unwrap();
    assert_eq!(account.user, "alice");
    let vault = Arc::new(MemoryVault::default());
    vault.save(&account).unwrap();
    let client = Client::restore(vault, tls).unwrap().unwrap();
    assert_eq!(client.user(), "alice");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_sign_in_and_get_the_same_notes() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    account(&server, "alice");
    account(&server, "bob");
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let (laptop, _) = sign_in(&server, "alice", "Laptop", step).await;
    let (phone, phone_vault) = sign_in(&server, "alice", "Phone", step + 1).await;
    let (laptop, phone) = (Arc::new(laptop), Arc::new(phone));
    let open = |name: &str| Arc::new(Mutex::new(Store::open(dir.path().join(name)).unwrap()));
    let (l, p) = (open("laptop.db"), open("phone.db"));

    let (note, milk, bread) = {
        let mut s = l.lock().unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), "Shopping").unwrap();
        (note, s.create(Position::LastIn(note), "milk").unwrap(), s.create(Position::LastIn(note), "bread").unwrap())
    };
    let r = sync(&laptop, &l).await;
    assert_eq!(r.sent, 1);
    let r = sync(&phone, &p).await;
    assert_eq!(r.changed, vec![note]);
    assert_eq!(dump(&p), dump(&l));

    // The network is off: both devices work. Then it is on again.
    {
        let mut s = l.lock().unwrap();
        s.save_text(milk, TextChange::Replace("milk, 2 l")).unwrap();
        s.create(Position::FirstIn(bread), "rye").unwrap();
    }
    let ideas = {
        let mut s = p.lock().unwrap();
        s.set_state(bread, State::Done).unwrap();
        s.set_flag(note, Flag::Pinned, true).unwrap();
        s.create(Position::LastIn(ItemId::ROOT), "Ideas").unwrap()
    };
    sync(&laptop, &l).await;
    sync(&phone, &p).await;
    sync(&laptop, &l).await;
    assert_eq!(dump(&p), dump(&l));
    assert!(dump(&l).contains("Done bread") && dump(&l).contains("pinned=true") && dump(&l).contains("Ideas"), "{}", dump(&l));
    assert!(l.lock().unwrap().children(ItemId::ROOT).unwrap().contains(&ideas));

    // The live channel tells the phone of a change of the laptop.
    let stop = chaoz_sync::stop_flag();
    let (pc, st) = (phone.clone(), stop.clone());
    let heard = tokio::task::spawn_blocking(move || {
        let mut events = Vec::new();
        pc.listen(&st, Duration::from_secs(20), |e| {
            if e == Event::Alive {
                return;
            }
            events.push(e);
            st.store(true, Ordering::Relaxed);
        })
        .unwrap();
        events
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    l.lock().unwrap().save_text(milk, TextChange::Replace("milk, 3 l")).unwrap();
    sync(&laptop, &l).await;
    assert_eq!(heard.await.unwrap(), vec![Event::Note(note)]);

    // F034: the history. The edits of the phone ended the run of the laptop: one version or more.
    let lc = laptop.clone();
    let (versions, content, saved) = tokio::task::spawn_blocking(move || {
        let saved = lc.save_version(note).unwrap();
        let versions = lc.versions(note).unwrap();
        let content = lc.version(note, versions.last().unwrap().seq).unwrap();
        (versions, content, saved)
    })
    .await
    .unwrap();
    assert!(saved.is_some() && versions.len() >= 2, "{versions:?}");
    assert_eq!(versions[0].author, "alice on Laptop");
    // The first run of the laptop ends with its offline edits, when the phone sends its own.
    assert_eq!(content.markdown(), "Shopping\n\n- milk, 2 l\n- bread\n  - rye");

    // Bob has a copy of the note of Alice, as a note that Alice shared. The server refuses his
    // change: his device takes it back and shows the note as read-only.
    let (bobs, _) = sign_in(&server, "bob", "Laptop", step).await;
    let bobs = Arc::new(bobs);
    let b = open("bob.db");
    let snapshot = l.lock().unwrap().snapshot_note(note).unwrap();
    {
        let mut s = b.lock().unwrap();
        s.import_batch(&snapshot).unwrap();
        s.save_text(milk, TextChange::Replace("milk of Bob")).unwrap();
    }
    let r = sync(&bobs, &b).await;
    assert_eq!(r.refused, vec![note]);
    let mut s = b.lock().unwrap();
    assert!(s.is_read_only(note).unwrap());
    assert_ne!(s.get(milk).unwrap().text, "milk of Bob", "the change went back");
    assert!(matches!(s.save_text(milk, TextChange::Replace("again")), Err(chaoz_core::Error::ReadOnly(n)) if n == note));
    assert!(s.set_flag(note, Flag::Pinned, true).is_ok(), "personal data stays writable");
    drop(s);
    assert!(!dump(&l).contains("Bob"));

    // Sign Out with the removal of the notes: the store is empty, and the token is gone.
    let p2 = p.clone();
    tokio::task::spawn_blocking(move || phone.sign_out(&p2, true)).await.unwrap().unwrap();
    assert!(p.lock().unwrap().children(ItemId::ROOT).unwrap().is_empty());
    assert!(phone_vault.load().unwrap().is_none());
    let s = p.lock().unwrap();
    assert_eq!(s.peer(&server.state.origin).unwrap(), Default::default());
    drop(s);
    server.stop().await;
}

/// F032: a file of 20 MB goes to a second device in parts. A user who cannot read the note does not get it.
#[tokio::test(flavor = "multi_thread")]
async fn a_large_attachment_syncs_and_no_other_user_gets_it() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    account(&server, "alice");
    account(&server, "bob");
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let (laptop, _) = sign_in(&server, "alice", "Laptop", step).await;
    let (phone, _) = sign_in(&server, "alice", "Phone", step + 1).await;
    let (bob, _) = sign_in(&server, "bob", "Laptop", step).await;
    let (laptop, phone, bob) = (Arc::new(laptop), Arc::new(phone), Arc::new(bob));
    let open = |name: &str| Arc::new(Mutex::new(Store::open(dir.path().join(name)).unwrap()));
    let (l, p, b) = (open("laptop.db"), open("phone.db"), open("bob.db"));

    let big: Vec<u8> = (0..20 * 1024 * 1024u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let small = [&[0x89, b'P', b'N', b'G'][..], &[1u8; 5000][..]].concat();
    let (note, poster, big_hash, small_hash) = {
        let mut s = l.lock().unwrap();
        let a = s.put_attachment(&big).unwrap();
        let c = s.put_attachment(&small).unwrap();
        let text = format!("Files\n\n[video.bin](att:{})\n", a.hash);
        let note = s.create(Position::LastIn(ItemId::ROOT), &text).unwrap();
        let card = format!("A series\n![Cover](att:{})", c.hash);
        let poster = s.create(Position::LastIn(note), &card).unwrap();
        (note, poster, a.hash, c.hash)
    };
    let r = sync(&laptop, &l).await;
    assert_eq!((r.sent, r.attachments_sent), (1, 2));
    assert_eq!(sync(&laptop, &l).await.attachments_sent, 0, "the server has both");

    // The phone gets the small image at once, and the large file when the user opens the note.
    let r = sync(&phone, &p).await;
    assert_eq!(r.attachments_got, 1);
    assert_eq!(r.attachments_missing, vec![(note, big_hash.clone())]);
    {
        let phone = p.lock().unwrap();
        assert_eq!(phone.get(poster).unwrap().text, format!("A series\n![Cover](att:{small_hash})"));
        let path = phone.attachment_path(&small_hash).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), small);
    }
    let (pc, ps, h) = (phone.clone(), p.clone(), big_hash.clone());
    assert!(tokio::task::spawn_blocking(move || pc.fetch_attachment(&ps, note, &h)).await.unwrap().unwrap());
    let got = std::fs::read(p.lock().unwrap().attachment_path(&big_hash).unwrap()).unwrap();
    assert!(got == big, "the 20 MB file came whole");

    // Bob knows the note id and the hash: the server gives him nothing.
    let (bc, bs, h) = (bob.clone(), b.clone(), big_hash.clone());
    assert!(!tokio::task::spawn_blocking(move || bc.fetch_attachment(&bs, note, &h)).await.unwrap().unwrap());
    assert!(b.lock().unwrap().attachment_path(&big_hash).is_none());

    // The attachment is sealed on the server: no file shows the bytes.
    for entry in std::fs::read_dir(dir.path().join("server/blobs")).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(!bytes.windows(4096).any(|w| w == &big[1_000_000..1_004_096]));
    }
    server.stop().await;
}

/// F033: Alice shares a note with Bob (write) and Carol (read). The server holds each user to the role.
#[tokio::test(flavor = "multi_thread")]
async fn a_shared_note_syncs_with_each_role_and_the_end_of_a_share_stops_it() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    for name in ["alice", "bob", "carol"] {
        account(&server, name);
    }
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let (alice, _) = sign_in(&server, "alice", "Laptop", step).await;
    let (bob, _) = sign_in(&server, "bob", "Laptop", step).await;
    let (carol, _) = sign_in(&server, "carol", "Laptop", step).await;
    let (alice, bob, carol) = (Arc::new(alice), Arc::new(bob), Arc::new(carol));
    let open = |name: &str| Arc::new(Mutex::new(Store::open(dir.path().join(name)).unwrap()));
    let (a, b, c) = (open("alice.db"), open("bob.db"), open("carol.db"));
    let call = |client: &Arc<Client>, f: Box<dyn FnOnce(&Client) -> chaoz_sync::Result<()> + Send>| {
        let client = client.clone();
        tokio::task::spawn_blocking(move || f(&client))
    };

    let (note, item) = {
        let mut s = a.lock().unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), "Team plan").unwrap();
        (note, s.create(Position::LastIn(note), "book a room").unwrap())
    };
    let private = a.lock().unwrap().create(Position::LastIn(ItemId::ROOT), "Diary").unwrap();
    sync(&alice, &a).await;
    call(&alice, Box::new(move |c| c.share(note, "bob", "write"))).await.unwrap().unwrap();
    call(&alice, Box::new(move |c| c.share(note, "carol", "read"))).await.unwrap().unwrap();
    let info = tokio::task::spawn_blocking({
        let c = carol.clone();
        move || c.share_info(note)
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!((info.owner.as_str(), info.role.as_str(), info.members.len()), ("alice", "read", 2));

    // Read and write: Bob and Carol get the note, not the diary of Alice.
    let r = sync(&bob, &b).await;
    assert!(r.changed.contains(&note));
    sync(&carol, &c).await;
    assert!(!dump(&b).contains("Diary") && dump(&b).contains("book a room"));
    assert!(!b.lock().unwrap().is_read_only(note).unwrap());
    assert!(c.lock().unwrap().is_read_only(note).unwrap());
    assert_eq!(c.lock().unwrap().share_mark(note).unwrap().unwrap().owner, "alice");
    b.lock().unwrap().save_text(item, TextChange::Replace("book room 4")).unwrap();
    b.lock().unwrap().set_flag(note, Flag::Pinned, true).unwrap();
    let r = sync(&bob, &b).await;
    assert!(r.refused.is_empty() && r.waiting.is_empty(), "{r:?}");
    sync(&alice, &a).await;
    sync(&carol, &c).await;
    assert_eq!(a.lock().unwrap().get(item).unwrap().text, "book room 4");
    assert_eq!(c.lock().unwrap().get(item).unwrap().text, "book room 4");
    assert!(!a.lock().unwrap().flag(note, Flag::Pinned).unwrap().0, "the pin of Bob is personal");
    assert_eq!(a.lock().unwrap().notes(&chaoz_core::NoteFilter::Shared, 10).unwrap(), vec![note]);
    assert!(matches!(c.lock().unwrap().save_text(item, TextChange::Replace("x")), Err(chaoz_core::Error::ReadOnly(_))));

    // A refused write: a device of Carol that does not obey the mark.
    c.lock().unwrap().set_read_only(note, false).unwrap();
    c.lock().unwrap().save_text(item, TextChange::Replace("Carol was here")).unwrap();
    let r = sync(&carol, &c).await;
    assert_eq!(r.refused, vec![note]);
    assert_eq!(c.lock().unwrap().get(item).unwrap().text, "book room 4");
    assert!(c.lock().unwrap().is_read_only(note).unwrap());

    // Only the owner moves a shared note to the trash: the server refuses the move of Bob.
    b.lock().unwrap().delete(note).unwrap();
    let r = sync(&bob, &b).await;
    assert_eq!(r.refused, vec![note]);
    assert!(!b.lock().unwrap().in_trash(note).unwrap());
    assert!(!b.lock().unwrap().is_read_only(note).unwrap(), "the role write stays");

    // A role change while Bob is offline: his edit goes back, and the note is read-only.
    b.lock().unwrap().save_text(item, TextChange::Replace("offline edit of Bob")).unwrap();
    call(&alice, Box::new(move |c| c.share(note, "bob", "read"))).await.unwrap().unwrap();
    let r = sync(&bob, &b).await;
    assert_eq!(r.refused, vec![note]);
    assert_eq!(b.lock().unwrap().get(item).unwrap().text, "book room 4");
    assert!(b.lock().unwrap().is_read_only(note).unwrap());
    assert_eq!(b.lock().unwrap().share_mark(note).unwrap().unwrap().role, chaoz_core::ShareRole::Read);

    // The end of a share: Carol keeps a read-only copy, and the server gives her nothing more.
    call(&alice, Box::new(move |c| c.unshare(note, "carol"))).await.unwrap().unwrap();
    let png = [&[0x89, b'P', b'N', b'G'][..], &[7u8; 64]].concat();
    let hash = a.lock().unwrap().put_attachment(&png).unwrap().hash;
    a.lock().unwrap().save_text(item, TextChange::Replace(&format!("after the end of the share ![plan](att:{hash})"))).unwrap();
    sync(&alice, &a).await;
    let (cc, cs, h) = (carol.clone(), c.clone(), hash.clone());
    let got = tokio::task::spawn_blocking(move || cc.fetch_attachment(&cs, note, &h)).await.unwrap().unwrap();
    assert!(!got, "the server gives no attachment of the note after the end of the share");
    let bb = bob.clone();
    let bs = b.clone();
    assert!(tokio::task::spawn_blocking(move || bb.fetch_attachment(&bs, note, &hash)).await.unwrap().unwrap(), "Bob can still read it");
    let r = sync(&carol, &c).await;
    assert!(r.changed.contains(&note));
    assert!(c.lock().unwrap().share_mark(note).unwrap().is_none());
    assert!(c.lock().unwrap().is_read_only(note).unwrap());
    assert_eq!(c.lock().unwrap().get(item).unwrap().text, "book room 4");
    let cc = carol.clone();
    let refused = tokio::task::spawn_blocking(move || cc.versions(note)).await.unwrap();
    assert!(matches!(refused, Err(chaoz_sync::Error::Server { status: 404, .. })), "{refused:?}");
    let _ = private;

    // F035: the endpoints of Alice through the client of the app.
    let ac = alice.clone();
    let (made, token, listed, log) = tokio::task::spawn_blocking(move || {
        let made = ac.create_endpoint(serde_json::json!({ "name": "Claude", "scope": "tag", "tag": "work" })).unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        let token = ac.endpoint_token(&id).unwrap();
        ac.update_endpoint(&id, serde_json::json!({ "enabled": false })).unwrap();
        let listed = ac.endpoints().unwrap();
        let log = ac.endpoint_log(&id).unwrap();
        ac.delete_endpoint(&id).unwrap();
        assert!(ac.endpoints().unwrap().is_empty());
        (made, token, listed, log)
    })
    .await
    .unwrap();
    assert_eq!((made["write"].as_bool(), made["scope"].as_str()), (Some(false), Some("tag")));
    assert!(token.starts_with("chaoz_mcp_"));
    assert_eq!(listed[0]["enabled"], false);
    assert!(log.is_empty());

    // Bob leaves: his copy goes, and Alice has no member left.
    let (bc, bs) = (bob.clone(), b.clone());
    tokio::task::spawn_blocking(move || bc.leave(&bs, note)).await.unwrap().unwrap();
    assert!(b.lock().unwrap().get(note).is_err());
    let ac = alice.clone();
    let info = tokio::task::spawn_blocking(move || ac.share_info(note)).await.unwrap().unwrap();
    assert!(info.members.is_empty());
    sync(&alice, &a).await;
    assert!(a.lock().unwrap().share_mark(note).unwrap().is_none());
    server.stop().await;
}

/// F036: the example of the owner. A note with a pasted screenshot asks "make a clean note of
/// this". A scripted agent finds the request through an MCP endpoint, reads the image, rewrites
/// the note, and finishes the request. The device gets the change and the answer, and a restore
/// brings the first text back.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_answers_a_help_request_and_a_restore_takes_its_change_back() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    account(&server, "alice");
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let (laptop, _) = sign_in(&server, "alice", "Laptop", step).await;
    let laptop = Arc::new(laptop);
    let l = Arc::new(Mutex::new(Store::open(dir.path().join("laptop.db")).unwrap()));

    let shot = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[3u8; 3000][..]].concat();
    let first = {
        let mut s = l.lock().unwrap();
        let a = s.put_attachment(&shot).unwrap();
        format!("Board\n\n![shot.png](att:{})\n", a.hash)
    };
    let note = {
        let mut s = l.lock().unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), &first).unwrap();
        s.ask_help(note, "make a clean note of this", "alice").unwrap();
        note
    };
    sync(&laptop, &l).await;

    // The user makes an endpoint that can change notes, with a long token for the agent.
    let lc = laptop.clone();
    let (url, token) = tokio::task::spawn_blocking(move || {
        let e = lc.create_endpoint(serde_json::json!({ "name": "Claude", "write": true })).unwrap();
        let t = lc.endpoint_token(e["id"].as_str().unwrap()).unwrap();
        (e["url"].as_str().unwrap().to_string(), t)
    })
    .await
    .unwrap();

    // The agent: a script that calls the tools over HTTP.
    let web = reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .build()
        .unwrap();
    let call = |tool: &str, args: serde_json::Value| {
        let body = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        let req = web.post(&url).bearer_auth(&token).header("content-type", "application/json").header("accept", "application/json, text/event-stream").body(body.to_string());
        async move {
            let out: serde_json::Value = serde_json::from_str(&req.send().await.unwrap().text().await.unwrap()).unwrap();
            assert_eq!(out["result"]["isError"], false, "{out}");
            out["result"].clone()
        }
    };
    let open = call("open_requests", serde_json::json!({})).await;
    let requests = open["structuredContent"]["requests"].as_array().unwrap().clone();
    assert_eq!(requests.len(), 1, "{open}");
    assert_eq!((requests[0]["note"].as_str(), requests[0]["request"]["text"].as_str()), (Some(note.to_string().as_str()), Some("make a clean note of this")));
    let taken = call("take_request", serde_json::json!({ "note": note.to_string() })).await;
    assert_eq!(taken["structuredContent"]["request"]["state"], "taken");
    let hash = taken["structuredContent"]["note"]["attachments"][0]["hash"].as_str().unwrap().to_string();
    let image = call("get_image", serde_json::json!({ "note": note.to_string(), "hash": hash })).await;
    assert_eq!(image["content"][0]["mimeType"], "image/png");
    assert!(call("open_requests", serde_json::json!({})).await["structuredContent"]["requests"].as_array().unwrap().is_empty());
    let clean = "Board\n\n- Plan the release\n- Fix the login";
    call("change_text", serde_json::json!({ "note": note.to_string(), "text": clean })).await;
    let done = call("finish_request", serde_json::json!({ "note": note.to_string(), "answer": "I wrote the board as a list." })).await;
    let made: Vec<u64> = serde_json::from_value(done["structuredContent"]["request"]["versions"].clone()).unwrap();
    assert!(!made.is_empty(), "{done}");

    // The device gets the clean note and the answer, with the versions of the agent.
    sync(&laptop, &l).await;
    let r = l.lock().unwrap().help_request(note).unwrap().unwrap();
    assert_eq!((r.state, r.agent.as_str(), r.answer.as_str()), (chaoz_core::RequestState::Done, "Claude", "I wrote the board as a list."));
    assert_eq!(r.versions, made);
    assert_eq!(l.lock().unwrap().get(note).unwrap().text, clean);

    // Show Changes: the history has the version of the agent and the version before it. A
    // restore of the version before brings the screenshot back.
    let lc = laptop.clone();
    let (versions, before) = tokio::task::spawn_blocking(move || {
        let versions = lc.versions(note).unwrap();
        let agent = versions.iter().position(|v| v.seq == made[0]).unwrap();
        let before = lc.version(note, versions[agent + 1].seq).unwrap();
        (versions, before)
    })
    .await
    .unwrap();
    assert!(versions.iter().any(|v| v.agent && v.author == "Claude"), "{versions:?}");
    l.lock().unwrap().restore_note(&before).unwrap();
    sync(&laptop, &l).await;
    assert_eq!(l.lock().unwrap().get(note).unwrap().text, first);
    server.stop().await;
}

/// F042: a note that the server refuses for a full storage stays on the device, and the next
/// sync with room sends it. The report gives the use and the limit of the account.
#[tokio::test(flavor = "multi_thread")]
async fn a_note_waits_on_the_device_while_the_storage_is_full() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    account(&server, "alice");
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let (laptop, _) = sign_in(&server, "alice", "Laptop", step).await;
    let laptop = Arc::new(laptop);
    let l = Arc::new(Mutex::new(Store::open(dir.path().join("laptop.db")).unwrap()));

    l.lock().unwrap().create(Position::LastIn(ItemId::ROOT), "Plans").unwrap();
    let r = sync(&laptop, &l).await;
    assert_eq!((r.sent, r.full), (1, false));
    let usage = r.usage.expect("the server gives the storage");
    assert!(usage.used > 0 && usage.limit == 1 << 30 && !usage.near(), "{usage:?}");
    let c = laptop.clone();
    let usage = tokio::task::spawn_blocking(move || c.usage()).await.unwrap().unwrap();
    assert!(usage.used > 0 && usage.limit == 1 << 30, "{usage:?}");

    // The administrator sets the limit to the use: the next note waits, and the sync goes on.
    assert!(server.state.store.set_store_limit("alice", Some(usage.used)).unwrap());
    let note = l.lock().unwrap().create(Position::LastIn(ItemId::ROOT), "More plans").unwrap();
    let r = sync(&laptop, &l).await;
    assert_eq!((r.sent, r.full, r.waiting.len()), (0, true, 1), "{r:?}");
    assert!(r.waiting[0].contains("full"), "{r:?}");
    let full = r.usage.unwrap();
    assert_eq!(full.limit, usage.used);
    assert_eq!(full.room, 0);
    assert!(full.near());
    assert_eq!(server.state.store.note_owner(note).unwrap(), None);
    assert_eq!(l.lock().unwrap().get(note).unwrap().text, "More plans", "the note stays on the device");

    // Room again: the next sync sends the note.
    assert!(server.state.store.set_store_limit("alice", None).unwrap());
    let r = sync(&laptop, &l).await;
    assert_eq!((r.sent, r.full, r.waiting.len()), (1, false, 0), "{r:?}");
    assert!(server.state.store.note_owner(note).unwrap().is_some());
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_images_of_the_nyx24_inbox_come_only_on_request() {
    let dir = tempfile::tempdir().unwrap();
    let server = start(&dir.path().join("server")).await;
    account(&server, "alice");
    let step = totp::step(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
    let (laptop, _) = sign_in(&server, "alice", "Laptop", step).await;
    let (phone, _) = sign_in(&server, "alice", "Phone", step + 1).await;
    let (laptop, phone) = (Arc::new(laptop), Arc::new(phone));
    let open = |name: &str| Arc::new(Mutex::new(Store::open(dir.path().join(name)).unwrap()));
    let (l, p) = (open("laptop.db"), open("phone.db"));

    let png = [&[0x89, b'P', b'N', b'G'][..], &[3u8; 5000][..]].concat();
    let cover = [&[0x89, b'P', b'N', b'G'][..], &[4u8; 5000][..]].concat();
    let (inbox, capture, hash, cover_hash) = {
        let mut s = l.lock().unwrap();
        let a = s.put_attachment(&png).unwrap();
        let c = s.put_attachment(&cover).unwrap();
        let inbox = s.create(Position::LastIn(ItemId::ROOT), "nyx24 inbox\n#nyx24/inbox").unwrap();
        let capture = s.create(Position::LastIn(inbox), &format!("Ring\n![capture](att:{})", a.hash)).unwrap();
        s.create(Position::LastIn(ItemId::ROOT), &format!("Poster\n![Cover](att:{})", c.hash)).unwrap();
        (inbox, capture, a.hash, c.hash)
    };
    assert_eq!(sync(&laptop, &l).await.attachments_sent, 2);

    // The phone gets the text of the capture and the image of the other note, not the capture image.
    let r = sync(&phone, &p).await;
    assert_eq!((r.attachments_got, r.attachments_missing.len()), (1, 0), "{r:?}");
    {
        let phone = p.lock().unwrap();
        assert!(phone.get(capture).unwrap().text.contains(&hash));
        assert!(phone.attachment_path(&hash).is_none(), "the capture image stays on the server");
        assert!(phone.attachment_path(&cover_hash).is_some());
    }
    assert_eq!(chaoz_sync::proto::attachments_wanted(&p, &[inbox], false).unwrap(), vec![]);
    assert_eq!(chaoz_sync::proto::attachments_wanted(&p, &[inbox], true).unwrap(), vec![(inbox, hash.clone())]);
    // Sync Images: the user asks, and the image comes.
    let (pc, ps, h) = (phone.clone(), p.clone(), hash.clone());
    assert!(tokio::task::spawn_blocking(move || pc.fetch_attachment(&ps, inbox, &h)).await.unwrap().unwrap());
    assert_eq!(std::fs::read(p.lock().unwrap().attachment_path(&hash).unwrap()).unwrap(), png);
}
