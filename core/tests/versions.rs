//! F034: versions of a note. A "server" store keeps the versions, as the server does with the
//! store of the owner. The stores give each other batches only.
mod common;
use chaoz_core::{Author, DiffLine, ItemId, NoteContent, Position::*, Source, State, Store, TextChange, diff_lines};
use common::Dev;

const BASE_MS: u64 = 1_000_000;
const PAUSE_MS: u64 = 300_000;

/// Sends each note that changed on `from` after `cursor` to `to`. On a server store, the history
/// hears of each note before and after its merge.
fn send(from: &mut Dev, to: &mut Dev, cursor: &mut u64, author: Option<&Author>) {
    let version = from.s.version().unwrap();
    for note in from.s.changed_notes(*cursor, Source::All).unwrap() {
        let batch = from.s.export_note(note, *cursor, Source::All).unwrap();
        let now = to.t.load(std::sync::atomic::Ordering::SeqCst);
        if let Some(a) = author {
            to.s.before_edit(note, a, now, PAUSE_MS).unwrap();
        }
        to.s.import_batch(&batch).unwrap();
        if let Some(a) = author {
            to.s.edited(note, a, now).unwrap();
        }
    }
    *cursor = version;
}

fn view(s: &Store, note: ItemId) -> (String, Vec<(ItemId, ItemId, String, State)>) {
    (s.get(note).unwrap().text, s.subtree(note).unwrap())
}

fn person(name: &str) -> Author {
    Author { id: name.into(), name: name.into(), agent: false }
}

#[test]
fn a_restore_after_text_edits_brings_the_text_back_and_undo_takes_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut server = Dev::new(dir.path(), "server.db", 9, BASE_MS);
    let alice = person("alice on Mac");
    let mut out = 0;

    let note = a.s.create(LastIn(ItemId::ROOT), "Plan\n\nbuy oat milk").unwrap();
    let item = a.s.create(LastIn(note), "call Bob").unwrap();
    send(&mut a, &mut server, &mut out, Some(&alice));
    // A pause, then more edits: the first run becomes a version.
    a.tick(PAUSE_MS + 1000);
    server.tick(PAUSE_MS + 1000);
    a.s.save_text(note, TextChange::Replace("Plan\n\nbuy coffee")).unwrap();
    a.s.save_text(item, TextChange::Replace("call Carol")).unwrap();
    a.s.set_state(item, State::Open).unwrap();
    send(&mut a, &mut server, &mut out, Some(&alice));
    let v = server.s.versions(note).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].author, alice);
    assert_eq!(v[0].summary, "first version");
    // Save Version ends the run.
    let second = server.s.end_run(note, BASE_MS + PAUSE_MS + 2000, None).unwrap().unwrap();
    let v = server.s.versions(note).unwrap();
    assert_eq!(v[0].seq, second);
    assert!(v[0].summary.contains("+2 words") && v[0].summary.contains("1 task changed"), "{}", v[0].summary);

    let first = server.s.version_content(note, 1).unwrap().unwrap();
    assert_eq!(first.markdown(), "Plan\n\nbuy oat milk\n\n- call Bob");
    // The content goes to the device in its binary form.
    let first = NoteContent::decode(&first.encode(), 1 << 20).unwrap();
    let before = a.s.note_content(note).unwrap();
    let r = a.s.restore_note(&first).unwrap();
    assert_eq!((r.texts, r.states, r.moved, r.removed), (2, 1, 0, 0));
    assert_eq!(a.s.get(note).unwrap().text, "Plan\n\nbuy oat milk");
    assert_eq!(a.s.get(item).unwrap().state, State::None);
    assert_eq!(a.s.note_content(note).unwrap().markdown(), first.markdown());
    // Undo is a restore of the content before the restore.
    a.s.restore_note(&before).unwrap();
    assert_eq!(a.s.note_content(note).unwrap(), before);
    // The restore is a change as each other: it syncs.
    a.s.restore_note(&first).unwrap();
    send(&mut a, &mut server, &mut out, Some(&alice));
    assert_eq!(view(&server.s, note), view(&a.s, note));
}

#[test]
fn a_restore_after_moves_puts_each_item_back_and_brings_back_a_deleted_branch() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let note = a.s.create(LastIn(ItemId::ROOT), "Outline").unwrap();
    let x = a.s.create(LastIn(note), "x").unwrap();
    let y = a.s.create(LastIn(note), "y").unwrap();
    let y1 = a.s.create(LastIn(y), "y1").unwrap();
    let z = a.s.create(LastIn(note), "z").unwrap();
    let old = a.s.note_content(note).unwrap();

    a.tick(10);
    a.s.move_to(z, FirstIn(note)).unwrap();
    a.s.move_to(x, LastIn(y1)).unwrap();
    a.s.delete(y).unwrap();
    let added = a.s.create(LastIn(note), "new item").unwrap();
    let other = a.s.create(LastIn(ItemId::ROOT), "other note").unwrap();
    a.s.move_to(y1, LastIn(other)).unwrap();
    a.tick(10);

    let r = a.s.restore_note(&old).unwrap();
    assert_eq!(r.removed, 1);
    assert_eq!(a.s.note_content(note).unwrap(), old);
    assert!(a.s.in_trash(added).unwrap());
    assert!(a.s.children(other).unwrap().is_empty());

    // A note in the trash comes back to the list.
    a.s.delete(note).unwrap();
    a.s.restore_note(&old).unwrap();
    assert_eq!(a.s.note_of(x).unwrap(), Some(note));
    assert_eq!(a.s.note_content(note).unwrap().markdown(), old.markdown());
}

