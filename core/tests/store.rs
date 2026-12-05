mod common;
use chaoz_core::{Error, ItemId, Position::*, State, Stamp, Store, TextChange};
use common::Dev;

fn texts(s: &Store, ids: &[ItemId]) -> Vec<String> {
    ids.iter().map(|i| s.get(*i).unwrap().text).collect()
}

#[test]
fn positions_put_items_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let b = s.create(LastIn(ItemId::ROOT), "b").unwrap();
    let d = s.create(LastIn(ItemId::ROOT), "d").unwrap();
    let a = s.create(FirstIn(ItemId::ROOT), "a").unwrap();
    let c = s.create(After(b), "c").unwrap();
    let _c2 = s.create(Before(d), "c2").unwrap();
    let kids = s.children(ItemId::ROOT).unwrap();
    assert_eq!(texts(&s, &kids), ["a", "b", "c", "c2", "d"]);
    let x = s.create(LastIn(c), "child").unwrap();
    assert_eq!(s.get(x).unwrap().parent, Some(c));
    s.move_to(a, After(d)).unwrap();
    assert_eq!(texts(&s, &s.children(ItemId::ROOT).unwrap()), ["b", "c", "c2", "d", "a"]);
    s.move_to(a, Before(b)).unwrap();
    assert_eq!(texts(&s, &s.children(ItemId::ROOT).unwrap()), ["a", "b", "c", "c2", "d"]);
}

#[test]
fn a_move_into_itself_and_a_move_of_the_root_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let a = s.create(LastIn(ItemId::ROOT), "a").unwrap();
    let b = s.create(LastIn(a), "b").unwrap();
    assert!(matches!(s.move_to(a, LastIn(b)), Err(Error::Cycle(_))));
    assert!(matches!(s.move_to(a, LastIn(a)), Err(Error::Cycle(_))));
    assert!(matches!(s.move_to(ItemId::ROOT, LastIn(a)), Err(Error::Fixed(_))));
    assert!(matches!(s.move_to(a, After(a)), Err(Error::Position(_))));
    assert_eq!(s.get(b).unwrap().parent, Some(a));
}

#[test]
fn delete_and_restore_through_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let a = s.create(LastIn(ItemId::ROOT), "a").unwrap();
    let b = s.create(LastIn(ItemId::ROOT), "b").unwrap();
    let c = s.create(LastIn(ItemId::ROOT), "c").unwrap();
    let b1 = s.create(LastIn(b), "b1").unwrap();
    s.delete(b).unwrap();
    assert_eq!(texts(&s, &s.children(ItemId::ROOT).unwrap()), ["a", "c"]);
    assert!(s.in_trash(b).unwrap() && s.in_trash(b1).unwrap());
    assert!(matches!(s.restore(b1), Err(Error::Position(_))));
    s.restore(b).unwrap();
    assert_eq!(texts(&s, &s.children(ItemId::ROOT).unwrap()), ["a", "b", "c"]);
    assert!(!s.in_trash(b1).unwrap());
    // The old parent is in the trash: the item goes to the end of the root.
    s.move_to(b1, LastIn(a)).unwrap();
    s.delete(b1).unwrap();
    s.delete(a).unwrap();
    s.restore(b1).unwrap();
    assert_eq!(texts(&s, &s.children(ItemId::ROOT).unwrap()), ["b", "c", "b1"]);
    assert_eq!(s.get(c).unwrap().text, "c");
}

#[test]
fn text_splices_use_utf16_offsets() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let id = s.create(LastIn(ItemId::ROOT), "a😀b").unwrap();
    // "a" is 1 unit, the emoji is 2 units.
    s.save_text(id, TextChange::Splice { at: 3, delete: 1, insert: "c" }).unwrap();
    assert_eq!(s.get(id).unwrap().text, "a😀c");
    s.save_text(id, TextChange::Splice { at: 1, delete: 2, insert: "" }).unwrap();
    assert_eq!(s.get(id).unwrap().text, "ac");
    assert!(matches!(s.save_text(id, TextChange::Splice { at: 3, delete: 0, insert: "x" }), Err(Error::Position(_))));
    s.save_text(id, TextChange::Replace("new text")).unwrap();
    assert_eq!(s.get(id).unwrap().text, "new text");
}

