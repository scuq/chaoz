//! The HTTP application: the same routes for HTTP/1.1, HTTP/2, and HTTP/3.
//!
//! Each request gets the address of its client first. The address comes from the connection,
//! or from the forwarded headers if the connection comes from a trusted proxy (ADR-027). The
//! rate limit and the audit log use this address.

use crate::config::{Config, canonical};
use crate::store::Store;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use futures_util::stream::{self, Stream, StreamExt};
use serde_json::json;
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The address of the other end of the connection: the proxy, or a direct client.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub SocketAddr);

/// The address of the client that sent the request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClientAddr(pub IpAddr);

/// What each request can reach.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub store: Arc<Store>,
    /// The origin of the public address: the issuer of the tokens, and the origin of the pages.
    pub origin: String,
    /// The checks of the passkeys, for the host of the public address.
    pub webauthn: Arc<webauthn_rs::Webauthn>,
    /// The steps of registrations and sign-ins that wait for the user.
    pub pending: Arc<crate::web::Pending>,
    /// The stores of the notes of the users (ADR-031).
    pub stores: Arc<crate::sync::UserStores>,
    /// The changes that the live channel tells.
    pub hub: tokio::sync::broadcast::Sender<crate::sync::Changed>,
    /// The attachments that wait for more parts.
    pub uploads: Arc<crate::attach::Uploads>,
    limiter: Arc<Limiter>,
    /// The stricter limit of /admin (ADR-033).
    pub(crate) admin_limiter: Arc<Limiter>,
    /// The port of the HTTP/3 listener, for the Alt-Svc header.
    port: u16,
}

impl AppState {
    /// The public address must be an HTTPS address with a host: the browser gives passkeys
    /// and the session cookie only to such an origin.
    pub fn new(config: Arc<Config>, store: Arc<Store>, stores: Arc<crate::sync::UserStores>, port: u16) -> crate::Result<Self> {
        let bad = |text: String| crate::Error::Config(format!("public_url {:?}: {text}", config.public_url));
        let url = url::Url::parse(&config.public_url).map_err(|e| bad(e.to_string()))?;
        let Some(host) = url.host_str().filter(|_| url.scheme() == "https") else {
            return Err(bad("must be an HTTPS address".into()));
        };
        let webauthn = webauthn_rs::WebauthnBuilder::new(host, &url).and_then(|b| b.rp_name("chaoz").build()).map_err(|e| bad(e.to_string()))?;
        let limiter = Arc::new(Limiter::new(config.limits.requests_per_minute));
        let admin_limiter = Arc::new(Limiter::new(config.limits.admin_requests_per_minute));
        let origin = url.origin().ascii_serialization();
        Ok(Self { config, store, origin, webauthn: Arc::new(webauthn), pending: Arc::default(), stores, hub: crate::sync::hub(), uploads: Arc::default(), limiter, admin_limiter, port })
    }

    /// Who can make an account now: the choice of the administrator, else the configuration.
    pub fn registration(&self) -> crate::Result<crate::config::Registration> {
        Ok(self.store.registration()?.unwrap_or(self.config.registration))
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/v1/info", get(info))
        .route("/v1/live", get(live_socket))
        .route("/v1/live/events", get(live_events))
        .merge(crate::web::routes())
        .merge(crate::client::routes())
        .merge(crate::oauth::routes())
        .merge(crate::sync::routes())
        .merge(crate::attach::routes())
        .merge(crate::versions::routes())
        .merge(crate::pdf::routes())
        .merge(crate::share::routes())
        .merge(crate::mcp::routes())
        .merge(crate::admin::routes(state.clone()))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(state.config.limits.body_bytes))
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

/// Finds the client address, applies the rate limit, and adds the Alt-Svc header.
async fn guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let peer = req.extensions().get::<Peer>().map(|p| p.0.ip());
    let Some(peer) = peer else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "no connection address").into_response();
    };
    let client = client_addr(&state.config, peer, req.headers());
    req.extensions_mut().insert(ClientAddr(client));
    // The proxy and the container runtime ask for the health often.
    if req.uri().path() != "/healthz" {
        if let Verdict::Limited { first, retry_seconds } = state.limiter.check(client, Instant::now()) {
            if first {
                let _ = state.store.audit("server", &client.to_string(), "rate_limited", "");
            }
            let mut res = (StatusCode::TOO_MANY_REQUESTS, "too many requests").into_response();
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(retry_seconds));
            return res;
        }
    }
    let from_proxy = state.config.trusts(peer);
    // The check of a token logs the connection with this address (F063).
    let mut res = crate::connections::CLIENT.scope(client, next.run(req)).await;
    // Behind a proxy, the proxy gives HTTP/3 to the clients: the port of this server is not public.
    if !from_proxy {
        if let Ok(v) = HeaderValue::from_str(&format!("h3=\":{}\"; ma=86400", state.port)) {
            res.headers_mut().insert(header::ALT_SVC, v);
        }
    }
    res
}

