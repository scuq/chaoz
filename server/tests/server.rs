//! F029: the server base. Each test starts a server on a free port of the loopback address.

use bytes::Buf;
use chaoz_server::config::Config;
use chaoz_server::keys::MasterKey;
use chaoz_server::serve::{self, Running};
use chaoz_server::store::Store;
use chaoz_server::tls;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn config(dir: &Path) -> Config {
    Config { listen: "127.0.0.1:0".parse().unwrap(), data_dir: dir.to_path_buf(), live_heartbeat_seconds: 1, ..Config::default() }
}

async fn start(dir: &Path, change: impl FnOnce(&mut Config)) -> (Running, MasterKey) {
    let master = MasterKey::generate().unwrap();
    let mut c = config(dir);
    change(&mut c);
    (serve::start(c, &master).await.unwrap(), master)
}

fn url(server: &Running, path: &str) -> String {
    format!("https://localhost:{}{path}", server.addr.port())
}

/// reqwest takes the TLS provider of the process.
fn install_provider() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// A client that trusts only the certificate of the server.
fn client(server: &Running) -> reqwest::ClientBuilder {
    install_provider();
    reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .timeout(Duration::from_secs(10))
}

fn rustls_client(server: &Running, alpn: &[&[u8]]) -> rustls::ClientConfig {
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_pemfile_certs(&server.cert_pem) {
        roots.add(cert).unwrap();
    }
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    tls.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    tls
}

fn rustls_pemfile_certs(pem: &str) -> Vec<rustls::pki_types::CertificateDer<'static>> {
    use rustls::pki_types::pem::PemObject;
    rustls::pki_types::CertificateDer::pem_slice_iter(pem.as_bytes()).map(|c| c.unwrap()).collect()
}

/// GET over HTTP/3 with quinn and h3. Gives the status and the body.
async fn get_h3(server: &Running, path: &str) -> AnyResult<(http::StatusCode, Vec<u8>)> {
    let tls = rustls_client(server, &[b"h3"]);
    let quic = quinn::crypto::rustls::QuicClientConfig::try_from(tls)?;
    let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse()?)?;
    endpoint.set_default_client_config(quinn::ClientConfig::new(Arc::new(quic)));
    let conn = endpoint.connect(server.addr, "localhost")?.await?;
    let (mut driver, mut sender) = h3::client::new(h3_quinn::Connection::new(conn)).await?;
    let drive = tokio::spawn(async move { std::future::poll_fn(|cx| driver.poll_close(cx)).await });
    let mut stream = sender.send_request(http::Request::get(url(server, path)).body(())?).await?;
    stream.finish().await?;
    let res = stream.recv_response().await?;
    assert_eq!(res.version(), http::Version::HTTP_3);
    let mut body = Vec::new();
    while let Some(mut chunk) = stream.recv_data().await? {
        body.extend_from_slice(&chunk.copy_to_bytes(chunk.remaining()));
    }
    drop(sender);
    drive.abort();
    endpoint.close(0u32.into(), b"done");
    Ok((res.status(), body))
}

fn without_protocol(mut v: serde_json::Value) -> serde_json::Value {
    v.as_object_mut().unwrap().remove("protocol");
    v
}