#[test]
fn text_survives_a_restart_and_the_compaction() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.db");
    let id;
    let mut expect = String::from("start");
    {
        let mut s = Store::open(&path).unwrap();
        id = s.create(LastIn(ItemId::ROOT), "start").unwrap();
        for i in 0..100 {
            let w = format!(" w{i}");
            let at = expect.encode_utf16().count();
            s.save_text(id, TextChange::Splice { at, delete: 0, insert: &w }).unwrap();
            expect.push_str(&w);
        }
        assert_eq!(s.get(id).unwrap().text, expect);
    }
    let mut s = Store::open(&path).unwrap();
    assert_eq!(s.get(id).unwrap().text, expect);
    s.save_text(id, TextChange::Splice { at: 0, delete: 5, insert: "begin" }).unwrap();
    assert!(s.get(id).unwrap().text.starts_with("begin w0 w1"));
}

#[test]
fn a_failed_batch_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let a = s.create(LastIn(ItemId::ROOT), "a").unwrap();
    let r: chaoz_core::Result<()> = s.batch(|s| {
        s.save_text(a, TextChange::Replace("changed"))?;
        s.create(LastIn(a), "child")?;
        Err(Error::Position("stop"))
    });
    assert!(r.is_err());
    assert_eq!(s.get(a).unwrap().text, "a");
    assert!(s.children(a).unwrap().is_empty());
    s.save_text(a, TextChange::Replace("after")).unwrap();
    assert_eq!(s.get(a).unwrap().text, "after");
}

#[test]
fn the_newest_state_wins() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Dev::new(dir.path(), "a.db", 5, 1_000_000);
    let id = d.s.create(LastIn(ItemId::ROOT), "task").unwrap();
    d.tick(10);
    d.s.set_state(id, State::Open).unwrap();
    let (_, open) = d.s.state_of(id).unwrap();
    let older = Stamp { ts: open.ts - 1, dev: 99 };
    assert!(!d.s.merge_state(id, State::Done, older).unwrap());
    assert_eq!(d.s.state_of(id).unwrap().0, State::Open);
    let same_ts_higher_dev = Stamp { ts: open.ts, dev: 6 };
    assert!(d.s.merge_state(id, State::Done, same_ts_higher_dev).unwrap());
    assert_eq!(d.s.state_of(id).unwrap().0, State::Done);
    // The clock observed the remote stamp: a new local change is newer.
    d.s.set_state(id, State::Open).unwrap();
    assert!(d.s.state_of(id).unwrap().1 > same_ts_higher_dev);
    let far = Stamp { ts: (1_000_000 + 10 + chaoz_core::MAX_AHEAD_MS + 1_000) << 16, dev: 1 };
    assert!(matches!(d.s.merge_state(id, State::Done, far), Err(Error::ClockAhead { .. })));
}

#[test]
fn the_subtree_comes_depth_first_in_the_order_of_the_outline() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let note = s.create(LastIn(ItemId::ROOT), "note").unwrap();
    let a = s.create(LastIn(note), "a").unwrap();
    let b = s.create(LastIn(note), "b").unwrap();
    let a1 = s.create(LastIn(a), "a1").unwrap();
    let a2 = s.create(LastIn(a), "a2").unwrap();
    s.create(LastIn(a2), "a2x").unwrap();
    s.create(FirstIn(note), "first").unwrap();
    s.create(LastIn(ItemId::ROOT), "other note").unwrap();
    let t = s.subtree(note).unwrap();
    let texts: Vec<&str> = t.iter().map(|(_, _, t, _)| t.as_str()).collect();
    assert_eq!(texts, ["first", "a", "a1", "a2", "a2x", "b"]);
    assert_eq!(t[1].1, note);
    assert_eq!(t[2].1, a);
    assert_eq!(t[4].1, a2);
    assert_eq!(t[5].0, b);
    assert!(s.subtree(b).unwrap().is_empty());
    s.set_state(a1, State::Done).unwrap();
    assert_eq!(s.subtree(note).unwrap()[2].3, State::Done, "the task state comes with the item");
    assert_eq!(s.subtree(note).unwrap()[1].3, State::None);
}
