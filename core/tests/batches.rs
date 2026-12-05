//! F028: the note is the unit of sync (ADR-029). The stores of these tests give each other
//! batches only: no test copies a move, a state, or a text in a different way.
mod common;
use chaoz_core::{
    Batch, Error, Flag, ItemId, PersonalValue, Position::*, Search, SearchOptions, Source, Stamp, State, Store, TextChange,
};
use common::{Dev, assert_acyclic, random_moves};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashSet;

const BASE_MS: u64 = 1_000_000;
const SPLIT_MS: u64 = 2_000_000;

/// Sends each note that changed on `from` after the version `cursor` to `to`. Gives the number
/// of moves that a cycle skipped and the number of moves that the merge did again.
fn send(from: &mut Dev, to: &mut Dev, cursor: &mut u64) -> (usize, usize) {
    let version = from.s.version().unwrap();
    let (mut skipped, mut redone) = (0, 0);
    for note in from.s.changed_notes(*cursor, Source::All).unwrap() {
        let batch = from.s.export_note(note, *cursor, Source::All).unwrap();
        assert_eq!(batch.note, note);
        let report = to.s.import_batch(&batch).unwrap();
        skipped += report.moves.skipped;
        redone += report.moves.redone;
    }
    *cursor = version;
    (skipped, redone)
}

/// A note as a user sees it: its text, and each item with its parent, its text, and its state.
fn view(s: &Store, note: ItemId) -> (String, Vec<(ItemId, ItemId, String, State)>) {
    (s.get(note).unwrap().text, s.subtree(note).unwrap())
}