#[tokio::test(flavor = "multi_thread")]
async fn the_three_http_versions_give_the_same_answer() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let (server, _) = start(dir.path(), |_| {}).await;

    let h1 = client(&server).http1_only().build()?.get(url(&server, "/v1/info")).send().await?;
    assert_eq!(h1.version(), reqwest::Version::HTTP_11);
    assert_eq!(h1.headers()["alt-svc"], format!("h3=\":{}\"; ma=86400", server.addr.port()), "a direct client learns of HTTP/3");
    let h1: serde_json::Value = serde_json::from_slice(&h1.bytes().await?)?;
    assert_eq!(h1["protocol"], "HTTP/1.1");
    assert_eq!(h1["client"], "127.0.0.1");
    assert_eq!(h1["name"], "chaoz-server");

    let h2 = client(&server).build()?.get(url(&server, "/v1/info")).send().await?;
    assert_eq!(h2.version(), reqwest::Version::HTTP_2, "ALPN selects HTTP/2");
    let h2: serde_json::Value = serde_json::from_slice(&h2.bytes().await?)?;
    assert_eq!(h2["protocol"], "HTTP/2.0");

    let (status, body) = get_h3(&server, "/v1/info").await?;
    assert_eq!(status, 200);
    let h3: serde_json::Value = serde_json::from_slice(&body)?;
    assert_eq!(h3["protocol"], "HTTP/3.0");

    assert_eq!(without_protocol(h1.clone()), without_protocol(h2));
    assert_eq!(without_protocol(h1), without_protocol(h3));

    let health = client(&server).build()?.get(url(&server, "/healthz")).send().await?;
    assert_eq!(health.text().await?, r#"{"status":"ok"}"#);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_does_not_trust_the_certificate_gets_no_answer() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let (server, _) = start(dir.path(), |_| {}).await;
    install_provider();
    let other = reqwest::Client::builder().resolve("localhost", server.addr).build()?;
    assert!(other.get(url(&server, "/healthz")).send().await.is_err(), "the certificate is self-signed");
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn forwarded_headers_count_only_from_a_trusted_proxy() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let (server, _) = start(dir.path(), |_| {}).await;
    let get = |server: &Running| {
        client(server)
            .build()
            .unwrap()
            .get(url(server, "/v1/info"))
            .header("x-forwarded-for", "203.0.113.9")
            .header("forwarded", "for=203.0.113.9")
            .send()
    };
    let v: serde_json::Value = serde_json::from_slice(&get(&server).await?.bytes().await?)?;
    assert_eq!(v["client"], "127.0.0.1", "no trusted proxy: the header has no effect");
    server.stop().await;

    let dir = tempfile::tempdir()?;
    let (server, _) = start(dir.path(), |c| c.trusted_proxies = vec!["127.0.0.1/32".parse().unwrap()]).await;
    let res = get(&server).await?;
    assert!(res.headers().get("alt-svc").is_none(), "behind a proxy the port of the server is not public");
    let v: serde_json::Value = serde_json::from_slice(&res.bytes().await?)?;
    assert_eq!(v["client"], "203.0.113.9", "the proxy is trusted");
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_live_channel_says_hello_and_stays_open() -> AnyResult<()> {
    use futures_util::StreamExt;
    let dir = tempfile::tempdir()?;
    let (server, _) = start(dir.path(), |_| {}).await;

    // WebSocket: hello, then a ping at the heartbeat.
    let tcp = tokio::net::TcpStream::connect(server.addr).await?;
    let connector = tokio_tungstenite::Connector::Rustls(Arc::new(rustls_client(&server, &[b"http/1.1"])));
    let (mut ws, _) = tokio_tungstenite::client_async_tls_with_config(
        format!("wss://localhost:{}/v1/live", server.addr.port()),
        tcp,
        None,
        Some(connector),
    )
    .await?;
    let hello = tokio::time::timeout(Duration::from_secs(5), ws.next()).await?.unwrap()?;
    assert_eq!(hello.into_text()?.as_str(), r#"{"type":"hello"}"#);
    let ping = tokio::time::timeout(Duration::from_secs(5), ws.next()).await?.unwrap()?;
    assert!(ping.is_ping(), "{ping:?}");
    drop(ws);

    // Server-sent events: hello, then a sign of life. The answer has no end.
    let mut res = client(&server).build()?.get(url(&server, "/v1/live/events")).send().await?;
    assert_eq!(res.headers()["content-type"], "text/event-stream");
    let mut text = String::new();
    while !(text.contains("event: hello") && text.contains(": alive")) {
        let chunk = tokio::time::timeout(Duration::from_secs(5), res.chunk()).await??.expect("the stream stays open");
        text.push_str(std::str::from_utf8(&chunk)?);
    }
    drop(res);
    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rate_limit_refuses_and_writes_the_audit_log() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let (server, _) = start(dir.path(), |c| c.limits.requests_per_minute = 3).await;
    let http = client(&server).build()?;
    for _ in 0..3 {
        assert_eq!(http.get(url(&server, "/v1/info")).send().await?.status(), 200);
    }
    for _ in 0..2 {
        let res = http.get(url(&server, "/v1/info")).send().await?;
        assert_eq!(res.status(), 429);
        assert!(res.headers()["retry-after"].to_str()?.parse::<u64>()? <= 60);
    }
    assert_eq!(http.get(url(&server, "/healthz")).send().await?.status(), 200, "the health check has no limit");
    let log = server.state.store.audit_log(10)?;
    let limited: Vec<_> = log.iter().filter(|e| e.action == "rate_limited").collect();
    assert_eq!(limited.len(), 1, "one entry for each address in a minute");
    assert_eq!(limited[0].addr, "127.0.0.1");
    assert!(log.iter().any(|e| e.action == "started"));
    assert!(log.iter().any(|e| e.action == "certificate_created"));
    server.stop().await;
    Ok(())
}

/// All files of a directory, with their bytes.
fn files(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            let bytes = std::fs::read(&path).unwrap();
            out.push((path, bytes));
        }
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_data_directory_shows_no_text_and_opens_only_with_the_key() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let (server, master) = start(dir.path(), |_| {}).await;
    let marker = "Zeppelin-Marker-7731";
    let blob = server.state.store.put_blob(format!("an attachment with {marker}").as_bytes())?;
    server.state.store.audit("alice", "192.0.2.1", "test", marker)?;
    assert_eq!(server.state.store.get_blob(&blob)?.unwrap(), format!("an attachment with {marker}").as_bytes());
    assert_eq!(server.state.store.get_blob("no-such-id")?, None);
    server.stop().await;

    let all = files(dir.path());
    assert!(all.iter().any(|(p, _)| p.ends_with("server.db")));
    assert!(all.iter().any(|(p, _)| p.ends_with("tls/key.sealed")));
    for (path, bytes) in &all {
        assert!(!contains(bytes, marker.as_bytes()), "{} shows the text", path.display());
        assert!(!bytes.starts_with(b"SQLite format 3"), "{} is a plain database", path.display());
        assert!(!contains(bytes, b"PRIVATE KEY"), "{} shows a key", path.display());
        if !path.ends_with("tls/cert.pem") {
            assert!(!contains(bytes, b"rate_limited") && !contains(bytes, b"alice"), "{} shows the audit log", path.display());
        }
    }

    let wrong = MasterKey::generate()?;
    assert!(Store::open(dir.path(), &wrong).is_err(), "a wrong key opens nothing");
    assert!(tls::load_or_create(&config(dir.path()), &wrong).is_err());
    let store = Store::open(dir.path(), &master)?;
    assert_eq!(store.get_blob(&blob)?.unwrap(), format!("an attachment with {marker}").as_bytes());
    assert!(store.delete_blob(&blob)?);
    assert_eq!(store.get_blob(&blob)?, None);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_certificate_stays_until_the_operator_makes_a_new_one() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let master = MasterKey::generate()?;
    let first = serve::start(config(dir.path()), &master).await?;
    let (fingerprint, pem) = (first.fingerprint.clone(), first.cert_pem.clone());
    assert!(first.self_signed);
    assert_eq!(std::fs::read_to_string(&first.cert_path)?, pem, "the certificate file for the proxy");
    assert_eq!(fingerprint.len(), 32 * 3 - 1);
    first.stop().await;

    let second = serve::start(config(dir.path()), &master).await?;
    assert_eq!(second.fingerprint, fingerprint, "a restart keeps the certificate");
    second.stop().await;

    // The lifetime is SELF_SIGNED_DAYS (10 years): the end date is in the certificate as a time of the form YYMMDDHHMMSSZ.
    // Leap days can put the end in the year before now + 10, so the year comes from the same number of days.
    let der = rustls_pemfile_certs(&pem).remove(0);
    let year = (time::OffsetDateTime::now_utc() + time::Duration::days(chaoz_server::tls::SELF_SIGNED_DAYS)).year();
    let short = format!("{:02}", year % 100);
    assert!(
        der.windows(13).any(|w| w.starts_with(short.as_bytes()) && w[12] == b'Z' && w[..12].iter().all(u8::is_ascii_digit)),
        "no end date in the year {year}"
    );

    tls::create(&config(dir.path()), &master)?;
    let third = serve::start(config(dir.path()), &master).await?;
    assert_ne!(third.fingerprint, fingerprint, "a new certificate");
    third.stop().await;

    // A certificate from files replaces the self-signed one.
    let files = tempfile::tempdir()?;
    let key = rcgen::KeyPair::generate()?;
    let cert = rcgen::CertificateParams::new(vec!["localhost".to_string()])?.self_signed(&key)?;
    std::fs::write(files.path().join("cert.pem"), cert.pem())?;
    std::fs::write(files.path().join("key.pem"), key.serialize_pem())?;
    let mut c = config(dir.path());
    c.cert_file = Some(files.path().join("cert.pem"));
    c.key_file = Some(files.path().join("key.pem"));
    let fourth = serve::start(c, &master).await?;
    assert!(!fourth.self_signed);
    assert_eq!(fourth.cert_pem, cert.pem());
    assert_eq!(client(&fourth).build()?.get(url(&fourth, "/healthz")).send().await?.status(), 200);
    fourth.stop().await;
    Ok(())
}

#[test]
fn a_new_master_key_and_a_backup() -> AnyResult<()> {
    let dir = tempfile::tempdir()?;
    let (old, new) = (MasterKey::generate()?, MasterKey::generate()?);
    let c = config(dir.path());
    tls::create(&c, &old)?;
    let store = Store::open(dir.path(), &old)?;
    let blob = store.put_blob(b"kept")?;
    store.audit("server", "", "before", "")?;

    tls::reseal(dir.path(), &old, &new)?;
    store.rekey(&new)?;
    store.audit("server", "", "after", "")?;
    drop(store);
    assert!(Store::open(dir.path(), &old).is_err(), "the old key opens nothing");
    assert!(tls::load_or_create(&c, &old).is_err());
    tls::load_or_create(&c, &new)?;
    let store = Store::open(dir.path(), &new)?;
    assert_eq!(store.get_blob(&blob)?.unwrap(), b"kept");
    assert_eq!(store.audit_log(10)?.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), ["after", "before"]);

    let backup = tempfile::tempdir()?;
    let target = backup.path().join("copy");
    store.backup(&target)?;
    assert!(store.backup(&target).is_err(), "a backup never writes over a backup");
    assert!(!std::fs::read(target.join("server.db"))?.starts_with(b"SQLite format 3"), "the backup is encrypted");
    let copy = Store::open(&target, &new)?;
    assert_eq!(copy.get_blob(&blob)?.unwrap(), b"kept");
    assert_eq!(copy.audit_log(10)?.len(), 2);
    Ok(())
}
