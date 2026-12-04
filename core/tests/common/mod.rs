#![allow(dead_code)]
use chaoz_core::{Clock, ItemId, Options, Store};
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
        let s = Store::open_with(dir.join(name), Options { device: Some(device << 1), clock: Some(clock) }).unwrap();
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