/// The address of the client. A request from a trusted proxy carries it in the Forwarded header
/// (RFC 7239), or else in X-Forwarded-For: the last address that is not a trusted proxy. A
/// request from any other address is its own client, and its forwarded headers have no effect.
pub fn client_addr(config: &Config, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    let peer = canonical(peer);
    if !config.trusts(peer) {
        return peer;
    }
    let mut chain = forwarded_for(headers);
    if chain.is_empty() {
        chain = headers
            .get_all("x-forwarded-for")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .filter_map(parse_node)
            .collect();
    }
    chain.iter().rev().find(|a| !config.trusts(**a)).or(chain.first()).copied().unwrap_or(peer)
}

/// The `for` addresses of the Forwarded headers, in the order of the hops.
fn forwarded_for(headers: &HeaderMap) -> Vec<IpAddr> {
    headers
        .get_all(header::FORWARDED)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|hop| {
            hop.split(';').find_map(|pair| {
                let (k, v) = pair.split_once('=')?;
                k.trim().eq_ignore_ascii_case("for").then(|| parse_node(v)).flatten()
            })
        })
        .collect()
}

/// An address as a proxy writes it: `192.0.2.1`, `192.0.2.1:4711`, `"[2001:db8::1]:4711"`.
fn parse_node(text: &str) -> Option<IpAddr> {
    let t = text.trim().trim_matches('"');
    if let Ok(a) = t.parse::<IpAddr>() {
        return Some(canonical(a));
    }
    if let Ok(a) = t.parse::<SocketAddr>() {
        return Some(canonical(a.ip()));
    }
    t.strip_prefix('[')?.strip_suffix(']')?.parse::<IpAddr>().ok().map(canonical)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

/// What the server is, and how it sees this request: for clients, and for the test of a proxy.
async fn info(State(state): State<AppState>, Extension(client): Extension<ClientAddr>, req: Request) -> Json<serde_json::Value> {
    Json(json!({
        "name": "chaoz-server",
        "version": env!("CARGO_PKG_VERSION"),
        "public_url": state.config.public_url,
        "protocol": format!("{:?}", req.version()),
        "client": client.0.to_string(),
    }))
}

/// The connection of a request to the live channel. With no Authorization header the channel
/// gives only the heartbeat. A wrong token gets the answer 401.
fn live_bearer(state: &AppState, headers: &HeaderMap) -> Result<Option<crate::oauth::Bearer>, Response> {
    if !headers.contains_key(header::AUTHORIZATION) {
        return Ok(None);
    }
    let b = crate::oauth::bearer(state, headers)?;
    // The live channel of a device is one connect of the connection log.
    if let Some(addr) = crate::connections::client() {
        use crate::connections::{Kind, Seen};
        crate::connections::seen(state, Seen { user_id: &b.user.id, kind: Kind::Device, source: &b.grant.id, name: &b.grant.name, addr, how: "oauth", connect: true });
    }
    Ok(Some(b))
}

/// A change that this connection must hear: a change of its user from a different connection.
fn for_me(b: &crate::oauth::Bearer, c: &crate::sync::Changed) -> bool {
    c.user_id == b.user.id && c.grant_id != b.grant.id
}

/// The live channel as a WebSocket. It says hello and sends a ping at each heartbeat, so that a
/// proxy keeps the connection. With a token it tells which note of the user changed.
async fn live_socket(State(state): State<AppState>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let who = match live_bearer(&state, &headers) {
        Ok(who) => who,
        Err(res) => return res,
    };
    let beat = Duration::from_secs(state.config.live_heartbeat_seconds.max(1));
    let changes = state.hub.subscribe();
    ws.on_upgrade(move |socket| live(socket, beat, state, who, changes))
}

async fn live(
    mut socket: WebSocket,
    beat: Duration,
    state: AppState,
    who: Option<crate::oauth::Bearer>,
    mut changes: tokio::sync::broadcast::Receiver<crate::sync::Changed>,
) {
    use tokio::sync::broadcast::error::RecvError;
    if socket.send(Message::Text(json!({ "type": "hello" }).to_string().into())).await.is_err() {
        return;
    }
    let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + beat, beat);
    loop {
        tokio::select! {
            _ = ticks.tick() => {
                // A revoked connection and a locked account hear nothing more.
                if let Some(b) = &who && !state.store.grant_live(&b.grant.id).unwrap_or(false) {
                    return;
                }
                if socket.send(Message::Ping(Default::default())).await.is_err() { return; }
            }
            change = changes.recv(), if who.is_some() => {
                let text = match change {
                    Ok(c) if who.as_ref().is_some_and(|b| for_me(b, &c)) => c.message().to_string(),
                    Ok(_) => continue,
                    // The connection missed changes: the client asks for all changed notes.
                    Err(RecvError::Lagged(_)) => json!({ "type": "resync" }).to_string(),
                    Err(RecvError::Closed) => return,
                };
                if socket.send(Message::Text(text.into())).await.is_err() { return; }
            }
            msg = socket.recv() => match msg {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                Some(Ok(_)) => {}
            }
        }
    }
}