#[test]
fn interleaved_moves_cycle_pairs_and_a_late_move_give_the_same_tree() {
    let dir = tempfile::tempdir().unwrap();
    let mut rng = StdRng::seed_from_u64(11);
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut b = Dev::new(dir.path(), "b.db", 2, BASE_MS);
    let mut late = Dev::new(dir.path(), "late.db", 4, BASE_MS + 5_000);

    // The base on device A: 20 notes with 580 items. The other devices get it.
    let mut ids: Vec<ItemId> = vec![];
    for k in 0..600 {
        a.tick(1);
        let parent = if k < 20 { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
        ids.push(a.s.create(LastIn(parent), "base").unwrap());
    }
    let (mut a_to_b, mut b_to_a, mut a_to_late) = (0, 0, 0);
    send(&mut a, &mut b, &mut a_to_b);
    send(&mut a, &mut late, &mut a_to_late);
    assert_eq!(a.s.tree_dump().unwrap(), b.s.tree_dump().unwrap());
    assert_eq!(a.s.tree_dump().unwrap(), late.s.tree_dump().unwrap());

    // Pairs that make a cycle when both moves apply: neither item is below the other.
    let mut pairs = vec![];
    while pairs.len() < 40 {
        let (x, y) = (ids[rng.random_range(0..ids.len())], ids[rng.random_range(0..ids.len())]);
        let below = |anc: ItemId, mut n: ItemId| {
            while let Some(p) = a.s.get(n).unwrap().parent {
                if p == anc {
                    return true;
                }
                n = p;
            }
            false
        };
        if x != y && !below(x, y) && !below(y, x) {
            pairs.push((rng.random_range(0..800), x, y));
        }
    }

    // Offline: both devices change the tree with clocks that interleave. The moves go between
    // the notes, to the trash, back from it, and to the root.
    a.set_ms(SPLIT_MS);
    b.set_ms(SPLIT_MS);
    let mut ids_b = ids.clone();
    random_moves(&mut a, &mut ids, 800, &pairs, true, &mut StdRng::seed_from_u64(1));
    random_moves(&mut b, &mut ids_b, 800, &pairs, false, &mut StdRng::seed_from_u64(2));
    assert_ne!(a.s.tree_dump().unwrap(), b.s.tree_dump().unwrap());

    let (skipped_b, redone_b) = send(&mut a, &mut b, &mut a_to_b);
    let (skipped_a, redone_a) = send(&mut b, &mut a, &mut b_to_a);
    assert!(redone_a > 0 && redone_b > 0, "a merge takes moves back and does them again");
    assert!(skipped_a + skipped_b > 0, "the cycle pairs must make skipped moves");

    // A second round: a device sends what a move of the other device brought into a note, for
    // example the text of an item that it made below a deleted item.
    send(&mut a, &mut b, &mut a_to_b);
    send(&mut b, &mut a, &mut b_to_a);

    // A reference device gets each note of both devices from the start.
    let mut r = Dev::new(dir.path(), "r.db", 3, SPLIT_MS + 10_000);
    send(&mut a, &mut r, &mut 0);
    send(&mut b, &mut r, &mut 0);
    let tree = a.s.tree_dump().unwrap();
    assert_eq!(tree, b.s.tree_dump().unwrap());
    assert_eq!(tree, r.s.tree_dump().unwrap());
    assert_acyclic(&a.s);

    // The same batches again change nothing.
    let before = b.s.version().unwrap();
    for note in a.s.changed_notes(0, Source::All).unwrap() {
        let report = b.s.import_batch(&a.s.export_note(note, 0, Source::All).unwrap()).unwrap();
        assert_eq!((report.moves.received, report.states, report.texts), (0, 0, 0));
    }
    assert_eq!(b.s.version().unwrap(), before, "a batch that came before gives no new version");
    assert_eq!(tree, b.s.tree_dump().unwrap());

    // A late move: a device that was offline since the base moves an item with an old clock.
    let mut late_out = late.s.version().unwrap();
    late.s.move_to(ids[30], LastIn(ItemId::ROOT)).unwrap();
    let batch = late.s.export_note(ids[30], late_out, Source::Own).unwrap();
    // The batch has the one new move, and the last move of each item below the new note.
    let own: Vec<_> = batch.moves.iter().filter(|m| m.stamp.dev == late.s.device()).collect();
    assert_eq!(own.len(), 1);
    assert!(own[0].stamp.ts < SPLIT_MS << 16, "the move is older than each offline move");
    assert_eq!(own[0].to, Some(ids[30]), "the item is a note now");
    for d in [&mut a, &mut b, &mut r] {
        let mut cursor = late_out;
        let (_, redone) = send(&mut late, d, &mut cursor);
        assert!(redone >= 1_000, "the merge does each newer move again: {redone}");
    }
    late_out = late.s.version().unwrap();
    assert!(late.s.changed_notes(late_out, Source::Own).unwrap().is_empty());
    let tree = a.s.tree_dump().unwrap();
    assert_eq!(tree, b.s.tree_dump().unwrap());
    assert_eq!(tree, r.s.tree_dump().unwrap());
    assert_acyclic(&a.s);
}

#[test]
fn concurrent_text_edits_and_states_merge_through_batches() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut b = Dev::new(dir.path(), "b.db", 2, BASE_MS);
    let base: String = (0..2_000).map(|i| format!("word{i} ")).collect();
    let note = a.s.create(LastIn(ItemId::ROOT), &base).unwrap();
    let task = a.s.create(LastIn(note), "a task").unwrap();
    a.s.set_state(task, State::Open).unwrap();
    let (mut a_to_b, mut b_to_a) = (0, 0);
    send(&mut a, &mut b, &mut a_to_b);
    b_to_a = b.s.version().unwrap().max(b_to_a);
    assert_eq!(view(&a.s, note), view(&b.s, note));

    // Both devices edit the same text offline, 100 of 300 edits in the same 200 characters.
    let mut rng = StdRng::seed_from_u64(5);
    let mut markers = vec![];
    for (d, tag) in [(&mut a, "AAA"), (&mut b, "BBB")] {
        for k in 0..300 {
            let len = d.s.get(note).unwrap().text.encode_utf16().count();
            let at = if k % 3 == 0 { rng.random_range(len / 2..len / 2 + 200) } else { rng.random_range(0..len) };
            if rng.random_bool(0.7) {
                let m = format!(" {tag}{k} ");
                d.s.save_text(note, TextChange::Splice { at, delete: 0, insert: &m }).unwrap();
            } else {
                let del = rng.random_range(1..20).min(len - at);
                d.s.save_text(note, TextChange::Splice { at, delete: del, insert: "" }).unwrap();
            }
        }
        let text = d.s.get(note).unwrap().text;
        markers.extend((0..300).map(|k| format!("{tag}{k} ")).filter(|m| text.contains(m.as_str())));
    }
    assert!(markers.len() > 300);
    // Two writes of one state: the newest wins on both devices.
    a.s.set_state(task, State::None).unwrap();
    b.tick(10);
    b.s.set_state(task, State::Done).unwrap();
    a.s.save_text(task, TextChange::Replace("a task of A")).unwrap();

    // The batch of a device has only its own work, and only the text changes after the version.
    let own = b.s.export_note(note, b_to_a, Source::Own).unwrap();
    assert_eq!((own.moves.len(), own.states.len(), own.texts.len()), (0, 1, 1));
    send(&mut a, &mut b, &mut a_to_b);
    send(&mut b, &mut a, &mut b_to_a);
    let merged = view(&a.s, note);
    assert_eq!(merged, view(&b.s, note));
    let lost: Vec<_> = markers.iter().filter(|m| !merged.0.contains(m.as_str())).collect();
    assert!(lost.is_empty(), "lost: {lost:?}");
    assert_eq!(merged.1, [(task, note, "a task of A".to_string(), State::Done)]);

    // After a sync, one more character goes as a small update, not as the whole text.
    send(&mut a, &mut b, &mut a_to_b);
    a.s.save_text(note, TextChange::Splice { at: 0, delete: 0, insert: "!" }).unwrap();
    let small = a.s.export_note(note, a_to_b, Source::Own).unwrap();
    let whole = a.s.snapshot_note(note).unwrap();
    assert_eq!(small.texts.len(), 1);
    assert!(small.texts[0].updates.len() * 20 < whole.texts[0].updates.len(), "{} of {}", small.texts[0].updates.len(), whole.texts[0].updates.len());
    b.s.import_batch(&small).unwrap();
    assert_eq!(view(&a.s, note), view(&b.s, note));

    // A snapshot makes a store with nothing equal to the note.
    let mut fresh = Dev::new(dir.path(), "c.db", 3, BASE_MS + 1_000);
    fresh.s.import_batch(&whole).unwrap();
    assert_eq!(view(&fresh.s, note), view(&a.s, note));
    let hits = fresh.s.search("task", SearchOptions::default()).unwrap();
    assert_eq!(hits.iter().map(|h| h.item).collect::<Vec<_>>(), [task], "the text of a batch is in the search index");
}

