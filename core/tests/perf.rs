//! Budgets of F001 on a store of 1,000,000 items. Slow: run it in release mode.
//! cargo test --release -p chaoz-core --test perf -- --ignored --nocapture
use chaoz_core::{Error, ItemId, Position, Store, TextChange};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::time::Instant;

fn words(rng: &mut StdRng, n: usize) -> String {
    (0..n)
        .map(|_| (0..rng.random_range(2..9)).map(|_| (b'a' + rng.random_range(0..26u8)) as char).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * p) as usize]
}

#[test]
#[ignore]
fn one_million_items() {
    let n: usize = std::env::var("ITEMS").map(|v| v.parse().unwrap()).unwrap_or(1_000_000);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perf.db");
    let mut s = Store::open(&path).unwrap();
    let mut rng = StdRng::seed_from_u64(9);
    let mut ids: Vec<ItemId> = Vec::with_capacity(n);
    let t = Instant::now();
    while ids.len() < n {
        s.batch(|s| {
            for _ in 0..10_000.min(n - ids.len()) {
                let parent = if ids.is_empty() || rng.random_bool(0.01) { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
                let len = if rng.random_bool(0.9) { rng.random_range(3..20) } else { rng.random_range(80..400) };
                ids.push(s.create(Position::LastIn(parent), &words(&mut rng, len))?);
            }
            Ok(())
        })
        .unwrap();
    }
    let big = s.create(Position::LastIn(ItemId::ROOT), &{
        let mut t = String::new();
        for _ in 0..1_700 {
            t.push_str(&words(&mut rng, 60));
            t.push('\n');
        }
        t
    }).unwrap();
    s.optimize().unwrap();
    println!("built {n} items and one note of 102,000 words in {:.0} s, file {:.0} MB", t.elapsed().as_secs_f64(), std::fs::metadata(&path).unwrap().len() as f64 / 1e6);

    let mut moves = vec![];
    while moves.len() < 1_000 {
        let item = ids[rng.random_range(0..ids.len())];
        let pos = if rng.random_bool(0.2) { Position::LastIn(ItemId::ROOT) } else { Position::After(ids[rng.random_range(0..ids.len())]) };
        let t = Instant::now();
        match s.move_to(item, pos) {
            Ok(()) => moves.push(t.elapsed().as_secs_f64() * 1000.0),
            Err(Error::Cycle(_)) => {}
            Err(e) => panic!("{e}"),
        }
    }
    let mut saves = vec![];
    for _ in 0..1_000 {
        let item = ids[rng.random_range(0..ids.len())];
        let t = Instant::now();
        s.save_text(item, TextChange::Splice { at: 0, delete: 0, insert: "new " }).unwrap();
        saves.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let mut big_saves = vec![];
    let len = s.get(big).unwrap().text.encode_utf16().count();
    for k in 0..200 {
        let t = Instant::now();
        s.save_text(big, TextChange::Splice { at: len / 2 + k, delete: 0, insert: "x" }).unwrap();
        big_saves.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let top = |v: &mut Vec<f64>| { let mut c = v.clone(); c.sort_by(|a, b| b.partial_cmp(a).unwrap()); c.truncate(5); c };
    println!("slowest moves {:.1?}, saves {:.1?}, saves in the long note {:.1?}", top(&mut moves), top(&mut saves), top(&mut big_saves));
    let (m50, m99, mmax) = (pct(&mut moves, 0.5), pct(&mut moves, 0.99), pct(&mut moves, 1.0));
    let (s50, s99, smax) = (pct(&mut saves, 0.5), pct(&mut saves, 0.99), pct(&mut saves, 1.0));
    let (b50, b99, bmax) = (pct(&mut big_saves, 0.5), pct(&mut big_saves, 0.99), pct(&mut big_saves, 1.0));
    println!("move: median {m50:.3} ms, p99 {m99:.3} ms, max {mmax:.3} ms (budget 16 ms)");
    println!("save of a random item: median {s50:.3} ms, p99 {s99:.3} ms, max {smax:.3} ms (budget 10 ms)");
    println!("save in the note of 102,000 words: median {b50:.3} ms, p99 {b99:.3} ms, max {bmax:.3} ms (budget 10 ms)");
    assert!(mmax < 16.0);
    assert!(smax < 10.0);
    assert!(bmax < 10.0);
}