/// The live channel as server-sent events, for a client or a proxy with no WebSocket.
async fn live_events(State(state): State<AppState>, headers: HeaderMap) -> Response {
    use tokio::sync::broadcast::error::RecvError;
    let who = match live_bearer(&state, &headers) {
        Ok(who) => who,
        Err(res) => return res,
    };
    let beat = Duration::from_secs(state.config.live_heartbeat_seconds.max(1));
    let hello = stream::once(async { Ok::<_, Infallible>(Event::default().event("hello").data("{}")) });
    let changes: std::pin::Pin<Box<dyn Stream<Item = Result<Event, Infallible>> + Send>> = match who {
        None => Box::pin(stream::pending()),
        Some(b) => {
            let rx = state.hub.subscribe();
            Box::pin(stream::unfold((rx, b, state), |(mut rx, b, state)| async move {
                loop {
                    let event = match rx.recv().await {
                        Ok(c) if for_me(&b, &c) => Event::default().event("change").data(c.message().to_string()),
                        Ok(_) => continue,
                        Err(RecvError::Lagged(_)) => Event::default().event("change").data(json!({ "type": "resync" }).to_string()),
                        Err(RecvError::Closed) => return None,
                    };
                    if !state.store.grant_live(&b.grant.id).unwrap_or(false) {
                        return None;
                    }
                    return Some((Ok(event), (rx, b, state)));
                }
            }))
        }
    };
    Sse::new(hello.chain(changes)).keep_alive(KeepAlive::new().interval(beat).text("alive")).into_response()
}

/// The answer of the rate limit for one request.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Allowed,
    /// `first` is true for the first refused request of the minute.
    Limited { first: bool, retry_seconds: u64 },
}