#[test]
fn a_move_between_two_notes_names_both_and_brings_the_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    // This device has only the note N, as a user with whom only N is shared.
    let mut p = Dev::new(dir.path(), "p.db", 2, BASE_MS);
    let n = a.s.create(LastIn(ItemId::ROOT), "N").unwrap();
    let n1 = a.s.create(LastIn(n), "n1").unwrap();
    let m = a.s.create(LastIn(ItemId::ROOT), "M").unwrap();
    let x = a.s.create(LastIn(m), "x of M").unwrap();
    let child = a.s.create(LastIn(x), "child of x").unwrap();
    a.s.set_state(child, State::Open).unwrap();
    let mut cursor = a.s.version().unwrap();
    p.s.import_batch(&a.s.export_note(n, 0, Source::All).unwrap()).unwrap();
    assert_eq!(view(&p.s, n), view(&a.s, n));
    assert!(matches!(p.s.get(m), Err(Error::NotFound(_))), "the batch of N has nothing of M");
    assert!(matches!(p.s.get(child), Err(Error::NotFound(_))));

    // x goes from M into N. The move is in the batches of both notes and names both.
    a.tick(10);
    a.s.move_to(x, After(n1)).unwrap();
    assert_eq!(a.s.changed_notes(cursor, Source::Own).unwrap(), { let mut v = vec![n, m]; v.sort(); v });
    let to_n = a.s.export_note(n, cursor, Source::Own).unwrap();
    let to_m = a.s.export_note(m, cursor, Source::Own).unwrap();
    let the_move = to_m.moves[0].clone();
    assert_eq!((the_move.item, the_move.from, the_move.to), (x, Some(m), Some(n)));
    assert!(to_n.moves.contains(&the_move));
    // The batch of N brings what is below x: the device did not have it.
    p.s.import_batch(&to_n).unwrap();
    assert_eq!(view(&p.s, n), view(&a.s, n));
    assert_eq!(p.s.get(child).unwrap().text, "child of x");
    assert_eq!(p.s.state_of(child).unwrap().0, State::Open);
    cursor = a.s.version().unwrap();

    // n1 leaves N: the device with only N does not show it any more.
    a.tick(10);
    a.s.move_to(n1, LastIn(m)).unwrap();
    let leave = a.s.export_note(n, cursor, Source::Own).unwrap();
    assert_eq!((leave.moves[0].from, leave.moves[0].to), (Some(n), Some(m)));
    p.s.import_batch(&leave).unwrap();
    assert_eq!(view(&p.s, n), view(&a.s, n));
    assert_eq!(p.s.note_of(n1).unwrap(), None);
    assert!(p.s.search("n1", SearchOptions::default()).unwrap().is_empty());
    cursor = a.s.version().unwrap();

    // A delete and a restore belong to the note of the item, also for an item below a deleted one.
    a.tick(10);
    a.s.delete(x).unwrap();
    a.s.delete(child).unwrap();
    let deleted = a.s.export_note(n, cursor, Source::Own).unwrap();
    assert_eq!(deleted.moves.iter().map(|o| (o.item, o.from, o.to)).collect::<Vec<_>>(), [(x, Some(n), None), (child, Some(n), None)]);
    p.s.import_batch(&deleted).unwrap();
    cursor = a.s.version().unwrap();
    a.tick(10);
    a.s.restore(x).unwrap();
    let restored = a.s.export_note(n, cursor, Source::Own).unwrap();
    assert_eq!((restored.moves.last().unwrap().from, restored.moves.last().unwrap().to), (Some(n), Some(n)));
    p.s.import_batch(&restored).unwrap();
    assert_eq!(view(&p.s, n), view(&a.s, n));
    assert_eq!(a.s.subtree(n).unwrap().len(), 1, "the child stays in the trash");
}

