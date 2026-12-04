//! Budgets of F001 on a store of 1,000,000 items. Slow: run it in release mode.
//! cargo test --release -p chaoz-core --test perf -- --ignored --nocapture
use chaoz_core::{Error, ItemId, Position, Search, SearchOptions, Store, TextChange};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::time::Instant;

/// A vocabulary of 50,000 words with a Zipf distribution, as in natural text.
struct Words {
    v: Vec<String>,
    cum: Vec<f64>,
}

impl Words {
    fn new(rng: &mut StdRng) -> Words {
        let mut seen = std::collections::HashSet::new();
        let mut v = Vec::new();
        while v.len() < 50_000 {
            let w: String = (0..rng.random_range(3..9)).map(|_| (b'a' + rng.random_range(0..26u8)) as char).collect();
            if seen.insert(w.clone()) {
                v.push(w);
            }
        }
        let mut cum = Vec::with_capacity(v.len());
        let mut t = 0.0;
        for r in 0..v.len() {
            t += 1.0 / (r as f64 + 1.0);
            cum.push(t);
        }
        Words { v, cum }
    }

    fn text(&self, rng: &mut StdRng, n: usize) -> String {
        let total = *self.cum.last().unwrap();
        (0..n)
            .map(|_| {
                let x = rng.random::<f64>() * total;
                self.v[self.cum.partition_point(|&c| c < x).min(self.v.len() - 1)].as_str()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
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
    let w = Words::new(&mut rng);
    let mut ids: Vec<ItemId> = Vec::with_capacity(n);
    let t = Instant::now();
    while ids.len() < n {
        s.batch(|s| {
            for _ in 0..10_000.min(n - ids.len()) {
                let parent = if ids.is_empty() || rng.random_bool(0.01) { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
                let len = if rng.random_bool(0.9) { rng.random_range(3..20) } else { rng.random_range(80..400) };
                ids.push(s.create(Position::LastIn(parent), &w.text(&mut rng, len))?);
            }
            Ok(())
        })
        .unwrap();
    }
    let big = s.create(Position::LastIn(ItemId::ROOT), &{
        let mut t = String::new();
        for _ in 0..1_700 {
            t.push_str(&w.text(&mut rng, 60));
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
        // The app calls maintain when the user pauses (ADR-013); here after each 20 saves.
        if k % 20 == 19 {
            s.maintain().unwrap();
        }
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
    // Search: each key press of a query, and queries with very many matches.
    let common = w.v[0].clone();
    let mid = w.v[300].clone();
    let rare = w.v[40_000].clone();
    let mut queries: Vec<String> = (1..=common.len()).map(|n| common[..n].to_string()).collect();
    queries.push(format!("{common} "));
    queries.extend((1..=mid.len()).map(|n| mid[..n].to_string()));
    queries.push(format!("{mid} "));
    queries.push(format!("{rare} "));
    queries.push(format!("{common} {mid} "));
    queries.push(format!("{common} {}", &w.v[1][..2]));
    queries.push(format!("\"{} {}\"", w.v[0], w.v[1]));
    let mut worst = 0.0f64;
    for q in &queries {
        let t = Instant::now();
        let hits = s.search(q, SearchOptions::default()).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(ms);
        println!("search {q:>24}: {ms:7.2} ms, {} items", hits.len());
    }
    println!("search: slowest {worst:.2} ms (budget 50 ms)");
    assert!(worst < 50.0);
    assert!(mmax < 16.0);
    assert!(smax < 10.0);
    assert!(bmax < 10.0);
}
