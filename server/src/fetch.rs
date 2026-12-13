//! Gets an image from an address on the internet for `add_image` of an agent (F098).
//!
//! An agent chooses the address, so the server guards each request against a request into its
//! own network:
//! - only `https` on port 443, with no user name or password in the address;
//! - the name must resolve only to public addresses, and the connection goes to the address that
//!   was checked, so a second DNS answer cannot point it elsewhere;
//! - at most 3 redirects, and each one goes through the same checks;
//! - at most `MAX_BYTES` and 10 seconds for the whole fetch.
//!
//! The caller checks that the bytes are an image.

use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use hyper_util::rt::TokioIo;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use url::{Host, Url};

/// The largest image, in bytes.
pub const MAX_BYTES: usize = chaoz_mcp::MAX_ADD_IMAGE;
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 3;

/// True for an address on the public internet: not loopback, private, link-local, shared
/// (CGNAT), multicast, documentation, benchmark or reserved, and no IPv6 form of such an address.
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => public_v4(v),
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return public_v4(v4);
            }
            let s = v.segments();
            // Global unicast only (2000::/3), without documentation (2001:db8::/32), Teredo
            // (2001::/32) and 6to4 (2002::/16), which carry an IPv4 address in them.
            (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && (s[1] == 0x0db8 || s[1] == 0)) && s[0] != 0x2002
        }
    }
}

fn public_v4(v: Ipv4Addr) -> bool {
    let o = v.octets();
    !(v.is_private()
        || v.is_loopback()
        || v.is_link_local()
        || v.is_broadcast()
        || v.is_documentation()
        || v.is_unspecified()
        || v.is_multicast()
        || o[0] == 0
        || o[0] >= 240
        || (o[0] == 100 && (o[1] & 0xc0) == 64)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 198 && (o[1] & 0xfe) == 18))
}

/// The bytes at an https address, or the reason why not, for the agent.
pub async fn image(url: &str) -> Result<Vec<u8>, String> {
    tokio::time::timeout(TIMEOUT, follow(url)).await.map_err(|_| "the address did not answer in 10 seconds".to_string())?
}

enum Got {
    Body(Vec<u8>),
    Redirect(String),
}

async fn follow(start: &str) -> Result<Vec<u8>, String> {
    let mut url = Url::parse(start).map_err(|e| format!("not an address: {e}"))?;
    for _ in 0..=MAX_REDIRECTS {
        match get(&url).await? {
            Got::Body(b) => return Ok(b),
            Got::Redirect(next) => url = url.join(&next).map_err(|e| format!("a bad redirect: {e}"))?,
        }
    }
    Err(format!("more than {MAX_REDIRECTS} redirects"))
}

/// The checked address to connect to, and the name for TLS.
async fn target(url: &Url) -> Result<(SocketAddr, rustls::pki_types::ServerName<'static>), String> {
    if url.scheme() != "https" {
        return Err("only https addresses".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("no user name or password in the address".into());
    }
    if url.port_or_known_default() != Some(443) {
        return Err("only the port 443".into());
    }
    let (addrs, name): (Vec<IpAddr>, _) = match url.host() {
        Some(Host::Domain(d)) => {
            let addrs = tokio::net::lookup_host((d, 443)).await.map_err(|_| format!("the name {d} has no address"))?.map(|a| a.ip()).collect();
            let name = rustls::pki_types::ServerName::try_from(d.to_string()).map_err(|_| format!("a bad name: {d}"))?;
            (addrs, name)
        }
        Some(Host::Ipv4(ip)) => (vec![IpAddr::V4(ip)], rustls::pki_types::ServerName::IpAddress(IpAddr::V4(ip).into())),
        Some(Host::Ipv6(ip)) => (vec![IpAddr::V6(ip)], rustls::pki_types::ServerName::IpAddress(IpAddr::V6(ip).into())),
        None => return Err("the address has no host".into()),
    };
    // Every answer must be public: a name with one private answer is refused.
    if addrs.is_empty() || addrs.iter().any(|ip| !public(*ip)) {
        return Err("the address is not on the public internet".into());
    }
    Ok((SocketAddr::new(addrs[0], 443), name))
}

fn tls() -> Arc<rustls::ClientConfig> {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            // The ring provider, as in tls.rs: no C tool chain for the static binary.
            #[allow(deprecated)]
            let provider = rustls::crypto::ring::default_provider();
            let mut c = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
                .with_safe_default_protocol_versions()
                .expect("the default TLS versions")
                .with_root_certificates(roots)
                .with_no_client_auth();
            c.alpn_protocols = vec![b"http/1.1".to_vec()];
            Arc::new(c)
        })
        .clone()
}

