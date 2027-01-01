mod common;
use chaoz_core::{Flag, ItemId, NoteFilter::*, Position::*, Source, Stamp, State, Store, TextChange};
use common::Dev;

/// F024: the filters of the sidebar, the tag list, and the pin and archive fields.
#[test]
fn filters_give_the_notes_of_the_sidebar() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let a = s.create(LastIn(ItemId::ROOT), "A #work/chaoz").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let b = s.create(LastIn(ItemId::ROOT), "B #Work\n- [ ] call").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let c = s.create(LastIn(ItemId::ROOT), "C plain").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    // A tag and a task in an item of an outline count for its note.
    let e = s.create(LastIn(ItemId::ROOT), "E outline").unwrap();
    let child = s.create(LastIn(e), "item #idea").unwrap();
    let task = s.create(LastIn(e), "task item").unwrap();
    s.set_state(task, State::Open).unwrap();

    assert_eq!(s.notes(&All, 10).unwrap(), [e, c, b, a]);
    assert_eq!(s.notes(&Tag("work".into()), 10).unwrap(), [b, a]);
    assert_eq!(s.notes(&Tag("work/chaoz".into()), 10).unwrap(), [a]);
    assert_eq!(s.notes(&Tag("wor".into()), 10).unwrap(), []);
    assert_eq!(s.notes(&Tag("idea".into()), 10).unwrap(), [e]);
    assert_eq!(s.notes(&Untagged, 10).unwrap(), [c]);
    assert_eq!(s.notes(&Todo, 10).unwrap(), [e, b]);
    assert_eq!(s.notes(&ChangedSince(1_000_015), 10).unwrap(), [e, c]);
    assert_eq!(s.tags().unwrap(), [("idea".to_string(), 1), ("Work".to_string(), 1), ("work/chaoz".to_string(), 1)]);

    // A save changes the derived tags and tasks.
    s.save_text(b, TextChange::Replace("B no tag\n- [x] call")).unwrap();
    assert_eq!(s.notes(&Tag("work".into()), 10).unwrap(), [a]);
    assert_eq!(s.notes(&Todo, 10).unwrap(), [e]);
    s.set_state(task, State::Done).unwrap();
    assert!(s.notes(&Todo, 10).unwrap().is_empty());
    s.save_text(child, TextChange::Replace("item")).unwrap();
    assert!(s.notes(&Tag("idea".into()), 10).unwrap().is_empty());

    // Pinned notes come first; archived notes show only in the archive.
    s.set_flag(c, Flag::Pinned, true).unwrap();
    assert_eq!(s.notes(&All, 10).unwrap()[0], c);
    assert_eq!(s.notes(&Pinned, 10).unwrap(), [c]);
    s.set_flag(a, Flag::Archived, true).unwrap();
    assert!(!s.notes(&All, 10).unwrap().contains(&a));
    assert!(s.notes(&Tag("work".into()), 10).unwrap().is_empty());
    assert_eq!(s.notes(&Archived, 10).unwrap(), [a]);
    assert!(s.tags().unwrap().is_empty());

    // The trash.
    s.delete(e).unwrap();
    assert_eq!(s.notes(&Trash, 10).unwrap(), [e]);
    assert!(!s.notes(&All, 10).unwrap().contains(&e));
}

/// F061: notes with the same changed time keep one order, the newest id first: notes of one
/// sync import can get the same millisecond on a device.
#[test]
fn notes_of_the_same_time_keep_their_order() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let ids: Vec<ItemId> = (0..5).map(|i| s.create(LastIn(ItemId::ROOT), &format!("note {i}")).unwrap()).collect();
    let mut newest_first = ids.clone();
    newest_first.reverse();
    assert_eq!(s.notes(&All, 10).unwrap(), newest_first);
}

#[test]
fn a_flag_merges_by_its_stamp() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let n = s.create(LastIn(ItemId::ROOT), "n").unwrap();
    s.set_flag(n, Flag::Pinned, true).unwrap();
    let (on, stamp) = s.flag(n, Flag::Pinned).unwrap();
    assert!(on);
    assert!(!s.merge_flag(n, Flag::Pinned, false, Stamp { ts: stamp.ts - 1, dev: 9 }).unwrap());
    assert!(s.flag(n, Flag::Pinned).unwrap().0);
    assert!(s.merge_flag(n, Flag::Pinned, false, Stamp { ts: stamp.ts + 1, dev: 9 }).unwrap());
    assert!(!s.flag(n, Flag::Pinned).unwrap().0);
    assert!(!s.flag(n, Flag::Archived).unwrap().0);
}

