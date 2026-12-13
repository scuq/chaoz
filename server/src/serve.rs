//! The listeners (ADR-027): TCP for HTTP/1.1 and HTTP/2, and UDP with the same port number for
//! HTTP/3. Both use TLS with the certificate of the server and give each request to the same
//! application.

use crate::app::{self, AppState, Peer};
use crate::config::Config;
use crate::keys::MasterKey;
use crate::store::Store;
use crate::{Error, Result, tls};
use axum::Router;
use axum::body::Body;
use bytes::{Buf, Bytes, BytesMut};
use http_body_util::BodyExt;
use hyper_util::rt::{TokioExecutor, TokioIo};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tower::ServiceExt;

/// A server that runs.
pub struct Running {
    /// The address of both listeners.
    pub addr: SocketAddr,
    /// The certificate, for a client or a proxy that must trust it.
    pub cert_pem: String,
    pub cert_path: PathBuf,
    pub fingerprint: String,
    pub self_signed: bool,
    /// The one-time password of the admin account, at the first start only (ADR-033).
    pub admin_password: Option<String>,
    pub state: AppState,
    stop: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
}

impl Running {
    /// Stops the listeners and waits for them.
    pub async fn stop(self) {
        let _ = self.stop.send(true);
        for t in self.tasks {
            let _ = t.await;
        }
        // The counts of the connection log that wait.
        let _ = self.state.store.flush_connections(crate::store::now_ms());
    }
}

/// Opens the store, loads or makes the certificate, and starts both listeners.
pub async fn start(config: Config, master: &MasterKey) -> Result<Running> {
    let store = Arc::new(Store::open(&config.data_dir, master)?);
    let admin_password = store.seed_admin()?;
    if admin_password.is_some() {
        store.audit("server", "", "admin_account_created", "")?;
    }
    let had_cert = config.cert_file.is_some() || tls::cert_path(&config.data_dir).exists();
    let identity = tls::load_or_create(&config, master)?;
    if !had_cert {
        store.audit("server", "", "certificate_created", &identity.fingerprint())?;
    }

    let tcp = tokio::net::TcpListener::bind(config.listen).await?;
    let addr = tcp.local_addr()?;
    let tcp_tls = Arc::new(tls::server_config(&identity, &[b"h2", b"http/1.1"], false)?);
    let quic_tls = tls::server_config(&identity, &[b"h3"], true)?;
    let quic_crypto = quinn::crypto::rustls::QuicServerConfig::try_from(quic_tls).map_err(|e| Error::Tls(e.to_string()))?;
    // The UDP listener has the port that the TCP listener got.
    let quic = quinn::Endpoint::server(quinn::ServerConfig::with_crypto(Arc::new(quic_crypto)), addr)?;

    let body_limit = config.limits.body_bytes;
    let stores = Arc::new(crate::sync::UserStores::new(&config.data_dir, master, config.limits.open_stores)?);
    let state = AppState::new(Arc::new(config), store, stores, addr.port())?;
    let router = app::router(state.clone());
    let (stop, stopped) = watch::channel(false);
    let tasks = vec![
        tokio::spawn(serve_tcp(tcp, tokio_rustls::TlsAcceptor::from(tcp_tls), router.clone(), stopped.clone())),
        tokio::spawn(prune_connections(state.clone(), stopped.clone())),
        tokio::spawn(serve_quic(quic, router, body_limit, stopped)),
    ];
    state.store.audit("server", "", "started", &addr.to_string())?;
    Ok(Running {
        addr,
        fingerprint: identity.fingerprint(),
        cert_pem: identity.cert_pem,
        cert_path: identity.cert_path,
        self_signed: identity.self_signed,
        admin_password,
        state,
        stop,
        tasks,
    })
}