async fn get(url: &Url) -> Result<Got, String> {
    let (addr, name) = target(url).await?;
    let tcp = tokio::net::TcpStream::connect(addr).await.map_err(|e| format!("no connection: {e}"))?;
    let stream = tokio_rustls::TlsConnector::from(tls()).connect(name, tcp).await.map_err(|e| format!("no TLS connection: {e}"))?;
    let (mut send, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.map_err(|e| e.to_string())?;
    tokio::spawn(async move {
        let _ = conn.await;
    });
    let path = &url[url::Position::BeforePath..url::Position::AfterQuery];
    let req = http::Request::get(path)
        .header(http::header::HOST, url.host_str().unwrap_or_default())
        .header(http::header::USER_AGENT, concat!("chaoz-server/", env!("CARGO_PKG_VERSION")))
        .header(http::header::ACCEPT, "image/*")
        .body(Empty::<Bytes>::new())
        .map_err(|e| e.to_string())?;
    let res = send.send_request(req).await.map_err(|e| format!("no answer: {e}"))?;
    let status = res.status();
    if status.is_redirection() {
        let to = res.headers().get(http::header::LOCATION).and_then(|v| v.to_str().ok()).ok_or("a redirect without an address")?;
        return Ok(Got::Redirect(to.to_string()));
    }
    if !status.is_success() {
        return Err(format!("the address answered {status}"));
    }
    let length = res.headers().get(http::header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if length.is_some_and(|n| n > MAX_BYTES as u64) {
        return Err(format!("the image has more than {MAX_BYTES} bytes"));
    }
    let mut body = res.into_body();
    let mut out = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|e| format!("the download failed: {e}"))?;
        if let Some(d) = frame.data_ref() {
            out.extend_from_slice(d);
            if out.len() > MAX_BYTES {
                return Err(format!("the image has more than {MAX_BYTES} bytes"));
            }
        }
    }
    Ok(Got::Body(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_pass() {
        for ip in [
            "127.0.0.1", "10.1.2.3", "172.16.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "255.255.255.255",
            "224.0.0.1", "192.0.2.1", "198.18.0.1", "240.0.0.1", "::1", "::", "fe80::1", "fc00::1", "fd12::1", "::ffff:127.0.0.1",
            "::ffff:10.0.0.1", "2001:db8::1", "2002:7f00:1::", "2001:0:4136::1", "64:ff9b::7f00:1", "ff02::1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "142.250.180.14", "2a00:1450:4001::200e", "::ffff:8.8.8.8"] {
            assert!(public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[tokio::test]
    async fn an_address_into_the_network_of_the_server_is_refused() {
        for url in [
            "http://example.com/a.png",
            "https://127.0.0.1/a.png",
            "https://localhost/a.png",
            "https://[::1]/a.png",
            "https://169.254.169.254/latest",
            "https://10.0.0.1/a.png",
            "https://example.com:8443/a.png",
            "https://user:pw@example.com/a.png",
            "file:///etc/passwd",
            "not an address",
        ] {
            assert!(image(url).await.is_err(), "{url}");
        }
    }

    /// A real download, by hand: `cargo test -p chaoz-server fetch -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn a_public_image_downloads() {
        let b = image("https://www.rust-lang.org/static/images/rust-logo-blk.svg").await.unwrap();
        assert!(!b.is_empty());
    }
}
