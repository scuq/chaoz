//! F037: the app and `chaoz mcp` open the same store file at the same time, with the same device
//! id. Each write of one shows in the other, and no change of one gets lost in the other.
use chaoz_core::{ItemId, Position::*, State, Store, TextChange};

#[test]
fn two_handles_of_one_store_file_lose_no_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let mut app = Store::open(&path).unwrap();
    let note = app.create(LastIn(ItemId::ROOT), "Board").unwrap();
    app.save_text(note, TextChange::Replace("Board\n\nfirst")).unwrap();
    let mut agent = Store::open(&path).unwrap();
    // Both handles have the document of the note in memory.
    assert_eq!(agent.text_version(note).unwrap(), app.text_version(note).unwrap());

    agent.save_text(note, TextChange::Replace("Board\n\nfirst\nagent")).unwrap();
    app.save_text(note, TextChange::Splice { at: 0, delete: 0, insert: "# " }).unwrap();
    agent.save_text(note, TextChange::Splice { at: 0, delete: 0, insert: "!" }).unwrap();
    for _ in 0..50 {
        let a = app.create(LastIn(note), "from the app").unwrap();
        let b = agent.create(LastIn(note), "from the agent").unwrap();
        app.set_state(b, State::Open).unwrap();
        agent.move_to(a, LastIn(b)).unwrap();
    }

    // A third handle reads the file with no cache: it agrees with both.
    let mut fresh = Store::open(&path).unwrap();
    let text = fresh.get(note).unwrap().text;
    assert_eq!(text, "!# Board\n\nfirst\nagent");
    for s in [&mut app, &mut agent] {
        s.save_text(note, TextChange::Splice { at: 0, delete: 0, insert: "" }).unwrap();
        assert_eq!(s.get(note).unwrap().text, text);
        assert_eq!(s.subtree(note).unwrap(), fresh.subtree(note).unwrap());
        assert_eq!(s.text_version(note).unwrap(), fresh.text_version(note).unwrap());
    }
    assert_eq!(fresh.subtree(note).unwrap().len(), 100);
}
