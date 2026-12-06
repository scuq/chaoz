//! `chaoz mcp` (F037): the tools of chaoz for an AI agent that runs on this computer, with no
//! server and no account (ADR-030).
//!
//! - Over stdio: one JSON-RPC message on each line of stdin, one answer on each line of stdout.
//!   The agent tool starts the command, as ADR-016 says.
//! - Over HTTP with `--http PORT`: POST /mcp on 127.0.0.1 only. Each request needs the token that
//!   the command prints. The Host and Origin headers must name the loopback address, so that a
//!   web page in a browser cannot send a request (DNS rebinding).

use chaoz_mcp::{Backend, LocalBackend, handle};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// The largest message, in bytes: a text of a note with room to spare.
const MAX_MESSAGE: usize = 4 * 1024 * 1024;
/// The largest request line and headers of an HTTP request, in bytes.
const MAX_HEAD: usize = 16 * 1024;

/// The answer to one line: a message, or an array of messages. None for notifications only.
fn answer(backend: &dyn Backend, line: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Array(msgs)) => {
            let out: Vec<Value> = msgs.iter().filter_map(|m| handle(backend, m)).collect();
            (!out.is_empty()).then_some(Value::Array(out))
        }
        Ok(msg) => handle(backend, &msg),
        Err(_) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "the message is not JSON" } })),
    }
}

/// Answers the messages of stdin until stdin closes.
pub fn stdio(backend: &LocalBackend) -> Res<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if line.len() > MAX_MESSAGE {
            writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32600, "message": "the message is too large" } }))?;
        } else if let Some(v) = answer(backend, &line) {
            writeln!(out, "{v}")?;
        }
        out.flush()?;
    }
    Ok(())
}

/// A random token of 32 bytes in hexadecimal.
fn token() -> Res<String> {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Compares in a time that does not depend on the first different byte.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Answers POST /mcp on 127.0.0.1:PORT until the process stops. Port 0 takes a free port.
pub fn http(backend: Arc<LocalBackend>, port: u16) -> Res<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let token = Arc::new(token()?);
    println!("address: http://127.0.0.1:{port}/mcp");
    println!("token: {token}");
    std::io::stdout().flush()?;
    for conn in listener.incoming() {
        let Ok(conn) = conn else { continue };
        let (backend, token) = (backend.clone(), token.clone());
        std::thread::spawn(move || {
            let _ = serve(conn, &*backend, &token, port);
        });
    }
    Ok(())
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Reads one request. Err with the status and the reason for a request that breaks a limit.
fn read_request(r: &mut BufReader<TcpStream>) -> Result<Request, (u16, &'static str)> {
    let mut head = Vec::new();
    loop {
        let n = r.by_ref().take((MAX_HEAD - head.len()) as u64 + 1).read_until(b'\n', &mut head).map_err(|_| (400, "no request"))?;
        if n == 0 {
            return Err((400, "no request"));
        }
        if head.len() > MAX_HEAD {
            return Err((431, "the headers are too large"));
        }
        if head.ends_with(b"\r\n\r\n") || head.ends_with(b"\n\n") {
            break;
        }
    }
    let text = std::str::from_utf8(&head).map_err(|_| (400, "the headers are not UTF-8"))?;
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let (method, path) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
    let headers: Vec<(String, String)> =
        lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    let mut req = Request { method, path, headers, body: Vec::new() };
    if req.header("transfer-encoding").is_some() {
        return Err((411, "send the body with Content-Length"));
    }
    let len: usize = req.header("content-length").map_or(Ok(0), str::parse).map_err(|_| (400, "the Content-Length is not a number"))?;
    if len > MAX_MESSAGE {
        return Err((413, "the message is too large"));
    }
    req.body = vec![0; len];
    r.read_exact(&mut req.body).map_err(|_| (400, "the body is short"))?;
    Ok(req)
}

fn respond(mut w: &TcpStream, status: u16, extra: &str, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Bad Request",
    };
    let kind = if body.starts_with('{') || body.starts_with('[') { "application/json" } else { "text/plain; charset=utf-8" };
    write!(w, "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}", body.len())?;
    w.flush()
}

/// The host part of a Host header or of an Origin is the loopback address with the port.
fn loopback(value: &str, port: u16) -> bool {
    let v = value.strip_prefix("http://").unwrap_or(value);
    [format!("127.0.0.1:{port}"), format!("localhost:{port}"), format!("[::1]:{port}")].iter().any(|h| v.eq_ignore_ascii_case(h))
}

/// Answers one request on a connection, then closes it.
fn serve(conn: TcpStream, backend: &dyn Backend, token: &str, port: u16) -> std::io::Result<()> {
    conn.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut r = BufReader::new(conn.try_clone()?);
    let req = match read_request(&mut r) {
        Ok(req) => req,
        Err((status, why)) => return respond(&conn, status, "", why),
    };
    if !req.header("host").is_some_and(|h| loopback(h, port)) || req.header("origin").is_some_and(|o| !loopback(o, port)) {
        return respond(&conn, 403, "", "the Host and the Origin must be the loopback address");
    }
    if req.path != "/mcp" {
        return respond(&conn, 404, "", "the address is /mcp");
    }
    let given = req.header("authorization").and_then(|a| a.strip_prefix("Bearer ").or(a.strip_prefix("bearer "))).unwrap_or_default();
    if !same(given.trim().as_bytes(), token.as_bytes()) {
        return respond(&conn, 401, "WWW-Authenticate: Bearer\r\n", "give the token that chaoz mcp printed");
    }
    if req.method != "POST" {
        return respond(&conn, 405, "Allow: POST\r\n", "");
    }
    let body = String::from_utf8_lossy(&req.body);
    match answer(backend, &body) {
        Some(v) => respond(&conn, 200, "", &v.to_string()),
        None => respond(&conn, 202, "", ""),
    }
}