/// Removes the old rows of the connection log at the start and then each hour (F063), and
/// writes the waiting counts each minute. Each hour, the files of agents that expired go (F101).
async fn prune_connections(state: crate::app::AppState, mut stopped: watch::Receiver<bool>) {
    let mut tick = 0u64;
    loop {
        let now = crate::store::now_ms();
        let result = if tick % 60 == 0 {
            state.store.prune_connections(i64::from(state.config.connection_log_days), now).map(|_| ())
        } else {
            state.store.flush_connections(now)
        };
        if let Err(e) = result {
            eprintln!("chaoz-server: the connection log: {e}");
        }
        if tick % 60 == 0 {
            let s = state.clone();
            match tokio::task::spawn_blocking(move || crate::attach::expire_files(&s, now as u64)).await {
                Ok(Err(e)) => eprintln!("chaoz-server: the files that expire: {e}"),
                Err(e) => eprintln!("chaoz-server: the files that expire: {e}"),
                Ok(Ok(_)) => {}
            }
        }
        tick += 1;
        tokio::select! {
            _ = stopped.changed() => return,
            _ = tokio::time::sleep(std::time::Duration::from_secs(60)) => {}
        }
    }
}

async fn serve_tcp(listener: tokio::net::TcpListener, acceptor: tokio_rustls::TlsAcceptor, router: Router, mut stopped: watch::Receiver<bool>) {
    loop {
        let (stream, peer) = tokio::select! {
            _ = stopped.changed() => return,
            accepted = listener.accept() => match accepted {
                Ok(a) => a,
                Err(_) => continue,
            },
        };
        let (acceptor, router) = (acceptor.clone(), router.clone());
        tokio::spawn(async move {
            let Ok(stream) = acceptor.accept(stream).await else { return };
            let service = hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
                req.extensions_mut().insert(Peer(peer));
                router.clone().oneshot(req.map(Body::new))
            });
            // With upgrades, for the WebSocket of the live channel.
            let _ = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                .serve_connection_with_upgrades(TokioIo::new(stream), service)
                .await;
        });
    }
}

async fn serve_quic(endpoint: quinn::Endpoint, router: Router, body_limit: usize, mut stopped: watch::Receiver<bool>) {
    loop {
        let incoming = tokio::select! {
            _ = stopped.changed() => break,
            incoming = endpoint.accept() => match incoming {
                Some(i) => i,
                None => break,
            },
        };
        let router = router.clone();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            let peer = conn.remote_address();
            let Ok(mut h3) = h3::server::Connection::new(h3_quinn::Connection::new(conn)).await else { return };
            while let Ok(Some(resolver)) = h3.accept().await {
                let router = router.clone();
                tokio::spawn(async move {
                    let _ = serve_h3_request(resolver, router, peer, body_limit).await;
                });
            }
        });
    }
    endpoint.close(0u32.into(), b"stop");
    endpoint.wait_idle().await;
}

type H3Resolver = h3::server::RequestResolver<h3_quinn::Connection, Bytes>;

/// One request of HTTP/3: reads the body, calls the application, and sends the answer as it
/// comes, so that a long answer such as the live channel works.
async fn serve_h3_request(
    resolver: H3Resolver,
    router: Router,
    peer: SocketAddr,
    body_limit: usize,
) -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (req, stream) = resolver.resolve_request().await?;
    let (mut send, mut recv) = stream.split();
    let mut body = BytesMut::new();
    while let Some(mut chunk) = recv.recv_data().await? {
        if body.len() + chunk.remaining() > body_limit {
            send.send_response(http::Response::builder().status(http::StatusCode::PAYLOAD_TOO_LARGE).body(())?).await?;
            send.finish().await?;
            return Ok(());
        }
        body.extend_from_slice(&chunk.copy_to_bytes(chunk.remaining()));
    }
    let (parts, ()) = req.into_parts();
    let mut req = http::Request::from_parts(parts, Body::from(body.freeze()));
    req.extensions_mut().insert(Peer(peer));
    let Ok(res) = router.oneshot(req).await;
    let (parts, mut body) = res.into_parts();
    send.send_response(http::Response::from_parts(parts, ())).await?;
    while let Some(frame) = body.frame().await {
        if let Ok(data) = frame?.into_data() {
            send.send_data(data).await?;
        }
    }
    send.finish().await?;
    Ok(())
}
