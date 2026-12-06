//! The benchmarks of the budgets of principle 1 (F005), on a store of 1,000,000 items.
//!
//! cargo run --release -p chaoz-bench [-- --items N] [--scale F] [--rebuild] [--app PATH]
//!
//! `--app PATH` also measures the cold start of the app binary at PATH (F009).
//!
//! The first run generates the store once (minutes) in target/bench/. Each run works on a copy.
//! The command exits with status 1 if the p99 of a benchmark is above its budget.
//! `--scale 0.01` multiplies each budget by 0.01, to show that a slow result fails the command.
//!
//! The benchmarks here measure the core. The editor benchmarks (typing, open in the editor) come
//! with F006, and the cold start of the app with F009.

use chaoz_core::{Error, ItemId, Position, Search, SearchOptions, Store, TextChange};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// Change this when the generated store changes, so that old stores are generated again.
const GENERATOR: u32 = 5;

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

    /// Text in paragraphs of about 60 words, with one paragraph of `long` words in the middle.
    fn note(&self, rng: &mut StdRng, words: usize, long: usize) -> String {
        let mut t = String::new();
        let mut n = 0;
        let mut long_done = long == 0;
        while n < words {
            let len = if !long_done && n >= words / 2 {
                long_done = true;
                long
            } else {
                60
            };
            t.push_str(&self.text(rng, len));
            t.push_str("\n\n");
            n += len;
        }
        t
    }
}

/// The ids that the benchmarks need, kept next to the generated store.
struct Meta {
    big: ItemId,
    outline: ItemId,
    outline_items: Vec<ItemId>,
}

