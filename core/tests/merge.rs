//! Two simulated devices change the same store offline and merge (ADR-004).
mod common;
use chaoz_core::{Error, ItemId, MoveOp, Position, TextChange};
use common::{Dev, assert_acyclic};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

const BASE_MS: u64 = 1_000_000;
const SPLIT_MS: u64 = 2_000_000;

fn random_moves(d: &mut Dev, ids: &mut Vec<ItemId>, n: usize, pairs: &[(usize, ItemId, ItemId)], first: bool, rng: &mut StdRng) {
    for k in 0..n {
        d.tick(rng.random_range(1..4));
        if let Some(&(_, x, y)) = pairs.iter().find(|p| p.0 == k) {
            // A moves x under y, B moves y under x: both are valid offline.
            let (a, b) = if first { (x, y) } else { (y, x) };
            match d.s.move_to(a, Position::LastIn(b)) {
                Ok(()) | Err(Error::Cycle(_)) => {}
                Err(e) => panic!("{e}"),
            }
            continue;
        }
        let r: f64 = rng.random();
        let item = ids[rng.random_range(0..ids.len())];
        let res = if r < 0.08 {
            let parent = ids[rng.random_range(0..ids.len())];
            d.s.create(Position::LastIn(parent), "new").map(|id| ids.push(id))
        } else if r < 0.14 {
            d.s.delete(item)
        } else if r < 0.18 {
            d.s.restore(item)
        } else if r < 0.6 {
            let target = ids[rng.random_range(0..ids.len())];
            d.s.move_to(item, Position::After(target))
        } else {
            let target = if rng.random_bool(0.1) { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
            d.s.move_to(item, Position::LastIn(target))
        };
        match res {
            Ok(()) | Err(Error::Cycle(_)) | Err(Error::Position(_)) => {}
            Err(e) => panic!("{e}"),
        }
    }
}

#[test]
fn interleaved_moves_of_two_devices_give_the_same_tree_as_a_reference() {
    let dir = tempfile::tempdir().unwrap();
    let mut rng = StdRng::seed_from_u64(11);
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut b = Dev::new(dir.path(), "b.db", 2, BASE_MS);

    // The base tree on device A, then device B receives it.
    let mut ids: Vec<ItemId> = vec![];
    for _ in 0..600 {
        a.tick(1);
        let parent = if ids.is_empty() || rng.random_bool(0.05) { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
        ids.push(a.s.create(Position::LastIn(parent), "base").unwrap());
    }
    b.s.apply_moves(&a.s.moves_since(0).unwrap()).unwrap();
    assert_eq!(a.s.tree_dump().unwrap(), b.s.tree_dump().unwrap());

    // Pairs that make a cycle when both moves apply: neither item is below the other.
    let mut pairs = vec![];
    while pairs.len() < 40 {
        let (x, y) = (ids[rng.random_range(0..ids.len())], ids[rng.random_range(0..ids.len())]);
        if x == y {
            continue;
        }
        let below = |s: &chaoz_core::Store, anc: ItemId, mut n: ItemId| {
            while let Some(p) = s.get(n).unwrap().parent {
                if p == anc {
                    return true;
                }
                n = p;
            }
            false
        };
        if !below(&a.s, x, y) && !below(&a.s, y, x) {
            pairs.push((rng.random_range(0..800), x, y));
        }
    }

    // Offline: both devices change the tree with clocks that interleave.
    a.set_ms(SPLIT_MS);
    b.set_ms(SPLIT_MS);
    let split = SPLIT_MS << 16;
    let mut ids_b = ids.clone();
    random_moves(&mut a, &mut ids, 800, &pairs, true, &mut StdRng::seed_from_u64(1));
    random_moves(&mut b, &mut ids_b, 800, &pairs, false, &mut StdRng::seed_from_u64(2));

    let from_a = a.s.moves_since(split).unwrap();
    let from_b = b.s.moves_since(split).unwrap();
    let ra = a.s.apply_moves(&from_b).unwrap();
    let rb = b.s.apply_moves(&from_a).unwrap();
    assert_eq!(ra.received, from_b.len());
    assert!(ra.redone > 0 && rb.redone > 0);
    assert!(ra.skipped > 0, "the cycle pairs must make skipped moves");
    assert_eq!(ra.skipped, rb.skipped);

    // A reference device gets all operations at once and applies them in order.
    let reference = Dev::new(dir.path(), "r.db", 3, SPLIT_MS + 10_000);
    let mut r = reference;
    let mut all: Vec<MoveOp> = a.s.moves_since(0).unwrap();
    all.extend(b.s.moves_since(0).unwrap());
    r.s.apply_moves(&all).unwrap();

    let ta = a.s.tree_dump().unwrap();
    assert_eq!(ta, b.s.tree_dump().unwrap());
    assert_eq!(ta, r.s.tree_dump().unwrap());
    assert_acyclic(&a.s);

    // Sending the same operations again changes nothing.
    assert_eq!(a.s.apply_moves(&from_b).unwrap().received, 0);

    // A late move from a third device that was offline since before the split.
    let mut late = Dev::new(dir.path(), "late.db", 4, BASE_MS + 5_000);
    late.s.apply_moves(&a.s.moves_since(0).unwrap().into_iter().filter(|o| o.stamp.ts < split).collect::<Vec<_>>()).unwrap();
    late.set_ms(BASE_MS + 5_000);
    let late_ts_before = late.s.last_ts();
    late.s.move_to(ids[10], Position::LastIn(ItemId::ROOT)).unwrap();
    let late_ops = late.s.moves_since(late_ts_before + 1).unwrap();
    assert_eq!(late_ops.len(), 1);
    assert!(late_ops[0].stamp.ts < split);
    let r_late = a.s.apply_moves(&late_ops).unwrap();
    assert!(r_late.redone >= from_a.len() + from_b.len());
    b.s.apply_moves(&late_ops).unwrap();
    r.s.apply_moves(&late_ops).unwrap();
    let ta = a.s.tree_dump().unwrap();
    assert_eq!(ta, b.s.tree_dump().unwrap());
    assert_eq!(ta, r.s.tree_dump().unwrap());
    assert_acyclic(&a.s);
    let _ = &mut late;
}

#[test]
fn a_move_from_a_clock_far_ahead_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut fast = Dev::new(dir.path(), "f.db", 2, BASE_MS + chaoz_core::MAX_AHEAD_MS + 5_000);
    fast.s.create(Position::LastIn(ItemId::ROOT), "from the future").unwrap();
    let before = a.s.tree_dump().unwrap();
    let r = a.s.apply_moves(&fast.s.moves_since(0).unwrap());
    assert!(matches!(r, Err(Error::ClockAhead { .. })));
    assert_eq!(a.s.tree_dump().unwrap(), before);
    let _ = &mut fast;
}

#[test]
fn concurrent_text_edits_merge_with_no_lost_word() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Dev::new(dir.path(), "a.db", 1, BASE_MS);
    let mut b = Dev::new(dir.path(), "b.db", 2, BASE_MS);
    let base: String = (0..2_000).map(|i| format!("word{i} ")).collect();
    let id = a.s.create(Position::LastIn(ItemId::ROOT), &base).unwrap();
    b.s.apply_moves(&a.s.moves_since(0).unwrap()).unwrap();
    b.s.import_text(id, &a.s.text_updates(id, &[]).unwrap()).unwrap();
    assert_eq!(b.s.get(id).unwrap().text, base);
    let v = a.s.text_version(id).unwrap();

    let mut rng = StdRng::seed_from_u64(5);
    let mut markers = vec![];
    for (d, tag) in [(&mut a, "AAA"), (&mut b, "BBB")] {
        for k in 0..300 {
            let len = d.s.get(id).unwrap().text.encode_utf16().count();
            let at = if k % 4 == 0 { rng.random_range(len / 2..len / 2 + 200) } else { rng.random_range(0..len) };
            if rng.random_bool(0.7) {
                let m = format!(" {tag}{k} ");
                d.s.save_text(id, TextChange::Splice { at, delete: 0, insert: &m }).unwrap();
            } else {
                let del = rng.random_range(1..20).min(len - at);
                d.s.save_text(id, TextChange::Splice { at, delete: del, insert: "" }).unwrap();
            }
        }
        let text = d.s.get(id).unwrap().text;
        markers.extend((0..300).map(|k| format!("{tag}{k} ")).filter(|m| text.contains(m.as_str())));
    }
    assert!(markers.len() > 300);

    let ua = a.s.text_updates(id, &v).unwrap();
    let ub = b.s.text_updates(id, &v).unwrap();
    a.s.import_text(id, &ub).unwrap();
    b.s.import_text(id, &ua).unwrap();
    let ta = a.s.get(id).unwrap().text;
    assert_eq!(ta, b.s.get(id).unwrap().text);
    let lost: Vec<_> = markers.iter().filter(|m| !ta.contains(m.as_str())).collect();
    assert!(lost.is_empty(), "lost: {lost:?}");
}