#[test]
fn an_old_store_gets_its_tags_at_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let mut s = Store::open(&path).unwrap();
    let n = s.create(LastIn(ItemId::ROOT), "old #tag\n- [ ] open").unwrap();
    drop(s);
    // As a store from before F024: no derived rows, no mark.
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch("DELETE FROM tags; DELETE FROM open_tasks; DELETE FROM meta WHERE key='derived';").unwrap();
    drop(c);
    let s = Store::open(&path).unwrap();
    assert_eq!(s.notes(&Tag("tag".into()), 10).unwrap(), [n]);
    assert_eq!(s.notes(&Todo, 10).unwrap(), [n]);
}

/// F105: a task that starts with @ai is in AI Todo and not in Todo, in a text and as an item of
/// an outline (ADR-047).
#[test]
fn ai_todos_are_apart_from_the_todos_of_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let mine = s.create(LastIn(ItemId::ROOT), "Mine\n- [ ] call Anna").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let agent = s.create(LastIn(ItemId::ROOT), "Agent\n- [ ] @ai rebuild the image").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let both = s.create(LastIn(ItemId::ROOT), "Both\n- [ ] @ai test\n- [ ] review").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let outline = s.create(LastIn(ItemId::ROOT), "Outline").unwrap();
    let item = s.create(LastIn(outline), "@ai deploy").unwrap();
    s.set_state(item, State::Open).unwrap();
    assert_eq!(s.notes(&Todo, 10).unwrap(), [both, mine]);
    assert_eq!(s.notes(&AiTodo, 10).unwrap(), [outline, both, agent]);
    // The user takes the item: without @ai it is a todo of the user.
    s.save_text(item, TextChange::Replace("deploy")).unwrap();
    assert_eq!(s.notes(&Todo, 10).unwrap(), [outline, both, mine]);
    assert_eq!(s.notes(&AiTodo, 10).unwrap(), [both, agent]);
    s.save_text(agent, TextChange::Replace("Agent\n- [x] @ai rebuild the image")).unwrap();
    assert_eq!(s.notes(&AiTodo, 10).unwrap(), [both]);
}

/// F106: the reminders of open tasks, in a text and on an outline item; a done task, a task in
/// the trash, and a plain item with a date have none (ADR-047).
#[test]
fn open_tasks_give_their_reminders() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let text = s.create(LastIn(ItemId::ROOT), "Calls\n- [ ] call Anna @2026-12-22 14:30\n- [x] old @2026-12-01").unwrap();
    let outline = s.create(LastIn(ItemId::ROOT), "Plan").unwrap();
    let item = s.create(LastIn(outline), "deploy @2026-12-21").unwrap();
    s.set_state(item, State::Open).unwrap();
    s.create(LastIn(outline), "party @2026-12-31").unwrap();
    let at = |s: &Store| s.reminders().unwrap().into_iter().map(|r| (r.note, r.item, r.at, r.text)).collect::<Vec<_>>();
    assert_eq!(
        at(&s),
        [
            (outline, item, "2026-12-21 09:00".to_string(), "deploy".to_string()),
            (text, text, "2026-12-22 14:30".to_string(), "call Anna".to_string()),
        ]
    );
    s.set_state(item, State::Done).unwrap();
    s.save_text(text, TextChange::Replace("Calls\n- [ ] call Anna @2026-12-23 08:00")).unwrap();
    assert_eq!(at(&s), [(text, text, "2026-12-23 08:00".to_string(), "call Anna".to_string())]);
    s.delete(text).unwrap();
    assert!(at(&s).is_empty());
}

/// F105: a store from before ADR-047 gets the column kind of open_tasks and its AI todos at open.
#[test]
fn a_store_from_before_ai_todos_gets_them_at_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let mut s = Store::open(&path).unwrap();
    let n = s.create(LastIn(ItemId::ROOT), "Agent\n- [ ] @ai build").unwrap();
    drop(s);
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch(
        "DROP TABLE open_tasks; CREATE TABLE open_tasks(item INTEGER PRIMARY KEY) WITHOUT ROWID;
         UPDATE meta SET value=2 WHERE key='derived';",
    )
    .unwrap();
    drop(c);
    let s = Store::open(&path).unwrap();
    assert_eq!(s.notes(&AiTodo, 10).unwrap(), [n]);
    assert!(s.notes(&Todo, 10).unwrap().is_empty());
}

