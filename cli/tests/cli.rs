//! The tool as a script uses it: a process on a store file, with output for people and JSON.

use chaoz_core::{ItemId, Store};
use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::str::FromStr;

fn chaoz(store: &Path, args: &[&str], stdin: Option<&str>) -> (bool, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_chaoz"));
    c.arg("--store").arg(store).args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child = c.spawn().unwrap();
    if let Some(t) = stdin {
        child.stdin.take().unwrap().write_all(t.as_bytes()).unwrap();
    }
    let o = child.wait_with_output().unwrap();
    (o.status.success(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

fn json(store: &Path, args: &[&str]) -> Value {
    let mut a = vec!["--json"];
    a.extend_from_slice(args);
    let (ok, out, err) = chaoz(store, &a, None);
    assert!(ok, "{args:?}: {err}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?} gave no JSON: {e}: {out}"))
}

#[test]
fn each_command_works_for_people_and_gives_json_for_programs() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");

    let (ok, id, _) = chaoz(&db, &["add", "buy", "oat", "milk"], None);
    assert!(ok);
    let milk = id.trim().to_string();
    let trip = json(&db, &["add", "Trip to Graz"])["id"].as_str().unwrap().to_string();
    let (ok, task, _) = chaoz(&db, &["add", "--in", &trip, "--task"], Some("book hotel\n"));
    assert!(ok);

    let (_, out, _) = chaoz(&db, &["list"], None);
    assert_eq!(out, format!("{milk}  buy oat milk\n{trip}  Trip to Graz\n"));
    let (_, out, _) = chaoz(&db, &["list", &trip], None);
    assert_eq!(out, format!("{}  [ ] book hotel\n", task.trim()));
    let l = json(&db, &["list"]);
    assert_eq!(l[1]["children"], 1);
    assert_eq!(json(&db, &["list", &trip])[0]["state"], "open");
    assert_eq!(json(&db, &["list", "--recent", "1"]).as_array().unwrap().len(), 1);

    let (_, out, _) = chaoz(&db, &["show", &milk], None);
    assert_eq!(out, "buy oat milk\n");
    let v = json(&db, &["show", &milk]);
    assert_eq!(v["text"], "buy oat milk");
    assert_eq!(v["in_trash"], false);

    let (_, out, _) = chaoz(&db, &["search", "oat", "mi"], None);
    assert_eq!(out, format!("{milk}  buy oat milk\n"));
    let h = json(&db, &["search", "graz"]);
    assert_eq!(h[0]["id"], trip.as_str());
    assert_eq!(h[0]["position"], 8);

    let (_, out, _) = chaoz(&db, &["export", &trip], None);
    assert_eq!(out, "Trip to Graz\n\n- [ ] book hotel\n");
    let e = json(&db, &["export"]);
    assert_eq!(e.as_array().unwrap().len(), 2);
    let notes = dir.path().join("notes");
    let f = json(&db, &["export", "--dir", notes.to_str().unwrap()]);
    let path = f[1]["path"].as_str().unwrap();
    assert!(path.contains("trip-to-graz-"));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "Trip to Graz\n\n- [ ] book hotel\n");
}

#[test]
fn errors_go_to_stderr_with_a_failure_exit() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");
    let (ok, out, err) = chaoz(&db, &["show", "nonsense"], None);
    assert!(!ok);
    assert!(out.is_empty());
    assert!(err.contains("incorrect item id"));
    let (ok, _, err) = chaoz(&db, &["show", &ItemId::new().to_string()], None);
    assert!(!ok && err.contains("does not exist"));
}

#[test]
fn an_open_store_sees_a_change_of_the_tool_and_no_change_from_a_read() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");
    // The app has the store open while the tool runs.
    let app = Store::open(&db).unwrap();
    let v0 = app.data_version().unwrap();
    chaoz(&db, &["list"], None);
    chaoz(&db, &["search", "anything"], None);
    assert_eq!(app.data_version().unwrap(), v0, "a read of the tool must not look like a change");
    let (ok, id, _) = chaoz(&db, &["add", "from the tool"], None);
    assert!(ok);
    assert_ne!(app.data_version().unwrap(), v0);
    let id = ItemId::from_str(id.trim()).unwrap();
    assert_eq!(app.get(id).unwrap().text, "from the tool");
    assert_eq!(app.children(ItemId::ROOT).unwrap(), [id]);
}

/// F032: an image in a note stays after a restart, and the export writes it next to the Markdown file.
#[test]
fn the_export_writes_the_attachments_next_to_the_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");
    let png = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[7u8; 100][..]].concat();
    let (note, hash) = {
        let mut s = Store::open(&db).unwrap();
        let att = s.put_attachment(&png).unwrap();
        assert_eq!(att.mime, "image/png");
        let text = format!("Screenshot\n\n![shot.png](att:{})\n", att.hash);
        (s.create(chaoz_core::Position::LastIn(ItemId::ROOT), &text).unwrap(), att.hash)
    };
    // A restart: a new process opens the store.
    let s = Store::open(&db).unwrap();
    assert_eq!(std::fs::read(s.attachment_path(&hash).unwrap()).unwrap(), png);
    assert_eq!(s.attachments_of(note).unwrap(), vec![hash.clone()]);
    drop(s);
    let out = dir.path().join("out");
    let f = json(&db, &["export", "--dir", out.to_str().unwrap()]);
    let md = std::fs::read_to_string(f[0]["path"].as_str().unwrap()).unwrap();
    assert!(md.contains(&format!("![shot.png](attachments/{hash}.png)")), "{md}");
    assert_eq!(std::fs::read(out.join(format!("attachments/{hash}.png"))).unwrap(), png);
}

/// F033: a note that a different user shares read-only takes no change from the tool.
#[test]
fn a_read_only_note_takes_no_change_from_the_tool() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");
    let note = json(&db, &["add", "Team plan"])["id"].as_str().unwrap().to_string();
    {
        let mut s = Store::open(&db).unwrap();
        s.set_read_only(ItemId::from_str(&note).unwrap(), true).unwrap();
    }
    let (ok, _, err) = chaoz(&db, &["add", "--in", &note, "my item"], None);
    assert!(!ok, "the tool added an item to a read-only note");
    assert!(err.contains("read-only"), "{err}");
    assert!(json(&db, &["list", &note]).as_array().unwrap().is_empty());
}
