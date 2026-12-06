//! The sign-in of a device: the authorization code flow with PKCE, with the code on a loopback
//! address (RFC 8252, ADR-028).

use crate::{Account, Error, Result, Tls, TokenAnswer, agent, origin, random_text};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// A sign-in that waits for the browser.
pub struct Login {
    /// The address of the consent page: open it in the browser.
    pub url: String,
    origin: String,
    issuer: String,
    token_endpoint: String,
    client_id: String,
    redirect: String,
    verifier: String,
    state: String,
    listener: TcpListener,
    tls: Tls,
}

#[derive(Deserialize)]
struct Metadata {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: String,
}

/// Registers this device as a client of the server and makes the address of the consent page.
/// `device` is the name of the device that the user sees in the list of connections.
pub fn begin_login(server: &str, device: &str, tls: &Tls) -> Result<Login> {
    let origin = origin(server)?;
    let http = agent(tls, Some(Duration::from_secs(30)))?;
    let mut res = http.get(format!("{origin}/.well-known/oauth-authorization-server")).call()?;
    if res.status().as_u16() != 200 {
        return Err(Error::Net(format!("{origin} is not a chaoz server (answer {})", res.status().as_u16())));
    }
    let meta: Metadata = res.body_mut().read_json()?;
    let body = serde_json::json!({
        "client_name": device,
        "redirect_uris": ["http://127.0.0.1/callback"],
        "token_endpoint_auth_method": "none",
    });
    let mut res = http.post(&meta.registration_endpoint).send_json(&body)?;
    if res.status().as_u16() != 201 {
        return Err(Error::Server { status: res.status().as_u16(), message: "the server refused the registration of the device".into() });
    }
    let client: serde_json::Value = res.body_mut().read_json()?;
    let client_id = client["client_id"].as_str().ok_or_else(|| Error::Net("no client_id".into()))?.to_string();

    let listener = TcpListener::bind("127.0.0.1:0")?;
    let redirect = format!("http://127.0.0.1:{}/callback", listener.local_addr()?.port());
    let verifier = random_text()?;
    let state = random_text()?;
    let challenge = data_encoding::BASE64URL_NOPAD.encode(&Sha256::digest(verifier.as_bytes()));
    let mut url = url::Url::parse(&meta.authorization_endpoint).map_err(|e| Error::Net(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("scope", "account")
        .append_pair("state", &state);
    Ok(Login {
        url: url.to_string(),
        origin,
        issuer: meta.issuer,
        token_endpoint: meta.token_endpoint,
        client_id,
        redirect,
        verifier,
        state,
        listener,
        tls: tls.clone(),
    })
}

const PAGE_OK: &str = "<!doctype html><title>chaoz</title><p>The device is signed in. You can close this window.</p>";
const PAGE_NO: &str = "<!doctype html><title>chaoz</title><p>The device is not signed in. Close this window and try again.</p>";

impl Login {
    /// Waits for the browser to come back with the code, and changes the code into tokens.
    pub fn finish(self, timeout: Duration) -> Result<Account> {
        let end = Instant::now() + timeout;
        self.listener.set_nonblocking(true)?;
        let params = loop {
            match self.listener.accept() {
                Ok((mut conn, _)) => {
                    conn.set_nonblocking(false)?;
                    conn.set_read_timeout(Some(Duration::from_secs(10)))?;
                    let mut line = String::new();
                    BufReader::new(&conn).read_line(&mut line)?;
                    let target = line.split_whitespace().nth(1).unwrap_or("");
                    let Some(query) = target.strip_prefix("/callback?") else {
                        let _ = conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        continue;
                    };
                    let params: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
                    let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
                    let good = get("state").as_deref() == Some(self.state.as_str()) && get("code").is_some();
                    let page = if good { PAGE_OK } else { PAGE_NO };
                    let _ = write!(conn, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
                    if get("state").as_deref() != Some(self.state.as_str()) {
                        continue;
                    }
                    break params;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() > end {
                        return Err(Error::SignIn("the browser did not come back in time".into()));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(e.into()),
            }
        };
        let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        if let Some(e) = get("error") {
            return Err(Error::SignIn(format!("the server or the user refused the sign-in: {e}")));
        }
        if get("iss").is_some_and(|iss| iss != self.issuer) {
            return Err(Error::SignIn("the answer comes from a different server".into()));
        }
        let code = get("code").ok_or_else(|| Error::SignIn("the answer has no code".into()))?;
        let http = agent(&self.tls, Some(Duration::from_secs(30)))?;
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", self.redirect.as_str()),
            ("client_id", self.client_id.as_str()),
            ("code_verifier", self.verifier.as_str()),
        ];
        let mut res = http.post(&self.token_endpoint).send_form(form)?;
        if res.status().as_u16() != 200 {
            return Err(Error::SignIn(format!("the server gave no token (answer {})", res.status().as_u16())));
        }
        let tokens: TokenAnswer = res.body_mut().read_json()?;
        let mut res = http.get(format!("{}/v1/account", self.origin)).header("authorization", format!("Bearer {}", tokens.access_token)).call()?;
        let me: serde_json::Value = res.body_mut().read_json()?;
        Ok(Account {
            server: self.origin,
            user: me["name"].as_str().unwrap_or_default().to_string(),
            client_id: self.client_id,
            refresh: tokens.refresh_token,
        })
    }
}
