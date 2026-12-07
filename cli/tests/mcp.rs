//! F037: `chaoz mcp` as an agent tool starts it: a process on a scratch store file. Each tool over
//! stdio with JSON-RPC, the undo of the changes of the agent, and the HTTP form on 127.0.0.1.

use chaoz_core::{ItemId, Position, State, Store};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::str::FromStr;

struct Agent {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
}

impl Agent {
    fn start(store: &std::path::Path, args: &[&str]) -> Agent {
        let mut child = Command::new(env!("CARGO_BIN_EXE_chaoz"))
            .arg("--store")
            .arg(store)
            .arg("mcp")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let (stdin, stdout) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        Agent { child, stdin, stdout, next: 1 }
    }

    fn send(&mut self, msg: &Value) {
        writeln!(self.stdin, "{msg}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(v["id"], id, "{v}");
        v
    }

    /// A tool call that must work. Gives the structured content, or the content for an image.
    fn tool(&mut self, name: &str, args: Value) -> Value {
        let r = self.rpc("tools/call", json!({ "name": name, "arguments": args }));
        assert_eq!(r["result"]["isError"], false, "{name}: {r}");
        r["result"].get("structuredContent").cloned().unwrap_or_else(|| r["result"]["content"].clone())
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn each_tool_works_over_stdio_and_undo_takes_the_changes_of_the_agent_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let (note, task, other, hash, first) = {
        let mut s = Store::open(&path).unwrap();
        let shot = s.put_attachment(&[&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[5u8; 900][..]].concat()).unwrap();
        let first = format!("Trip #travel\n\n![map.png](att:{})", shot.hash);
        let note = s.create(Position::LastIn(ItemId::ROOT), &first).unwrap();
        let task = s.create(Position::LastIn(note), "book the train").unwrap();
        s.set_state(task, State::Open).unwrap();
        let other = s.create(Position::LastIn(note), "pack").unwrap();
        s.ask_help(note, "plan the trip", "alice").unwrap();
        (note, task, other, shot.hash, first)
    };
    let mut a = Agent::start(&path, &[]);
    let init = a.rpc("initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "claude-code", "title": "Claude Code", "version": "1" } }));
    assert_eq!(init["result"]["serverInfo"]["name"], "chaoz");
    // The version of the client core, which the crate of the tool shares (ADR-032).
    assert_eq!(init["result"]["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    a.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let tools = a.rpc("tools/list", json!({}));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 16, "{tools}");
    assert_eq!(a.rpc("ping", json!({}))["result"], json!({}));

    // The tools that read.
    let n = note.to_string();
    assert_eq!(a.tool("search", json!({ "query": "train" }))["hits"][0]["item"], task.to_string());
    assert_eq!(a.tool("list_notes", json!({ "tag": "travel" }))["notes"][0]["id"], n);
    let read = a.tool("read_note", json!({ "note": n }));
    assert_eq!((read["items"].as_array().unwrap().len(), read["request"]["state"].as_str()), (2, Some("open")));
    assert_eq!(a.tool("get_image", json!({ "note": n, "hash": hash }))[0]["mimeType"], "image/png");
    assert_eq!(a.tool("open_requests", json!({}))["requests"][0]["note"], n);

    // The tools that change, each one change set with a version of the agent.
    a.tool("take_request", json!({ "note": n }));
    a.tool("change_text", json!({ "note": n, "text": "Trip to Vienna #travel" }));
    let hotel = a.tool("add_item", json!({ "note": n, "text": "book a hotel", "task": true }))["id"].as_str().unwrap().to_string();
    a.tool("move_item", json!({ "note": n, "item": hotel, "after": task.to_string() }));
    a.tool("check_item", json!({ "note": n, "item": task.to_string(), "done": true }));
    a.tool("delete_item", json!({ "note": n, "item": other.to_string() }));
    let created = a.tool("create_note", json!({ "text": "Packing list" }))["id"].as_str().unwrap().to_string();
    let done = a.tool("finish_request", json!({ "note": n, "answer": "I planned the trip." }));
    assert_eq!(done["request"]["agent"], "Claude Code");
    assert_eq!(done["request"]["versions"].as_array().unwrap().len(), 5, "{done}");
    let versions = a.tool("list_versions", json!({ "note": n }))["versions"].clone();
    assert_eq!((versions[0]["author"].as_str(), versions[0]["agent"].as_bool()), (Some("Claude Code"), Some(true)));
    let bad = a.rpc("tools/call", json!({ "name": "read_note", "arguments": { "note": ItemId::new().to_string() } }));
    assert_eq!(bad["result"]["isError"], true);
    drop(a);

    // After a restart: each undo takes back one change of the agent, the newest first.
    let mut s = Store::open(&path).unwrap();
    assert!(ItemId::from_str(&created).is_ok_and(|c| s.get(c).is_ok()));
    assert_eq!(s.last_agent_change(note).unwrap().unwrap().author.name, "Claude Code");
    assert!(s.undo_agent_change(note).unwrap());
    assert!(s.subtree(note).unwrap().iter().any(|(id, ..)| *id == other), "the deleted item is back");
    for _ in 0..4 {
        assert!(s.undo_agent_change(note).unwrap());
    }
    assert_eq!(s.get(note).unwrap().text, first);
    let items: Vec<(ItemId, String, State)> = s.subtree(note).unwrap().into_iter().map(|(id, _, t, st)| (id, t, st)).collect();
    assert_eq!(items, vec![(task, "book the train".into(), State::Open), (other, "pack".into(), State::None)]);
    assert!(!s.undo_agent_change(note).unwrap(), "no change of the agent is left");
    assert!(s.last_agent_change(note).unwrap().is_none());
}

#[test]
fn an_edit_of_the_user_after_the_agent_stops_the_undo() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let note = Store::open(&path).unwrap().create(Position::LastIn(ItemId::ROOT), "Note").unwrap();
    let mut a = Agent::start(&path, &[]);
    a.tool("change_text", json!({ "note": note.to_string(), "text": "Note by the agent" }));
    // The app writes the same file while the agent runs.
    let mut app = Store::open(&path).unwrap();
    assert!(app.last_agent_change(note).unwrap().is_some());
    app.save_text(note, chaoz_core::TextChange::Replace("Note by the agent, and by me")).unwrap();
    assert!(app.last_agent_change(note).unwrap().is_none(), "the undo would remove the edit of the user");
    let read = a.tool("read_note", json!({ "note": note.to_string() }));
    assert_eq!(read["text"], "Note by the agent, and by me");
}

#[test]
fn a_read_only_agent_gets_no_tool_that_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    Store::open(&path).unwrap();
    let mut a = Agent::start(&path, &["--read-only"]);
    let tools = a.rpc("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(!names.contains(&"change_text") && !names.contains(&"create_note") && names.contains(&"read_note"), "{names:?}");
}

fn post(port: u16, host: &str, token: Option<&str>, extra: &str, body: &str) -> (u16, String) {
    let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let auth = token.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
    write!(c, "POST /mcp HTTP/1.1\r\nHost: {host}\r\n{auth}{extra}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut out = String::new();
    c.read_to_string(&mut out).unwrap();
    let status = out.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, out.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default())
}

#[test]
fn over_http_only_a_loopback_request_with_the_token_works() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    Store::open(&path).unwrap().create(Position::LastIn(ItemId::ROOT), "Note").unwrap();
    let mut a = Agent::start(&path, &["--http", "0"]);
    let mut line = String::new();
    a.stdout.read_line(&mut line).unwrap();
    let port: u16 = line.trim().strip_prefix("address: http://127.0.0.1:").unwrap().strip_suffix("/mcp").unwrap().parse().unwrap();
    line.clear();
    a.stdout.read_line(&mut line).unwrap();
    let token = line.trim().strip_prefix("token: ").unwrap().to_string();
    assert_eq!(token.len(), 64);

    let host = format!("127.0.0.1:{port}");
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_notes", "arguments": {} } }).to_string();
    let (status, body) = post(port, &host, Some(&token), "", &list);
    assert_eq!(status, 200, "{body}");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["result"]["structuredContent"]["notes"][0]["title"], "Note");
    assert_eq!(post(port, &host, None, "", &list).0, 401);
    assert_eq!(post(port, &host, Some("0"), "", &list).0, 401);
    assert_eq!(post(port, "evil.example", Some(&token), "", &list).0, 403, "a rebound DNS name");
    assert_eq!(post(port, &host, Some(&token), "Origin: https://evil.example\r\n", &list).0, 403);
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
    assert_eq!(post(port, &format!("localhost:{port}"), Some(&token), &format!("Origin: http://localhost:{port}\r\n"), &note).0, 202);
}