/// A limit of requests for each client address in each minute.
pub struct Limiter {
    per_minute: u32,
    windows: Mutex<HashMap<IpAddr, Window>>,
}

struct Window {
    start: Instant,
    count: u32,
}

const MINUTE: Duration = Duration::from_secs(60);
/// More addresses than this in the table: the old ones go.
const MAX_WINDOWS: usize = 100_000;

impl Limiter {
    pub fn new(per_minute: u32) -> Self {
        Self { per_minute, windows: Mutex::new(HashMap::new()) }
    }

    pub fn check(&self, addr: IpAddr, now: Instant) -> Verdict {
        if self.per_minute == 0 {
            return Verdict::Allowed;
        }
        let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());
        if windows.len() > MAX_WINDOWS {
            windows.retain(|_, w| now.duration_since(w.start) < MINUTE);
        }
        let w = windows.entry(addr).or_insert(Window { start: now, count: 0 });
        if now.duration_since(w.start) >= MINUTE {
            *w = Window { start: now, count: 0 };
        }
        w.count = w.count.saturating_add(1);
        if w.count <= self.per_minute {
            return Verdict::Allowed;
        }
        let left = MINUTE.saturating_sub(now.duration_since(w.start));
        Verdict::Limited { first: w.count == self.per_minute + 1, retry_seconds: left.as_secs().max(1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.append(*k, HeaderValue::from_static(v));
        }
        h
    }

    #[test]
    fn the_client_address_comes_only_from_a_trusted_proxy() {
        let mut config = Config::default();
        let direct: IpAddr = "198.51.100.7".parse().unwrap();
        let proxy: IpAddr = "10.0.0.2".parse().unwrap();
        let fake = headers(&[("x-forwarded-for", "203.0.113.9"), ("forwarded", "for=203.0.113.9")]);
        assert_eq!(client_addr(&config, direct, &fake), direct, "no proxy is trusted: the headers have no effect");
        config.trusted_proxies = vec!["10.0.0.0/8".parse().unwrap()];
        assert_eq!(client_addr(&config, direct, &fake), direct, "not from the proxy: no effect");
        assert_eq!(client_addr(&config, proxy, &fake), "203.0.113.9".parse::<IpAddr>().unwrap());
        // The client wrote an address of its own first; the proxy added the true one after it.
        let chain = headers(&[("x-forwarded-for", "192.0.2.66, 203.0.113.9, 10.0.0.3")]);
        assert_eq!(client_addr(&config, proxy, &chain), "203.0.113.9".parse::<IpAddr>().unwrap());
        let rfc = headers(&[("forwarded", "for=192.0.2.66, for=\"[2001:db8::1]:4711\";proto=https")]);
        assert_eq!(client_addr(&config, proxy, &rfc), "2001:db8::1".parse::<IpAddr>().unwrap());
        assert_eq!(client_addr(&config, proxy, &HeaderMap::new()), proxy, "no header: the proxy itself");
    }

    #[test]
    fn the_limit_counts_each_address_for_one_minute() {
        let l = Limiter::new(2);
        let a: IpAddr = "192.0.2.1".parse().unwrap();
        let b: IpAddr = "192.0.2.2".parse().unwrap();
        let t = Instant::now();
        assert_eq!(l.check(a, t), Verdict::Allowed);
        assert_eq!(l.check(a, t), Verdict::Allowed);
        assert_eq!(l.check(a, t + Duration::from_secs(10)), Verdict::Limited { first: true, retry_seconds: 50 });
        assert_eq!(l.check(a, t + Duration::from_secs(20)), Verdict::Limited { first: false, retry_seconds: 40 });
        assert_eq!(l.check(b, t), Verdict::Allowed, "each address has its own count");
        assert_eq!(l.check(a, t + Duration::from_secs(61)), Verdict::Allowed, "a new minute");
        assert_eq!(Limiter::new(0).check(a, t), Verdict::Allowed, "0 is no limit");
    }
}