/// F104: a store with tags of the old rules (meta 'derived' = 1) derives them again at open, so
/// a colour code such as #E05252 is no longer a tag (ADR-046).
#[test]
fn a_store_with_old_tag_rules_drops_colour_tags_at_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let mut s = Store::open(&path).unwrap();
    let n = s.create(LastIn(ItemId::ROOT), "Logo #design\nCrimson #E05252").unwrap();
    drop(s);
    let c = rusqlite::Connection::open(&path).unwrap();
    let item: i64 = c.query_row("SELECT item FROM tags LIMIT 1", [], |r| r.get(0)).unwrap();
    c.execute("INSERT INTO tags(tag, item) VALUES('E05252', ?1)", [item]).unwrap();
    c.execute_batch("UPDATE meta SET value=1 WHERE key='derived';").unwrap();
    drop(c);
    let s = Store::open(&path).unwrap();
    assert!(s.notes(&Tag("E05252".into()), 10).unwrap().is_empty());
    assert_eq!(s.notes(&Tag("design".into()), 10).unwrap(), [n]);
}

/// F092: a note with the tag #ai-memory is only in the view Memory, in Archived when it is
/// archived, and in a list of a caller that asks for it. Its tags are not in the tag list.
#[test]
fn an_ai_memory_note_is_only_in_its_view() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let plain = s.create(LastIn(ItemId::ROOT), "Plan #work\n- [ ] call").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let mem = s.create(LastIn(ItemId::ROOT), "Memory: chaoz\n#AI-Memory #work #agents\n- [ ] open point").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    // The tag in an item of an outline, and a tag below ai-memory, count too.
    let outline = s.create(LastIn(ItemId::ROOT), "Outline memory").unwrap();
    s.create(LastIn(outline), "entry #ai-memory/chaoz").unwrap();

    assert!(s.is_memory(mem).unwrap() && s.is_memory(outline).unwrap() && !s.is_memory(plain).unwrap());
    for f in [All, Todo, Tag("work".into()), ChangedSince(0)] {
        assert_eq!(s.notes(&f, 10).unwrap(), [plain], "{f:?}");
    }
    assert!(s.notes(&Tag("ai-memory".into()), 10).unwrap().is_empty());
    assert!(s.notes(&Untagged, 10).unwrap().is_empty());
    assert_eq!(s.notes(&Memory, 10).unwrap(), [outline, mem]);
    assert_eq!(s.notes_with(&All, 10, true).unwrap(), [outline, mem, plain]);
    assert_eq!(s.notes_with(&Tag("ai-memory".into()), 10, true).unwrap(), [outline, mem]);
    assert_eq!(s.tags().unwrap(), [("work".to_string(), 1)]);

    s.set_flag(mem, Flag::Archived, true).unwrap();
    assert_eq!(s.notes(&Memory, 10).unwrap(), [outline]);
    assert_eq!(s.notes(&Archived, 10).unwrap(), [mem]);
    s.delete(outline).unwrap();
    assert!(s.notes(&Memory, 10).unwrap().is_empty());
    assert_eq!(s.notes(&Trash, 10).unwrap(), [outline]);
}

/// F121: a note with the tag #nyx24 is only in the view Game Builds, in Archived when it is
/// archived, and in a list of a caller that asks for it. Its tags are not in the tag list.
#[test]
fn a_game_data_note_is_only_in_game_builds() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let plain = s.create(LastIn(ItemId::ROOT), "Plan #work\n- [ ] call").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let game = s.create(LastIn(ItemId::ROOT), "Sorc #nyx24/d4 #work\n- [ ] farm").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    // The tag in an item of an outline counts too; a tag that only starts with nyx24 does not.
    let inbox = s.create(LastIn(ItemId::ROOT), "Inbox").unwrap();
    s.create(LastIn(inbox), "capture #NYX24/inbox").unwrap();
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let other = s.create(LastIn(ItemId::ROOT), "Other #nyx240").unwrap();

    assert!(s.is_game(game).unwrap() && s.is_game(inbox).unwrap() && !s.is_game(plain).unwrap() && !s.is_game(other).unwrap());
    for f in [Todo, Tag("work".into())] {
        assert_eq!(s.notes(&f, 10).unwrap(), [plain], "{f:?}");
    }
    assert_eq!(s.notes(&All, 10).unwrap(), [other, plain]);
    assert_eq!(s.notes(&ChangedSince(0), 10).unwrap(), [other, plain]);
    assert!(s.notes(&Tag("nyx24".into()), 10).unwrap().is_empty());
    assert_eq!(s.notes(&GameData, 10).unwrap(), [inbox, game]);
    assert!(s.notes(&Memory, 10).unwrap().is_empty());
    assert_eq!(s.notes_with(&All, 10, true).unwrap(), [other, inbox, game, plain]);
    assert_eq!(s.notes_with(&Tag("nyx24".into()), 10, true).unwrap(), [inbox, game]);
    assert_eq!(s.tags().unwrap(), [("nyx240".to_string(), 1), ("work".to_string(), 1)]);

    s.set_flag(game, Flag::Archived, true).unwrap();
    assert_eq!(s.notes(&GameData, 10).unwrap(), [inbox]);
    assert_eq!(s.notes(&Archived, 10).unwrap(), [game]);
    s.delete(inbox).unwrap();
    assert!(s.notes(&GameData, 10).unwrap().is_empty());
    assert_eq!(s.notes(&Trash, 10).unwrap(), [inbox]);
}

