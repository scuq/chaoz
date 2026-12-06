//! The tools over JSON-RPC on one scratch store, as `chaoz mcp` gives them.

use chaoz_core::{ItemId, Position, State, Store};
use chaoz_mcp::{Backend, LocalBackend, Rights, handle};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn rpc(b: &dyn Backend, id: u64, method: &str, params: Value) -> Value {
    handle(b, &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).unwrap()
}

fn tool(b: &dyn Backend, name: &str, args: Value) -> Value {
    let r = rpc(b, 9, "tools/call", json!({ "name": name, "arguments": args }));
    r["result"].clone()
}

fn setup() -> (tempfile::TempDir, Arc<Mutex<Store>>, ItemId, ItemId) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let note = s.create(Position::LastIn(ItemId::ROOT), "Trip #travel\n\nVienna in May").unwrap();
    let item = s.create(Position::LastIn(note), "book the train").unwrap();
    s.set_state(item, State::Open).unwrap();
    s.create(Position::LastIn(ItemId::ROOT), "Diary").unwrap();
    (dir, Arc::new(Mutex::new(s)), note, item)
}

#[test]
fn an_agent_initializes_lists_the_tools_and_reads_and_changes_a_note() {
    let (_dir, store, note, item) = setup();
    let b = LocalBackend::new(store.clone(), Rights { write: true, create: true });
    let init = rpc(&b, 1, "initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert!(handle(&b, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    let names: Vec<String> = rpc(&b, 2, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    assert!(names.contains(&"create_note".to_string()) && names.contains(&"check_item".to_string()));

    let hits = tool(&b, "search", json!({ "query": "train" }));
    assert_eq!(hits["structuredContent"]["hits"][0]["note"], note.to_string());
    let travel = tool(&b, "list_notes", json!({ "tag": "#travel" }));
    assert_eq!(travel["structuredContent"]["notes"].as_array().unwrap().len(), 1);
    let read = tool(&b, "read_note", json!({ "note": note.to_string() }));
    assert_eq!(read["structuredContent"]["items"][0]["state"], "open");
    assert_eq!(read["structuredContent"]["title"], "Trip #travel");

    let r = tool(&b, "check_item", json!({ "note": note.to_string(), "item": item.to_string(), "done": true }));
    assert_eq!(r["isError"], false, "{r}");
    let added = tool(&b, "add_item", json!({ "note": note.to_string(), "text": "pack", "task": true }));
    let pack = added["structuredContent"]["id"].as_str().unwrap().to_string();
    tool(&b, "move_item", json!({ "note": note.to_string(), "item": pack, "parent": item.to_string() }));
    tool(&b, "change_text", json!({ "note": note.to_string(), "text": "Trip #travel\n\nVienna in June" }));
    let created = tool(&b, "create_note", json!({ "text": "Packing list" }));
    assert_eq!(created["isError"], false);
    let s = store.lock().unwrap();
    assert_eq!(s.get(item).unwrap().state, State::Done);
    assert_eq!(s.get(note).unwrap().text, "Trip #travel\n\nVienna in June");
    assert_eq!(s.children(item).unwrap().len(), 1);
    drop(s);

    // An item of a different note is out of the note: the call fails and changes nothing.
    let diary = store.lock().unwrap().children(ItemId::ROOT).unwrap()[1];
    let r = tool(&b, "delete_item", json!({ "note": diary.to_string(), "item": item.to_string() }));
    assert_eq!(r["isError"], true);
    assert!(!store.lock().unwrap().in_trash(item).unwrap());
    assert!(rpc(&b, 3, "nope", json!({}))["error"]["code"] == -32601);
}

#[test]
fn a_read_only_connection_has_no_tool_that_writes() {
    let (_dir, store, note, item) = setup();
    let b = LocalBackend::new(store.clone(), Rights::default());
    let tools = rpc(&b, 1, "tools/list", json!({}))["result"]["tools"].clone();
    assert!(tools.as_array().unwrap().iter().all(|t| t["annotations"]["readOnlyHint"] == true));
    let r = rpc(&b, 2, "tools/call", json!({ "name": "delete_item", "arguments": { "note": note.to_string(), "item": item.to_string() } }));
    assert_eq!(r["error"]["code"], -32602);
    assert!(!store.lock().unwrap().in_trash(item).unwrap());
    assert_eq!(chaoz_mcp::base64(b"Man"), "TWFu");
    assert_eq!(chaoz_mcp::base64(b"Ma"), "TWE=");
}
