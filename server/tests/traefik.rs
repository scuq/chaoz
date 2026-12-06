//! F029: the server behind Traefik in a container. The test needs Docker, so it runs only on
//! request: `cargo test -p chaoz-server --test traefik -- --ignored`.
//!
//! Traefik has the public listener with a certificate of its own, which the test client does
//! not check. Traefik trusts only the certificate of the server (the file in `rootCAs`).

use chaoz_server::config::Config;
use chaoz_server::keys::MasterKey;
use chaoz_server::serve::{self, Running};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

type AnyResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const IMAGE: &str = "traefik:v3.6.25";

fn docker(args: &[&str]) -> AnyResult<String> {
    let out = Command::new("docker").args(args).output()?;
    if !out.status.success() {
        return Err(format!("docker {args:?}: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Removes the container at the end of the test, also after a failure.
struct Container(String);

impl Drop for Container {
    fn drop(&mut self) {
        let _ = Command::new("docker").args(["rm", "-f", &self.0]).output();
    }
}

/// The dynamic configuration of Traefik, as the deploy guide gives it: the host `good.test`
/// goes to the server with its certificate as the only root, and `bad.test` with a different
/// certificate as the root.
fn dynamic(port: u16) -> String {
    format!(
        r#"http:
  routers:
    good:
      rule: "Host(`good.test`)"
      entryPoints: [websecure]
      service: good
      tls: {{}}
    bad:
      rule: "Host(`bad.test`)"
      entryPoints: [websecure]
      service: bad
      tls: {{}}
  services:
    good:
      loadBalancer:
        serversTransport: good
        servers:
          - url: "https://host.docker.internal:{port}"
    bad:
      loadBalancer:
        serversTransport: bad
        servers:
          - url: "https://host.docker.internal:{port}"
  serversTransports:
    good:
      serverName: chaoz-server
      rootCAs:
        - /etc/traefik/chaoz-cert.pem
    bad:
      serverName: chaoz-server
      rootCAs:
        - /etc/traefik/other-cert.pem
"#
    )
}

async fn start_server(dir: &Path, master: &MasterKey, trusted: &[&str]) -> Running {
    let config = Config {
        listen: "0.0.0.0:0".parse().unwrap(),
        data_dir: dir.to_path_buf(),
        live_heartbeat_seconds: 1,
        trusted_proxies: trusted.iter().map(|t| t.parse::<std::net::IpAddr>().unwrap().into()).collect(),
        ..Config::default()
    };
    serve::start(config, master).await.unwrap()
}

fn start_traefik(work: &Path, server: &Running) -> AnyResult<(Container, u16)> {
    std::fs::write(work.join("dynamic.yml"), dynamic(server.addr.port()))?;
    std::fs::write(work.join("chaoz-cert.pem"), &server.cert_pem)?;
    let other = rcgen::generate_simple_self_signed(vec!["chaoz-server".to_string()])?;
    std::fs::write(work.join("other-cert.pem"), other.cert.pem())?;
    let mount = |file: &str| format!("{}:/etc/traefik/{file}:ro", work.join(file).display());
    let id = docker(&[
        "run", "-d", "--add-host=host.docker.internal:host-gateway", "-p", "127.0.0.1::443",
        "-v", &mount("dynamic.yml"), "-v", &mount("chaoz-cert.pem"), "-v", &mount("other-cert.pem"),
        IMAGE, "--entrypoints.websecure.address=:443", "--providers.file.filename=/etc/traefik/dynamic.yml",
    ])?;
    let container = Container(id);
    let port = docker(&["port", &container.0, "443/tcp"])?;
    let port: u16 = port.lines().next().unwrap_or("").rsplit(':').next().unwrap_or("").parse()?;
    Ok((container, port))
}

/// The client of the public side. It does not check the certificate of Traefik.
/// The names `good.test` and `bad.test` go to the port of Traefik on the loopback address.
fn client(port: u16) -> reqwest::Client {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    reqwest::Client::builder()
        .tls_danger_accept_invalid_certs(true)
        .resolve("good.test", addr)
        .resolve("bad.test", addr)
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap()
}

async fn info(port: u16, host: &str) -> AnyResult<reqwest::Response> {
    let url = format!("https://{host}:{port}/v1/info");
    // Traefik reads its configuration after the start: wait for the router.
    for _ in 0..50 {
        match client(port).get(&url).send().await {
            Ok(res) if res.status() != 404 => return Ok(res),
            _ => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
    Err("Traefik gave no route in 10 seconds".into())
}

/// A TLS verifier that accepts each certificate: for the public side of the test proxy only.
#[derive(Debug)]
struct NoCheck(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for NoCheck {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Docker"]
async fn a_request_a_websocket_and_a_long_answer_pass_traefik() -> AnyResult<()> {
    // Docker must be able to mount the directory: under the target directory of the build.
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("traefik-{}", std::process::id()));
    std::fs::create_dir_all(work.join("data"))?;
    let master = MasterKey::generate()?;

    // No proxy is trusted yet: the server shows the address of Traefik as the client.
    let server = start_server(&work.join("data"), &master, &[]).await;
    let (traefik, port) = start_traefik(&work, &server)?;
    let res = info(port, "good.test").await?;
    assert_eq!(res.status(), 200, "Traefik trusts the certificate of the server");
    let v: serde_json::Value = serde_json::from_slice(&res.bytes().await?)?;
    let proxy_addr = v["client"].as_str().unwrap().to_string();
    assert_eq!(v["name"], "chaoz-server");

    // A different certificate as the root: Traefik refuses the server.
    let bad = info(port, "bad.test").await?;
    assert!(bad.status().is_server_error(), "the proxy pins the certificate: {}", bad.status());

    // The server trusts the address of Traefik: the client address comes from its header.
    let listen = server.addr;
    server.stop().await;
    drop(traefik);
    let server = start_server(&work.join("data"), &master, &[&proxy_addr]).await;
    assert_ne!(server.addr, listen);
    let (_traefik, port) = start_traefik(&work, &server)?;
    let res = info(port, "good.test").await?;
    assert!(res.headers().get("alt-svc").is_none_or(|v| !v.to_str().unwrap_or("").contains(&server.addr.port().to_string())),
        "the port of the server does not show at the public side");
    let v: serde_json::Value = serde_json::from_slice(&res.bytes().await?)?;
    assert_ne!(v["client"], proxy_addr.as_str(), "the address that Traefik forwards, not Traefik");

    // The WebSocket of the live channel, through the proxy.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(NoCheck(provider)))
        .with_no_client_auth();
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
    let (mut ws, _) = tokio_tungstenite::client_async_tls_with_config(
        "wss://good.test/v1/live",
        tcp,
        None,
        Some(tokio_tungstenite::Connector::Rustls(Arc::new(tls))),
    )
    .await?;
    let hello = tokio::time::timeout(Duration::from_secs(5), ws.next()).await?.unwrap()?;
    assert_eq!(hello.into_text()?.as_str(), r#"{"type":"hello"}"#);
    let ping = tokio::time::timeout(Duration::from_secs(5), ws.next()).await?.unwrap()?;
    assert!(ping.is_ping(), "the heartbeat passes the proxy: {ping:?}");
    drop(ws);

    // A long answer: the events come one by one, with no buffer in the proxy.
    let mut res = client(port).get(format!("https://good.test:{port}/v1/live/events")).send().await?;
    assert_eq!(res.status(), 200);
    let mut text = String::new();
    let mut signs = 0;
    while signs < 3 {
        let chunk = tokio::time::timeout(Duration::from_secs(5), res.chunk()).await??.expect("the stream stays open");
        text.push_str(std::str::from_utf8(&chunk)?);
        signs = text.matches(": alive").count();
    }
    assert!(text.contains("event: hello"));
    drop(res);
    server.stop().await;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}