/// F120: a note that comes by sync keeps the time of its last change; Today on the new device
/// does not list it because it came today.
#[test]
fn a_merged_note_keeps_the_time_of_its_change() {
    let dir = tempfile::tempdir().unwrap();
    let day = 86_400_000;
    let mut a = Dev::new(dir.path(), "a.db", 1, 1_700_000_000_000);
    let note = a.s.create(LastIn(ItemId::ROOT), "Old note").unwrap();
    a.tick(120_000);
    a.s.save_text(note, TextChange::Replace("Old note, changed")).unwrap();

    // The second device syncs a week later.
    let mut b = Dev::new(dir.path(), "b.db", 2, 1_700_000_000_000 + 7 * day);
    b.s.import_batch(&a.s.snapshot_note(note).unwrap()).unwrap();
    assert!(b.s.notes(&ChangedSince(1_700_000_000_000 + 6 * day), 10).unwrap().is_empty(), "the note is in Today");
    assert_eq!(b.s.notes(&ChangedSince(1_700_000_120_000), 10).unwrap(), [note]);
    assert!(b.s.notes(&ChangedSince(1_700_000_121_000), 10).unwrap().is_empty(), "the time is not that of the last change");

    // A new change on the first device moves the time on the second device.
    a.set_ms(1_700_000_000_000 + 7 * day - 5_000);
    let since = a.s.version().unwrap();
    a.s.save_text(note, TextChange::Replace("Old note, changed again")).unwrap();
    b.s.import_batch(&a.s.export_note(note, since, Source::Own).unwrap()).unwrap();
    assert_eq!(b.s.notes(&ChangedSince(1_700_000_000_000 + 6 * day), 10).unwrap(), [note]);
}

/// F122: a purge of captures leaves empty items that the trash does not show, removes the bytes
/// that no other text refers to, and keeps shared bytes; an expired capture goes as a whole.
#[test]
fn a_purged_capture_leaves_no_bytes_and_no_trash_entry() {
    let dir = tempfile::tempdir().unwrap();
    let d = Dev::new(dir.path(), "s.db", 1, 1_000_000);
    let mut s = d.s;
    let inbox = s.create(LastIn(ItemId::ROOT), "Inbox #nyx24/inbox").unwrap();
    let a = s.put_attachment(b"\x89PNG one").unwrap().hash;
    let b = s.put_attachment(b"\x89PNG two").unwrap().hash;
    let one = s.create(LastIn(inbox), &format!("Capture\n![capture](att:{a}) (expires 1970-01-01 00:30 UTC)")).unwrap();
    let two = s.create(LastIn(inbox), &format!("Capture\n![capture](att:{b}) (expires 1970-01-02 00:00 UTC)")).unwrap();
    // A second text with the image of `one` keeps its bytes.
    let keep = s.create(LastIn(ItemId::ROOT), &format!("Keep ![x](att:{a})")).unwrap();
    let old = s.create(LastIn(ItemId::ROOT), "Old note").unwrap();
    s.delete(old).unwrap();

    let p = s.purge_items(&[one]).unwrap();
    assert_eq!((p.items, p.gone), (vec![one], vec![]));
    assert_eq!(s.get(one).unwrap().text, "");
    assert!(s.attachment(&a).unwrap().is_some());
    assert_eq!(s.notes(&Trash, 10).unwrap(), [old], "the trash does not show a purged capture");
    // An empty note that the user left stays in the trash.
    d.t.fetch_add(10, std::sync::atomic::Ordering::SeqCst);
    let blank = s.create(LastIn(ItemId::ROOT), "").unwrap();
    s.delete(blank).unwrap();
    assert_eq!(s.notes(&Trash, 10).unwrap(), [blank, old]);
    s.save_text(keep, TextChange::Replace("Keep")).unwrap();
    // The expiry: `two` goes as a whole at its time, and its bytes with it.
    assert!(s.expire_files(1_000_000).unwrap().gone.is_empty());
    let e = s.expire_files(86_400_000).unwrap();
    assert_eq!((e.notes, e.gone), (vec![inbox], vec![b.clone()]));
    assert!(s.attachment(&b).unwrap().is_none());
    assert_eq!(s.get(two).unwrap().text, "");
    assert!(s.children(inbox).unwrap().is_empty());
}
