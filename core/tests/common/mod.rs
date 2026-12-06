#![allow(dead_code)]
use chaoz_core::{Clock, Error, ItemId, Options, Position, Store};
use rand::Rng;
use rand::rngs::StdRng;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// A store with a wall clock that the test sets.
pub struct Dev {
    pub s: Store,
    pub t: Arc<AtomicU64>,
}

impl Dev {
    pub fn new(dir: &Path, name: &str, device: u64, start_ms: u64) -> Dev {
        let t = Arc::new(AtomicU64::new(start_ms));
        let c = t.clone();
        let clock: Clock = Box::new(move || c.load(Ordering::SeqCst));
        let s = Store::open_with(dir.join(name), Options { device: Some(device << 1), clock: Some(clock), ..Options::default() }).unwrap();
        assert_eq!(s.device(), device);
        Dev { s, t }
    }

    pub fn set_ms(&self, ms: u64) {
        self.t.store(ms, Ordering::SeqCst);
    }

    pub fn tick(&self, ms: u64) {
        self.t.fetch_add(ms, Ordering::SeqCst);
    }
}

/// Each item reaches the root, the trash, or is the root or the trash: the tree has no cycle.
pub fn assert_acyclic(s: &Store) {
    let dump = s.tree_dump().unwrap();
    let parent: HashMap<ItemId, Option<ItemId>> = dump.iter().map(|(i, p, _)| (*i, *p)).collect();
    for (id, _, _) in &dump {
        let mut cur = *id;
        let mut steps = 0;
        while let Some(Some(p)) = parent.get(&cur) {
            cur = *p;
            steps += 1;
            assert!(steps <= parent.len(), "cycle at {id}");
        }
        assert!(cur.is_fixed(), "{id} is not below the root or the trash");
    }
}

/// Random creates, moves, deletes, and restores on one device. At the step `k` of a pair the
/// device moves one item of the pair below the other: two devices with the two directions make
/// a cycle when both moves apply.
pub fn random_moves(d: &mut Dev, ids: &mut Vec<ItemId>, n: usize, pairs: &[(usize, ItemId, ItemId)], first: bool, rng: &mut StdRng) {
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