fn generate(path: &Path, n: usize) -> Meta {
    let _ = std::fs::remove_file(path);
    let mut s = Store::open(path).unwrap();
    let mut rng = StdRng::seed_from_u64(9);
    let w = Words::new(&mut rng);
    let mut ids: Vec<ItemId> = Vec::with_capacity(n);
    let t = Instant::now();
    while ids.len() < n {
        s.batch(|s| {
            for _ in 0..10_000.min(n - ids.len()) {
                let parent =
                    if ids.is_empty() || rng.random_bool(0.01) { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
                // The size distribution of ADR-001.
                let r: f64 = rng.random();
                let len = if r < 0.9 {
                    rng.random_range(3..=20)
                } else if r < 0.999 {
                    rng.random_range(80..=400)
                } else {
                    rng.random_range(3_000..=20_000)
                };
                let text = if len > 1_000 { w.note(&mut rng, len, 0) } else { w.text(&mut rng, len) };
                ids.push(s.create(Position::LastIn(parent), &text)?);
            }
            Ok(())
        })
        .unwrap();
        if ids.len().is_multiple_of(100_000) {
            eprintln!("  {} items, {:.0} s", ids.len(), t.elapsed().as_secs_f64());
        }
    }
    // A note of 100,000 words with a paragraph of 2,000 words (ADR-006), and an outline of 10,000 items.
    let big = s.create(Position::LastIn(ItemId::ROOT), &w.note(&mut rng, 100_000, 2_000)).unwrap();
    let outline = s.create(Position::LastIn(ItemId::ROOT), "outline").unwrap();
    let mut outline_items = vec![];
    s.batch(|s| {
        for _ in 0..10_000 {
            let parent = if outline_items.is_empty() || rng.random_bool(0.1) {
                outline
            } else {
                outline_items[rng.random_range(outline_items.len().saturating_sub(50)..outline_items.len())]
            };
            outline_items.push(s.create(Position::LastIn(parent), &w.text(&mut rng, 6))?);
        }
        Ok(())
    })
    .unwrap();
    s.optimize().unwrap();
    eprintln!("  generated in {:.0} s", t.elapsed().as_secs_f64());
    Meta { big, outline, outline_items }
}

fn write_meta(path: &Path, m: &Meta) {
    let mut t = format!("generator={GENERATOR}\nbig={}\noutline={}\n", m.big, m.outline);
    for i in &m.outline_items {
        t.push_str(&format!("outline_item={i}\n"));
    }
    std::fs::write(path, t).unwrap();
}

fn read_meta(path: &Path) -> Option<Meta> {
    let t = std::fs::read_to_string(path).ok()?;
    let mut kv: HashMap<&str, Vec<&str>> = HashMap::new();
    for l in t.lines() {
        let (k, v) = l.split_once('=')?;
        kv.entry(k).or_default().push(v);
    }
    if kv.get("generator")?.first()?.parse::<u32>().ok()? != GENERATOR {
        return None;
    }
    Some(Meta {
        big: kv.get("big")?.first()?.parse().ok()?,
        outline: kv.get("outline")?.first()?.parse().ok()?,
        outline_items: kv.get("outline_item")?.iter().map(|s| s.parse().unwrap()).collect(),
    })
}

struct Bench {
    name: &'static str,
    budget_ms: f64,
    samples: Vec<f64>,
}

impl Bench {
    fn new(name: &'static str, budget_ms: f64) -> Bench {
        Bench { name, budget_ms, samples: vec![] }
    }

    fn time<T>(&mut self, f: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let r = f();
        self.samples.push(t.elapsed().as_secs_f64() * 1000.0);
        r
    }

    fn pct(&self, p: f64) -> f64 {
        let mut v = self.samples.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f64 * p).round() as usize]
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let n: usize = arg("--items").map_or(1_000_000, |v| v.parse().expect("--items N"));
    let scale: f64 = arg("--scale").map_or(1.0, |v| v.parse().expect("--scale F"));
    let rebuild = args.iter().any(|a| a == "--rebuild");

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/bench");
    std::fs::create_dir_all(&dir).unwrap();
    let base = dir.join(format!("base-{n}.db"));
    let meta_path = dir.join(format!("base-{n}.meta"));
    let meta = match read_meta(&meta_path).filter(|_| !rebuild && base.exists()) {
        Some(m) => m,
        None => {
            eprintln!("generating a store of {n} items in {} (once)", base.display());
            let m = generate(&base, n);
            write_meta(&meta_path, &m);
            m
        }
    };
    // An open brings the base to the schema of this build (new indexes, once), so that no run
    // measures that. The close writes the log back to the file before the copy.
    // The lengths of the chunks of a store of an older schema, as maintain gives them over time.
    {
        let mut s = Store::open(&base).unwrap();
        let mut filled = 0;
        loop {
            let n = s.fill_lengths(200_000).unwrap();
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled > 0 {
            eprintln!("gave {filled} chunks their length (once)");
        }
    }
    let run = dir.join("run.db");
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", run.display()));
    }
    std::fs::copy(&base, &run).unwrap();

    let mut rng = StdRng::seed_from_u64(1);
    let mut benches = vec![];

    // Core part of the cold start: open the store and list the recent items (budget 300 ms).
    let mut b = Bench::new("open the store and list recent items (core part of the cold start)", 300.0);
    for _ in 0..5 {
        b.time(|| {
            let s = Store::open(&run).unwrap();
            s.recent(50).unwrap();
        });
    }
    benches.push(b);

    let mut s = Store::open(&run).unwrap();
    let mut b = Bench::new("read the text of a note of 100,000 words (core part of open)", 50.0);
    for _ in 0..20 {
        b.time(|| s.get(meta.big).unwrap());
    }
    benches.push(b);

    // Search after each key press (budget 50 ms), for words of each frequency.
    let w = Words::new(&mut StdRng::seed_from_u64(9));
    let mut queries: Vec<String> = vec![];
    for word in [&w.v[0], &w.v[1], &w.v[300], &w.v[40_000]] {
        queries.extend((1..=word.len()).map(|k| word[..k].to_string()));
        queries.push(format!("{word} "));
    }
    queries.push(format!("{} {} ", w.v[0], w.v[300]));
    queries.push(format!("{} {}", w.v[0], &w.v[1][..2]));
    queries.push(format!("\"{} {}\"", w.v[0], w.v[1]));
    let mut b = Bench::new("search after a key press", 50.0);
    for q in &queries {
        for _ in 0..3 {
            b.time(|| s.search(q, SearchOptions::default()).unwrap());
        }
    }
    benches.push(b);

    // A structure command in an outline of 10,000 items (budget 16 ms): indent and move.
    let mut b = Bench::new("structure command in an outline of 10,000 items", 16.0);
    let items = &meta.outline_items;
    while b.samples.len() < 1_000 {
        let item = items[rng.random_range(0..items.len())];
        let pos = match rng.random_range(0..3) {
            0 => Position::LastIn(items[rng.random_range(0..items.len())]),
            1 => Position::After(items[rng.random_range(0..items.len())]),
            _ => Position::LastIn(meta.outline),
        };
        let t = Instant::now();
        match s.move_to(item, pos) {
            Ok(()) => b.samples.push(t.elapsed().as_secs_f64() * 1000.0),
            Err(Error::Cycle(_)) => {}
            Err(e) => panic!("{e}"),
        }
    }
    benches.push(b);

    // Save (budget 10 ms). The app calls maintain when the user pauses (ADR-013): here after
    // each 20 saves, outside the time.
    let mut b = Bench::new("save a change of a random item", 10.0);
    // Random items: the first match of random words of middle frequency.
    let mut sample_ids = vec![];
    for _ in 0..2_000 {
        let word = format!("{} ", w.v[rng.random_range(100..20_000)]);
        if let Some(h) = s.search(&word, SearchOptions { limit: 1, ..Default::default() }).unwrap().first() {
            sample_ids.push(h.item);
        }
        if sample_ids.len() >= 1_000 {
            break;
        }
    }
    for (k, id) in sample_ids.iter().enumerate() {
        if k % 20 == 19 {
            s.maintain().unwrap();
        }
        b.time(|| s.save_text(*id, TextChange::Splice { at: 0, delete: 0, insert: "new " }).unwrap());
    }
    benches.push(b);

    let mut b = Bench::new("save a change in a note of 100,000 words", 10.0);
    let len = s.get(meta.big).unwrap().text.encode_utf16().count();
    for k in 0..200 {
        if k % 20 == 19 {
            s.maintain().unwrap();
        }
        b.time(|| s.save_text(meta.big, TextChange::Splice { at: len / 2 + k, delete: 0, insert: "x" }).unwrap());
    }
    benches.push(b);
    drop(s);

    // Cold start of the app until the user can type (F009, budget 300 ms). The app prints
    // startup_ms and quits. The first launch after a build is not counted: macOS checks a new
    // binary once.
    if let Some(app) = arg("--app") {
        let mut b = Bench::new("cold start of the app until the user can type", 300.0);
        for k in 0..6 {
            let out = std::process::Command::new(&app)
                .env("CHAOZ_STORE", &run)
                .env("CHAOZ_STARTUP", "1")
                .output()
                .expect("--app PATH: the app binary");
            let text = String::from_utf8_lossy(&out.stdout);
            let ms: f64 = text
                .lines()
                .find_map(|l| l.strip_prefix("startup_ms="))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or_else(|| panic!("the app printed no startup_ms: {text}"));
            if k > 0 {
                b.samples.push(ms);
            }
        }
        benches.push(b);
    }

    // Report.
    println!("\nStore of {n} items. The gate is the p99 of each benchmark.\n");
    println!("{:<68} {:>9} {:>9} {:>9} {:>9}  result", "benchmark", "median", "p99", "max", "budget");
    let mut failed = 0;
    for b in &benches {
        let budget = b.budget_ms * scale;
        let ok = b.pct(0.99) <= budget;
        if !ok {
            failed += 1;
        }
        println!(
            "{:<68} {:>7.2}ms {:>7.2}ms {:>7.2}ms {:>7.1}ms  {}",
            b.name,
            b.pct(0.5),
            b.pct(0.99),
            b.pct(1.0),
            budget,
            if ok { "pass" } else { "FAIL" }
        );
    }
    if failed > 0 {
        println!("\n{failed} benchmark(s) broke the budget.");
        ExitCode::FAILURE
    } else {
        println!("\nAll budgets pass.");
        ExitCode::SUCCESS
    }
}
