//! F048: the web client under /app (ADR-034). The files come from web/app/dist at the build of
//! the server. With no dist the server has no web client, and the test checks only that answer.

use chaoz_server::client::{FILES, POLICY};
use chaoz_server::config::Config;
use chaoz_server::keys::MasterKey;
use chaoz_server::serve::{self, Running};
use std::time::Duration;

async fn start(dir: &std::path::Path, master: &MasterKey) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = Config {
        listen: format!("127.0.0.1:{port}").parse().unwrap(),
        data_dir: dir.to_path_buf(),
        public_url: format!("https://localhost:{port}"),
        ..Config::default()
    };
    serve::start(config, master).await.unwrap()
}

fn browser(server: &Running) -> reqwest::Client {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(server.cert_pem.as_bytes()).unwrap()])
        .resolve("localhost", server.addr)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}

fn header<'a>(r: &'a reqwest::Response, name: &str) -> &'a str {
    r.headers().get(name).map_or("", |v| v.to_str().unwrap())
}

#[tokio::test]
async fn the_server_serves_the_web_client() {
    let dir = tempfile::tempdir().unwrap();
    let master = MasterKey::generate().unwrap();
    let server = start(dir.path(), &master).await;
    let http = browser(&server);
    let url = |path: &str| format!("{}{path}", server.state.origin);

    let r = http.get(url("/app")).send().await.unwrap();
    assert_eq!(r.status(), 303);
    assert_eq!(header(&r, "location"), "/app/");

    let r = http.get(url("/app/")).send().await.unwrap();
    if FILES.is_empty() {
        // A build with no web/app/dist.
        assert_eq!(r.status(), 503);
        return;
    }
    assert_eq!(r.status(), 200);
    assert_eq!(header(&r, "content-type"), "text/html; charset=utf-8");
    assert_eq!(header(&r, "cache-control"), "no-cache");
    // The page has a value that allows the one style element of the editor, new in each answer.
    let policy = header(&r, "content-security-policy").to_string();
    let nonce = policy.split("'nonce-").nth(1).unwrap().split('\'').next().unwrap().to_string();
    assert_eq!(nonce.len(), 24);
    assert_eq!(policy.replace(&format!(" 'nonce-{nonce}'"), ""), POLICY);
    assert_eq!(header(&r, "x-content-type-options"), "nosniff");
    assert_eq!(header(&r, "x-frame-options"), "DENY");
    let page = r.text().await.unwrap();
    assert!(page.contains(&format!("<meta name=\"csp-nonce\" content=\"{nonce}\">")));
    let again = http.get(url("/app/")).send().await.unwrap();
    assert!(!header(&again, "content-security-policy").contains(&nonce));
    assert!(page.contains("/app/manifest.webmanifest"));

    // The page needs no script and no style in the page itself: the policy allows none.
    assert!(!page.contains("<style") && !page.contains("style=\""));
    for part in page.split("<script").skip(1) {
        assert!(part.split('>').next().unwrap().contains("src=\"/app/assets/"), "a script in the page: {part}");
    }

    // Each file of the build, with the policy, because a worker takes its policy from its script.
    let mut wasm = false;
    for f in FILES.iter().filter(|f| f.path != "index.html") {
        let r = http.get(url(&format!("/app/{}", f.path))).send().await.unwrap();
        assert_eq!(r.status(), 200, "{}", f.path);
        assert_eq!(header(&r, "content-security-policy"), POLICY, "{}", f.path);
        let forever = header(&r, "cache-control") == "public, max-age=31536000, immutable";
        assert_eq!(forever, f.path.starts_with("assets/"), "{}", f.path);
        if f.path.ends_with(".wasm") {
            wasm = true;
            assert_eq!(header(&r, "content-type"), "application/wasm");
        }
        assert_eq!(r.bytes().await.unwrap().as_ref(), f.bytes, "{}", f.path);
    }
    assert!(wasm, "the build has the core");
    for needed in ["sw.js", "manifest.webmanifest", "icon-192.png", "icon-512.png"] {
        assert!(FILES.iter().any(|f| f.path == needed), "{needed}");
    }

    // A browser that accepts Brotli gets the smaller copy.
    let f = FILES.iter().find(|f| f.path.ends_with(".wasm")).unwrap();
    let r = http.get(url(&format!("/app/{}", f.path))).header("accept-encoding", "gzip, br").send().await.unwrap();
    assert_eq!(header(&r, "content-encoding"), "br");
    assert_eq!(header(&r, "vary"), "Accept-Encoding");
    let small = r.bytes().await.unwrap();
    assert_eq!(small.as_ref(), f.br.unwrap());
    assert!(small.len() * 2 < f.bytes.len());

    let r = http.get(url("/app/assets/none.js")).send().await.unwrap();
    assert_eq!(r.status(), 404);
    let r = http.get(url("/app/../healthz")).send().await.unwrap();
    assert_ne!(header(&r, "content-security-policy"), POLICY);
}
