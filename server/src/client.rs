//! The web client for notes under /app (ADR-034). Its files are in the binary: build.rs takes
//! them from web/app/dist. The client keeps the notes on the device, so these routes give only
//! files and need no sign-in.

use crate::app::AppState;
use crate::web;
use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

/// One file of the client.
pub struct File {
    /// The path below /app/, for example `assets/index-CcBbazJm.js`.
    pub path: &'static str,
    pub bytes: &'static [u8],
    /// The same bytes with Brotli, if that is smaller.
    pub br: Option<&'static [u8]>,
}

include!(concat!(env!("OUT_DIR"), "/web_client.rs"));

/// The browser loads scripts, styles, fonts, and data only from this server. It can compile
/// WebAssembly and start workers of this server, and shows the client in no frame. A worker
/// takes its policy from the answer with its script, so each file has the policy.
pub const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self'; \
img-src 'self' blob: data:; font-src 'self'; connect-src 'self'; manifest-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// A file in assets/ has a hash of its content in its name and never changes.
const FOREVER: &str = "public, max-age=31536000, immutable";
/// The page, the service worker, the manifest, and the icons: the browser asks each time.
const ASK: &str = "no-cache";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/app", get(|| async { web::see_other("/app/") }))
        .route("/app/", get(|headers: HeaderMap| async move { file("index.html", &headers) }))
        .route("/app/{*path}", get(|Path(path): Path<String>, headers: HeaderMap| async move { file(&path, &headers) }))
}

fn kind(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn file(path: &str, headers: &HeaderMap) -> Response {
    if FILES.is_empty() {
        return web::message(StatusCode::SERVICE_UNAVAILABLE, "No web client", "This build of the server has no web client.");
    }
    let Some(f) = FILES.iter().find(|f| f.path == path) else {
        return web::message(StatusCode::NOT_FOUND, "Not found", "The web client has no file with this address.");
    };
    let accepts_br = headers
        .get(header::ACCEPT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|e| e.split(';').next().is_some_and(|n| n.trim() == "br")));
    let fixed = [
        (header::CONTENT_TYPE, kind(path)),
        (header::CACHE_CONTROL, if path.starts_with("assets/") { FOREVER } else { ASK }),
        (header::CONTENT_SECURITY_POLICY, POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "same-origin"),
        (header::VARY, "Accept-Encoding"),
    ];
    match f.br {
        Some(br) if accepts_br => (fixed, [(header::CONTENT_ENCODING, "br")], br).into_response(),
        _ => (fixed, f.bytes).into_response(),
    }
}