#[test]
fn an_agent_change_set_has_a_version_before_and_after_and_a_restore_takes_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut agent = Dev::new(dir.path(), "agent.db", 2, BASE_MS);
    let mut server = Dev::new(dir.path(), "server.db", 9, BASE_MS);
    let alice = person("alice on Mac");
    let claude = Author { id: "claude".into(), name: "Claude".into(), agent: true };
    let (mut a_out, mut s_agent, mut agent_out, mut s_a) = (0, 0, 0, 0);

    let note = a.s.create(LastIn(ItemId::ROOT), "Trip\n\nVienna in May").unwrap();
    send(&mut a, &mut server, &mut a_out, Some(&alice));
    send(&mut server, &mut agent, &mut s_agent, None);
    // The agent works 10 s later, within the pause of the run of alice.
    agent.tick(10_000);
    server.tick(10_000);
    agent.s.save_text(note, TextChange::Replace("Trip\n\nVienna in May\n\nAI: book the train")).unwrap();
    agent.s.create(LastIn(note), "train tickets").unwrap();
    send(&mut agent, &mut server, &mut agent_out, Some(&claude));
    let v = server.s.versions(note).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!((v[0].author.agent, v[1].author.agent), (true, false));
    assert_eq!(v[1].author, alice);

    send(&mut server, &mut a, &mut s_a, None);
    let before_agent = server.s.version_content(note, v[1].seq).unwrap().unwrap();
    a.tick(20_000);
    a.s.restore_note(&before_agent).unwrap();
    assert_eq!(a.s.note_content(note).unwrap().markdown(), "Trip\n\nVienna in May");
    send(&mut a, &mut server, &mut a_out, Some(&alice));
    assert_eq!(view(&server.s, note), view(&a.s, note));
}

#[test]
fn a_restore_on_one_device_merges_with_offline_edits_of_a_second_device() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut b = Dev::new(dir.path(), "b.db", 2, BASE_MS);
    let (mut ab, mut ba) = (0, 0);
    let note = a.s.create(LastIn(ItemId::ROOT), "Shopping\nmilk\nbread").unwrap();
    let item = a.s.create(LastIn(note), "eggs").unwrap();
    send(&mut a, &mut b, &mut ab, None);
    let old = a.s.note_content(note).unwrap();
    a.tick(10);
    a.s.save_text(note, TextChange::Replace("Shopping\nmilk\nbread\nbutter")).unwrap();
    send(&mut a, &mut b, &mut ab, None);

    // B goes offline and edits. A restores the old version at the same time.
    b.tick(20);
    a.tick(20);
    b.s.save_text(note, TextChange::Replace("Shopping\nmilk\nbread\nbutter\njam")).unwrap();
    b.s.save_text(item, TextChange::Replace("eggs, 6")).unwrap();
    let new = b.s.create(LastIn(note), "coffee").unwrap();
    a.s.restore_note(&old).unwrap();

    send(&mut a, &mut b, &mut ab, None);
    send(&mut b, &mut a, &mut ba, None);
    assert_eq!(view(&a.s, note), view(&b.s, note));
    let text = a.s.get(note).unwrap().text;
    assert!(!text.contains("butter"), "the restore removed the line of the version after: {text}");
    assert!(text.contains("jam"), "the offline edit of B stays: {text}");
    assert_eq!(a.s.get(item).unwrap().text, "eggs, 6");
    assert_eq!(a.s.note_of(new).unwrap(), Some(note));
}

#[test]
fn versions_stay_for_the_time_and_then_one_for_each_day() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Dev::new(dir.path(), "server.db", 9, BASE_MS);
    let note = s.s.create(LastIn(ItemId::ROOT), "v").unwrap();
    let day = 24 * 3600 * 1000;
    let alice = person("alice");
    // Four versions on each of three days.
    for d in 0..3u64 {
        for h in 0..4u64 {
            s.s.save_text(note, TextChange::Replace(&format!("v {d} {h}"))).unwrap();
            s.s.save_version(note, &alice, d * day + h * 3600 * 1000).unwrap();
        }
    }
    // An equal content makes no version.
    assert_eq!(s.s.save_version(note, &alice, 3 * day).unwrap(), None);
    assert_eq!(s.s.versions(note).unwrap().len(), 12);
    // Keep all of the last day and a half: day 0 keeps one.
    let gone = s.s.prune_versions(note, 3 * day, day + day / 2).unwrap();
    assert_eq!(gone, 3 + 3);
    let left: Vec<u64> = s.s.versions(note).unwrap().iter().map(|v| v.seq).collect();
    assert_eq!(left, vec![12, 11, 10, 9, 8, 4]);
}

#[test]
fn a_comparison_gives_the_added_and_the_removed_lines() {
    let d = diff_lines("a\nb\nc\nd", "a\nc\nd\ne");
    assert_eq!(
        d,
        vec![
            DiffLine::Same("a".into()),
            DiffLine::Removed("b".into()),
            DiffLine::Same("c".into()),
            DiffLine::Same("d".into()),
            DiffLine::Added("e".into())
        ]
    );
    assert!(diff_lines("", "").is_empty());
    assert!(NoteContent::decode(b"CZV\x01\x00", 100).is_err());
}