#[test]
fn a_refused_batch_leaves_the_note_as_the_server_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut server = Dev::new(dir.path(), "server.db", 1, BASE_MS);
    let mut client = Dev::new(dir.path(), "client.db", 2, BASE_MS);
    let n = server.s.create(LastIn(ItemId::ROOT), "Title\nof the owner").unwrap();
    let one = server.s.create(LastIn(n), "one").unwrap();
    let two = server.s.create(LastIn(n), "two").unwrap();
    let three = server.s.create(LastIn(n), "three").unwrap();
    server.s.set_state(two, State::Open).unwrap();
    let own_note = server.s.create(LastIn(ItemId::ROOT), "A note of the client").unwrap();
    for note in [n, own_note] {
        client.s.import_batch(&server.s.snapshot_note(note).unwrap()).unwrap();
    }
    let taken = client.s.version().unwrap();

    // The client can only read N, but its user changed it offline: text, a new item, a move, a
    // state, and a delete. The user also changed a note that the client can write.
    client.tick(100);
    client.s.save_text(n, TextChange::Replace("Title changed\nof the owner")).unwrap();
    client.s.save_text(one, TextChange::Replace("one changed")).unwrap();
    let new = client.s.create(LastIn(n), "new of the client").unwrap();
    client.s.move_to(three, FirstIn(n)).unwrap();
    client.s.set_state(two, State::Done).unwrap();
    client.s.set_state(three, State::Open).unwrap();
    client.s.delete(one).unwrap();
    client.s.save_text(own_note, TextChange::Replace("A note of the client, changed")).unwrap();
    // The owner changed the note in the same time.
    server.tick(50);
    server.s.save_text(two, TextChange::Replace("two of the owner")).unwrap();
    let four = server.s.create(LastIn(n), "four").unwrap();
    assert_ne!(view(&client.s, n), view(&server.s, n));

    // The server refuses the batch of N. The client takes its changes of N back.
    let refused = client.s.export_note(n, taken, Source::Own).unwrap();
    // The text of the deleted item is not in the batch: an item in the trash is in no note.
    assert_eq!((refused.moves.len(), refused.states.len(), refused.texts.len()), (3, 2, 2));
    let report = client.s.take_back(n, taken, &server.s.snapshot_note(n).unwrap()).unwrap();
    assert_eq!((report.moves, report.states, report.texts), (3, 2, 3));
    assert_eq!(view(&client.s, n), view(&server.s, n));
    assert_eq!(view(&client.s, n).1.iter().map(|i| i.2.as_str()).collect::<Vec<_>>(), ["one", "two of the owner", "three", "four"]);
    assert_eq!(client.s.state_of(two).unwrap().0, State::Open);
    assert_eq!(client.s.get(four).unwrap().text, "four");
    assert_eq!(client.s.note_of(new).unwrap(), None, "the new item of the client is in no note");
    for word in ["changed\"", "client"] {
        let hits = client.s.search(word, SearchOptions::default()).unwrap();
        assert!(hits.iter().all(|h| h.item == own_note), "{word}: the search index has no text that was taken back");
    }

    // Nothing of N waits for the server now. The other note of the client has its change.
    assert!(client.s.export_note(n, taken, Source::Own).unwrap().is_empty());
    assert_eq!(client.s.changed_notes(taken, Source::Own).unwrap(), [own_note]);
    assert_eq!(client.s.get(own_note).unwrap().text, "A note of the client, changed");

    // The note still merges: a later change of the owner comes in, and a change of the client
    // goes out, if the server gives the right to write.
    server.tick(50);
    server.s.save_text(one, TextChange::Replace("one, again from the owner")).unwrap();
    client.s.import_batch(&server.s.snapshot_note(n).unwrap()).unwrap();
    assert_eq!(view(&client.s, n), view(&server.s, n));
    let cursor = client.s.version().unwrap();
    client.tick(50);
    client.s.save_text(three, TextChange::Replace("three with the right to write")).unwrap();
    server.s.import_batch(&client.s.export_note(n, cursor, Source::Own).unwrap()).unwrap();
    assert_eq!(view(&client.s, n), view(&server.s, n));
}

