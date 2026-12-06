//! F036: help requests. The request is data of the note: it syncs in the batch of the note, and
//! two stores that change it at once agree after the merge.
mod common;
use chaoz_core::{Batch, ItemId, Position::*, RequestState, Source, Store};
use common::Dev;

fn send(from: &mut Store, to: &mut Store, note: ItemId, cursor: &mut u64) {
    let b: Batch = from.export_note(note, *cursor, Source::All).unwrap();
    *cursor = b.version;
    to.import_batch(&b).unwrap();
}

#[test]
fn a_request_syncs_and_moves_from_open_to_taken_to_done() {
    let dir = tempfile::tempdir().unwrap();
    let mut mac = Dev::new(dir.path(), "mac.db", 1, 1_000_000);
    let mut server = Dev::new(dir.path(), "server.db", 2, 1_000_000);
    let note = mac.s.create(LastIn(ItemId::ROOT), "Screenshot of the board").unwrap();
    let other = mac.s.create(LastIn(ItemId::ROOT), "No request").unwrap();
    assert_eq!(mac.s.help_request(note).unwrap(), None);

    mac.s.ask_help(note, "  make a clean note of this ", "alice").unwrap();
    let r = mac.s.help_request(note).unwrap().unwrap();
    assert_eq!((r.text.as_str(), r.asked_by.as_str(), r.state), ("make a clean note of this", "alice", RequestState::Open));
    assert_eq!(mac.s.open_requests(10).unwrap(), vec![note]);
    assert_eq!(mac.s.request_state(other).unwrap(), None);

    // The request goes to the server with the note, and an agent takes it there.
    let (mut up, mut down) = (0, 0);
    send(&mut mac.s, &mut server.s, note, &mut up);
    assert_eq!(server.s.open_requests(10).unwrap(), vec![note]);
    server.s.take_help(note, "Claude").unwrap();
    assert!(server.s.take_help(note, "ChatGPT").is_err(), "a taken request is not open");
    assert!(server.s.open_requests(10).unwrap().is_empty());
    server.s.save_text(note, chaoz_core::TextChange::Replace("Board\n\n- Plan the release")).unwrap();
    server.s.finish_help(note, "Claude", "I made a list of the board.", &[3, 4]).unwrap();

    // The device gets the text and the answer.
    send(&mut server.s, &mut mac.s, note, &mut down);
    let r = mac.s.help_request(note).unwrap().unwrap();
    assert_eq!((r.state, r.agent.as_str(), r.answer.as_str(), r.versions.clone()), (RequestState::Done, "Claude", "I made a list of the board.", vec![3, 4]));
    assert_eq!(mac.s.get(note).unwrap().text, "Board\n\n- Plan the release");
    assert_eq!(mac.s.request_state(note).unwrap(), Some(RequestState::Done));
    assert!(mac.s.finish_help(note, "Claude", "again", &[]).is_err());

    // A new request replaces the old one. The user cancels it.
    mac.s.ask_help(note, "add a due date", "alice").unwrap();
    assert_eq!(mac.s.help_request(note).unwrap().unwrap().answer, "");
    mac.s.cancel_help(note).unwrap();
    assert!(mac.s.open_requests(10).unwrap().is_empty());
    assert!(mac.s.ask_help(note, "   ", "alice").is_err());
    let item = mac.s.create(LastIn(note), "an item").unwrap();
    assert!(mac.s.ask_help(item, "help", "alice").is_err(), "only a note has a request");

    // A note in the trash is not in the list of open requests.
    mac.s.ask_help(other, "sort this", "alice").unwrap();
    assert_eq!(mac.s.open_requests(10).unwrap(), vec![other]);
    mac.s.move_to(other, LastIn(ItemId::TRASH)).unwrap();
    assert!(mac.s.open_requests(10).unwrap().is_empty());
}

#[test]
fn a_cancel_and_a_take_at_the_same_time_agree_on_both_stores() {
    let dir = tempfile::tempdir().unwrap();
    let mut mac = Dev::new(dir.path(), "mac.db", 1, 1_000_000);
    let mut server = Dev::new(dir.path(), "server.db", 2, 1_000_000);
    let note = mac.s.create(LastIn(ItemId::ROOT), "Note").unwrap();
    mac.s.ask_help(note, "summarize", "alice").unwrap();
    let (mut up, mut down) = (0, 0);
    send(&mut mac.s, &mut server.s, note, &mut up);
    server.s.take_help(note, "Claude").unwrap();
    mac.s.cancel_help(note).unwrap();
    send(&mut mac.s, &mut server.s, note, &mut up);
    send(&mut server.s, &mut mac.s, note, &mut down);
    let (a, b) = (mac.s.help_request(note).unwrap().unwrap(), server.s.help_request(note).unwrap().unwrap());
    assert_eq!(a, b);
    assert_eq!(mac.s.request_state(note).unwrap(), Some(a.state));
    assert_eq!(server.s.request_state(note).unwrap(), Some(a.state));
}

#[test]
fn a_read_only_note_takes_no_request() {
    let dir = tempfile::tempdir().unwrap();
    let mut mac = Dev::new(dir.path(), "mac.db", 1, 1_000_000);
    let note = mac.s.create(LastIn(ItemId::ROOT), "Shared").unwrap();
    mac.s.set_read_only(note, true).unwrap();
    assert!(matches!(mac.s.ask_help(note, "help", "bob"), Err(chaoz_core::Error::ReadOnly(_))));
}
