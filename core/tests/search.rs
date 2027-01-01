use chaoz_core::{ItemId, Order, Position::*, Search, SearchOptions, Store, TextChange};

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path().join("s.db")).unwrap();
    (dir, s)
}

fn found(s: &Store, q: &str) -> Vec<ItemId> {
    s.search(q, SearchOptions::default()).unwrap().into_iter().map(|h| h.item).collect()
}

#[test]
fn a_new_or_changed_item_is_found_at_once() {
    let (_d, mut s) = store();
    let a = s.create(LastIn(ItemId::ROOT), "buy oat milk").unwrap();
    assert_eq!(found(&s, "oat"), [a]);
    s.save_text(a, TextChange::Replace("buy soy milk")).unwrap();
    assert!(found(&s, "oat ").is_empty());
    assert_eq!(found(&s, "soy"), [a]);
}

#[test]
fn prefixes_phrases_and_diacritics() {
    let (_d, mut s) = store();
    let a = s.create(LastIn(ItemId::ROOT), "Café meeting with Zoë").unwrap();
    let b = s.create(LastIn(ItemId::ROOT), "meeting notes").unwrap();
    assert_eq!(found(&s, "ca"), [a]);
    assert!(found(&s, "c").is_empty());
    assert_eq!(found(&s, "cafe "), [a]);
    assert_eq!(found(&s, "zoe"), [a]);
    let mut both = found(&s, "me");
    both.sort();
    let mut expect = vec![a, b];
    expect.sort();
    assert_eq!(both, expect);
    assert_eq!(found(&s, "\"meeting notes\""), [b]);
    assert_eq!(found(&s, "meeting no"), [b]);
    assert!(found(&s, "\"notes meeting\"").is_empty());
}

#[test]
fn the_trash_is_not_in_the_default_results() {
    let (_d, mut s) = store();
    let a = s.create(LastIn(ItemId::ROOT), "parent zebra").unwrap();
    let b = s.create(LastIn(a), "child zebra").unwrap();
    s.delete(a).unwrap();
    assert!(found(&s, "zebra").is_empty());
    let all = s.search("zebra", SearchOptions { include_trash: true, ..Default::default() }).unwrap();
    assert_eq!(all.len(), 2);
    s.restore(a).unwrap();
    let mut f = found(&s, "zebra");
    f.sort();
    let mut e = vec![a, b];
    e.sort();
    assert_eq!(f, e);
}

#[test]
fn an_archived_note_is_not_found() {
    let (_d, mut s) = store();
    let a = s.create(LastIn(ItemId::ROOT), "old okapi").unwrap();
    let b = s.create(LastIn(a), "item okapi").unwrap();
    let c = s.create(LastIn(ItemId::ROOT), "new okapi").unwrap();
    s.set_flag(a, chaoz_core::Flag::Archived, true).unwrap();
    assert_eq!(found(&s, "okapi"), vec![c]);
    let mut all: Vec<ItemId> = s.search("okapi", SearchOptions { include_archived: true, ..Default::default() }).unwrap().into_iter().map(|h| h.item).collect();
    all.sort();
    let mut e = vec![a, b, c];
    e.sort();
    assert_eq!(all, e);
    s.set_flag(a, chaoz_core::Flag::Archived, false).unwrap();
    assert_eq!(found(&s, "okapi").len(), 3);
}

#[test]
fn a_long_note_is_found_once_with_the_position_of_the_match() {
    let (_d, mut s) = store();
    let mut text: String = (0..5_000).map(|i| format!("line {i} 😀 alpha beta\n")).collect();
    text.push_str("the last line has the word kiwi\n");
    let id = s.create(LastIn(ItemId::ROOT), &text).unwrap();
    let hits = s.search("alpha", SearchOptions::default()).unwrap();
    assert_eq!(hits.len(), 1);
    let h = &s.search("kiwi", SearchOptions::default()).unwrap()[0];
    assert_eq!(h.item, id);
    let u: Vec<u16> = s.get(id).unwrap().text.encode_utf16().collect();
    assert_eq!(String::from_utf16(&u[h.position..h.position + h.length]).unwrap(), "kiwi");
    assert_eq!(h.snippet, "the last line has the word kiwi");
    let m: Vec<u16> = h.snippet.encode_utf16().collect();
    assert_eq!(String::from_utf16(&m[h.snippet_match.0..h.snippet_match.0 + h.snippet_match.1]).unwrap(), "kiwi");
}