#[test]
fn pin_archive_and_place_are_personal_data_with_a_batch_of_their_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut phone = Dev::new(dir.path(), "phone.db", 1, BASE_MS);
    let mut laptop = Dev::new(dir.path(), "laptop.db", 2, BASE_MS);
    let note = phone.s.create(LastIn(ItemId::ROOT), "shared note").unwrap();
    let other = phone.s.create(LastIn(ItemId::ROOT), "other note").unwrap();
    for n in [note, other] {
        laptop.s.import_batch(&phone.s.snapshot_note(n).unwrap()).unwrap();
    }
    let cursor = phone.s.version().unwrap();
    phone.tick(10);
    phone.s.set_flag(note, Flag::Pinned, true).unwrap();
    phone.s.set_flag(other, Flag::Archived, true).unwrap();
    phone.s.set_place(note, "a5").unwrap();

    // A note batch has no personal data: a member of a shared note does not get the pin.
    assert!(phone.s.changed_notes(cursor, Source::All).unwrap().is_empty());
    assert!(phone.s.export_note(note, cursor, Source::All).unwrap().is_empty());
    let snapshot: Batch = phone.s.snapshot_note(note).unwrap();
    assert_eq!((snapshot.moves.len(), snapshot.states.len(), snapshot.texts.len()), (1, 0, 1));

    let personal = phone.s.export_personal(cursor, Source::Own).unwrap();
    assert_eq!(personal.ops.len(), 3);
    assert!(personal.ops.iter().any(|o| o.note == note && o.value == PersonalValue::Place("a5".into())));
    assert_eq!(laptop.s.import_personal(&personal).unwrap(), 3);
    assert!(laptop.s.flag(note, Flag::Pinned).unwrap().0);
    assert!(laptop.s.flag(other, Flag::Archived).unwrap().0);
    assert_eq!(laptop.s.place(note).unwrap().as_deref(), Some("a5"));
    assert_eq!(laptop.s.place(other).unwrap(), None);
    let version = laptop.s.version().unwrap();
    assert_eq!(laptop.s.import_personal(&personal).unwrap(), 0, "the same batch again changes nothing");
    assert_eq!(laptop.s.version().unwrap(), version);
    assert!(laptop.s.export_personal(0, Source::Own).unwrap().ops.is_empty(), "the laptop wrote nothing itself");
    assert_eq!(laptop.s.export_personal(0, Source::All).unwrap().ops.len(), 3);

    // The newest write of a place wins.
    laptop.tick(100);
    laptop.s.set_place(note, "b1").unwrap();
    assert!(phone.s.import_personal(&laptop.s.export_personal(version, Source::Own).unwrap()).unwrap() == 1);
    assert_eq!(phone.s.place(note).unwrap().as_deref(), Some("b1"));
    assert!(!phone.s.merge_place(note, "old", Stamp { ts: 1, dev: 9 }).unwrap());
}