#[test]
fn newest_order_and_recent_items() {
    let (_d, mut s) = store();
    let ids: Vec<ItemId> = (0..10).map(|i| s.create(LastIn(ItemId::ROOT), &format!("note {i} common")).unwrap()).collect();
    std::thread::sleep(std::time::Duration::from_millis(2));
    s.save_text(ids[3], TextChange::Replace("note 3 common changed")).unwrap();
    let newest = s.search("common", SearchOptions { order: Order::Newest, limit: 3, ..Default::default() }).unwrap();
    assert_eq!(newest.iter().map(|h| h.item).collect::<Vec<_>>(), [ids[3], ids[9], ids[8]]);
    let recent = s.recent(2).unwrap();
    assert_eq!(recent.len(), 2);
    assert!(recent.contains(&ids[3]));
    assert!(found(&s, "").is_empty());
}

#[test]
fn recent_notes_count_the_changes_of_their_items() {
    let (_d, mut s) = store();
    let a = s.create(LastIn(ItemId::ROOT), "note a").unwrap();
    let b = s.create(LastIn(ItemId::ROOT), "note b").unwrap();
    let a1 = s.create(LastIn(a), "item of a").unwrap();
    let a11 = s.create(LastIn(a1), "deeper item of a").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    s.save_text(b, TextChange::Replace("note b changed")).unwrap();
    assert_eq!(s.recent_notes(10).unwrap(), [b, a], "only notes, each once");
    std::thread::sleep(std::time::Duration::from_millis(2));
    s.save_text(a11, TextChange::Replace("deeper item changed")).unwrap();
    assert_eq!(s.recent_notes(10).unwrap(), [a, b], "a change of an item moves its note up");
    s.delete(b).unwrap();
    assert_eq!(s.recent_notes(10).unwrap(), [a], "not the trash");
    assert_eq!(s.recent_notes(1).unwrap(), [a]);
}

/// F092: the search of the user does not find an AI memory note; with include_memory it does.
#[test]
fn an_ai_memory_note_is_not_found_by_the_user() {
    let (_d, mut s) = store();
    let m = s.create(LastIn(ItemId::ROOT), "agents okapi #ai-memory").unwrap();
    let c = s.create(LastIn(ItemId::ROOT), "user okapi").unwrap();
    assert_eq!(found(&s, "okapi"), vec![c]);
    let mut all: Vec<ItemId> = s.search("okapi", SearchOptions { include_memory: true, ..Default::default() }).unwrap().into_iter().map(|h| h.item).collect();
    all.sort();
    let mut e = vec![m, c];
    e.sort();
    assert_eq!(all, e);
}

/// F121: the search of the user does not find a game data note; with include_game it does.
#[test]
fn a_game_data_note_is_not_found_by_the_user() {
    let (_d, mut s) = store();
    let g = s.create(LastIn(ItemId::ROOT), "ring okapi #nyx24/profile").unwrap();
    let c = s.create(LastIn(ItemId::ROOT), "user okapi").unwrap();
    assert_eq!(found(&s, "okapi"), vec![c]);
    let mut all: Vec<ItemId> = s.search("okapi", SearchOptions { include_game: true, ..Default::default() }).unwrap().into_iter().map(|h| h.item).collect();
    all.sort();
    let mut e = vec![g, c];
    e.sort();
    assert_eq!(all, e);
}