#[test]
fn a_search_takes_a_filter_of_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Dev::new(dir.path(), "s.db", 1, BASE_MS);
    let mine = d.s.create(LastIn(ItemId::ROOT), "zebra in my note").unwrap();
    let item = d.s.create(LastIn(mine), "a zebra item").unwrap();
    let shared = d.s.create(LastIn(ItemId::ROOT), "zebra in a shared note").unwrap();
    let secret = d.s.create(LastIn(ItemId::ROOT), "zebra in the note of a different user").unwrap();
    let all = d.s.search("zebra", SearchOptions::default()).unwrap();
    assert_eq!(all.len(), 4);
    let can_read: HashSet<ItemId> = [mine, shared].into();
    let hits: HashSet<ItemId> = d.s.search_in("zebra", SearchOptions::default(), &can_read).unwrap().into_iter().map(|h| h.item).collect();
    assert_eq!(hits, [mine, item, shared].into());
    assert!(!hits.contains(&secret));
    assert!(d.s.search_in("zebra", SearchOptions::default(), &HashSet::new()).unwrap().is_empty());
    // The limit counts the hits in the notes of the filter.
    let one = d.s.search_in("zebra", SearchOptions { limit: 1, ..Default::default() }, &[secret].into()).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].item, secret);
}

#[test]
fn a_store_from_before_gets_versions_and_the_notes_of_its_moves() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    let mut s = Store::open(&path).unwrap();
    let n = s.create(LastIn(ItemId::ROOT), "N").unwrap();
    let m = s.create(LastIn(ItemId::ROOT), "M").unwrap();
    let x = s.create(LastIn(n), "x").unwrap();
    let child = s.create(LastIn(x), "child").unwrap();
    s.set_state(child, State::Open).unwrap();
    s.set_flag(n, Flag::Pinned, true).unwrap();
    s.move_to(x, LastIn(m)).unwrap();
    s.delete(x).unwrap();
    s.delete(child).unwrap();
    s.restore(x).unwrap();
    s.move_to(x, LastIn(ItemId::ROOT)).unwrap();
    s.delete(m).unwrap();
    let moves = s.moves_since(0).unwrap();
    assert!(moves.iter().any(|o| o.from == Some(n) && o.to == Some(m)));
    let tree = s.tree_dump().unwrap();
    drop(s);

    // As a store of schema 1: no versions, no notes at the moves, no place table.
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch(
        "DROP INDEX moves_seq; DROP INDEX items_text_seq; DROP INDEX items_state_seq;
         ALTER TABLE moves DROP COLUMN seq; ALTER TABLE moves DROP COLUMN note_from; ALTER TABLE moves DROP COLUMN note_to;
         ALTER TABLE items DROP COLUMN state_seq; ALTER TABLE items DROP COLUMN text_seq; ALTER TABLE items DROP COLUMN text_own;
         ALTER TABLE flags DROP COLUMN seq; DROP TABLE places; DROP TABLE text_marks;
         DELETE FROM meta WHERE key='seq'; UPDATE meta SET value=1 WHERE key='schema';",
    )
    .unwrap();
    drop(c);

    let mut s = Store::open(&path).unwrap();
    assert_eq!(s.tree_dump().unwrap(), tree);
    assert_eq!(s.moves_since(0).unwrap(), moves, "the replay of the log gives each move its notes again");
    assert_eq!(s.version().unwrap(), 1);
    // Each change from before goes out with the first export.
    let batch = s.export_note(x, 0, Source::Own).unwrap();
    assert_eq!((batch.moves.len(), batch.texts.len()), (1, 1), "x is a note with no items now");
    assert_eq!(s.export_note(n, 0, Source::Own).unwrap().moves.len(), 4, "the moves into N and out of it");
    let pin = s.export_personal(0, Source::Own).unwrap();
    assert_eq!(pin.ops.len(), 1);
    assert_eq!(pin.ops[0].value, PersonalValue::Flag(Flag::Pinned, true));
    // New changes get new versions, and a second open changes nothing.
    s.save_text(x, TextChange::Replace("x changed")).unwrap();
    assert_eq!(s.version().unwrap(), 2);
    drop(s);
    let s = Store::open(&path).unwrap();
    assert_eq!(s.version().unwrap(), 2);
    assert_eq!(s.moves_since(0).unwrap(), moves);
}
