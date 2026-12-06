//! Spike F046: the core of chaoz in a browser.
//!
//! The module runs in a dedicated worker. SQLite keeps its file in the origin private file system
//! (OPFS) through a pool of synchronous access handles. The benchmarks are those of `bench/`,
//! with the clock of the browser.

use chaoz_core::{Error, ItemId, Options, Position, Search, SearchOptions, Store, TextChange};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rsqlite_vfs::transfer::{DbImport, DbTransfer};
use rsqlite_vfs::VfsFilesManager;
use sqlite_wasm_rs::WasmOsCallback;
use sqlite_wasm_vfs::sahpool::{OpfsSAHImportTarget, OpfsSAHPoolCfgBuilder, OpfsSAHPoolUtil, install};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    fn now() -> f64;
}

thread_local! {
    static POOL: RefCell<Option<&'static OpfsSAHPoolUtil>> = const { RefCell::new(None) };
    static IMPORT: RefCell<Option<DbImport<OpfsSAHImportTarget<'static>>>> = const { RefCell::new(None) };
    static STORE: RefCell<Option<Store>> = const { RefCell::new(None) };
}

fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn pool() -> Result<&'static OpfsSAHPoolUtil, JsValue> {
    POOL.with(|p| *p.borrow()).ok_or_else(|| err("call init first"))
}

fn options() -> Options {
    Options {
        clock: Some(Box::new(|| js_sys::Date::now() as u64)),
        // A worker has no threads, and the file system of the pool has no write-ahead log.
        no_checkpoint_thread: true,
        ..Default::default()
    }
}

/// Makes OPFS the file system of SQLite, with the files of the pool in the directory `dir` of
/// the origin. Returns the milliseconds that this took.
#[wasm_bindgen]
pub async fn init(dir: &str) -> Result<f64, JsValue> {
    console_error_panic_hook::set_once();
    let t = now();
    let cfg = OpfsSAHPoolCfgBuilder::new().directory(dir).build();
    let util = install::<WasmOsCallback>(&cfg, true).await.map_err(err)?;
    POOL.with(|p| *p.borrow_mut() = Some(Box::leak(Box::new(util))));
    Ok(now() - t)
}

#[wasm_bindgen]
pub fn has_store(name: &str) -> Result<bool, JsValue> {
    pool()?.contains(name).map_err(err)
}

#[wasm_bindgen]
pub fn remove_store(name: &str) -> Result<bool, JsValue> {
    STORE.with(|s| s.borrow_mut().take());
    for ext in ["-journal", "-wal"] {
        let _ = pool()?.remove(&format!("{name}{ext}"));
    }
    pool()?.remove(name).map_err(err)
}

/// Starts the import of a store file of `size` bytes.
#[wasm_bindgen]
pub fn import_begin(name: &str, size: f64) -> Result<(), JsValue> {
    let import = pool()?.begin_import(name, size as u64).map_err(err)?;
    IMPORT.with(|i| *i.borrow_mut() = Some(import));
    Ok(())
}

#[wasm_bindgen]
pub fn import_chunk(bytes: &[u8]) -> Result<(), JsValue> {
    IMPORT.with(|i| i.borrow_mut().as_mut().ok_or_else(|| err("no import"))?.write(bytes).map_err(err))
}

#[wasm_bindgen]
pub fn import_finish() -> Result<(), JsValue> {
    IMPORT.with(|i| i.borrow_mut().take()).ok_or_else(|| err("no import"))?.finish().map_err(err)
}

/// Opens the store and lists the 50 recent items: the core part of the cold start.
/// Returns the milliseconds and the journal mode that SQLite uses.
#[wasm_bindgen]
pub fn open(name: &str) -> Result<String, JsValue> {
    STORE.with(|s| s.borrow_mut().take());
    let t = now();
    let s = Store::open_with(name, options()).map_err(err)?;
    let n = s.recent(50).map_err(err)?.len();
    let ms = now() - t;
    STORE.with(|c| *c.borrow_mut() = Some(s));
    Ok(format!("open_ms={ms:.2} recent={n}"))
}

/// Makes a small store with `n` items, for a test with no import.
#[wasm_bindgen]
pub fn generate(name: &str, n: usize) -> Result<String, JsValue> {
    remove_store(name)?;
    let mut s = Store::open_with(name, options()).map_err(err)?;
    let mut rng = StdRng::seed_from_u64(9);
    let w = Words::new(&mut rng);
    let mut ids: Vec<ItemId> = vec![];
    while ids.len() < n {
        s.batch(|s| {
            for _ in 0..10_000.min(n - ids.len()) {
                let parent =
                    if ids.is_empty() || rng.random_bool(0.01) { ItemId::ROOT } else { ids[rng.random_range(0..ids.len())] };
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
        .map_err(err)?;
    }
    let big = s.create(Position::LastIn(ItemId::ROOT), &w.note(&mut rng, 100_000, 2_000)).map_err(err)?;
    let outline = s.create(Position::LastIn(ItemId::ROOT), "outline").map_err(err)?;
    let mut items: Vec<ItemId> = vec![];
    s.batch(|s| {
        for _ in 0..10_000 {
            let parent = if items.is_empty() || rng.random_bool(0.1) {
                outline
            } else {
                items[rng.random_range(items.len().saturating_sub(50)..items.len())]
            };
            items.push(s.create(Position::LastIn(parent), &w.text(&mut rng, 6))?);
        }
        Ok(())
    })
    .map_err(err)?;
    s.optimize().map_err(err)?;
    let mut t = format!("generator=5\nbig={big}\noutline={outline}\n");
    for i in &items {
        t.push_str(&format!("outline_item={i}\n"));
    }
    Ok(t)
}

/// The text of an item, for the editor spike.
#[wasm_bindgen]
pub fn text(id: &str) -> Result<String, JsValue> {
    let id: ItemId = id.parse().map_err(|_| err("id"))?;
    STORE.with(|s| Ok(s.borrow().as_ref().ok_or_else(|| err("open first"))?.get(id).map_err(err)?.text))
}

/// A vocabulary of 50,000 words with a Zipf distribution: the same as in `bench/`.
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
        let t = now();
        let r = f();
        self.samples.push(now() - t);
        r
    }

    fn pct(&self, p: f64) -> f64 {
        let mut v = self.samples.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f64 * p).round() as usize]
    }
}

/// Runs the benchmarks of the core from `bench/` on the store `name`. `meta` is the text of the
/// meta file of the generated store. Returns one line of JSON for each benchmark.
#[wasm_bindgen]
pub fn bench(name: &str, meta: &str) -> Result<String, JsValue> {
    STORE.with(|s| s.borrow_mut().take());
    let mut big = None;
    let mut outline = None;
    let mut items: Vec<ItemId> = vec![];
    for l in meta.lines() {
        match l.split_once('=') {
            Some(("big", v)) => big = v.parse().ok(),
            Some(("outline", v)) => outline = v.parse().ok(),
            Some(("outline_item", v)) => items.push(v.parse().map_err(|_| err("meta"))?),
            _ => {}
        }
    }
    let (big, outline): (ItemId, ItemId) = (big.ok_or_else(|| err("meta: big"))?, outline.ok_or_else(|| err("meta: outline"))?);
    let mut rng = StdRng::seed_from_u64(1);
    let mut benches = vec![];

    let mut b = Bench::new("open the store and list recent items (core part of the cold start)", 300.0);
    for _ in 0..5 {
        b.time(|| {
            let s = Store::open_with(name, options()).unwrap();
            s.recent(50).unwrap();
        });
    }
    benches.push(b);

    let mut s = Store::open_with(name, options()).map_err(err)?;
    let mut b = Bench::new("read the text of a note of 100,000 words (core part of open)", 50.0);
    for _ in 0..20 {
        b.time(|| s.get(big).unwrap());
    }
    benches.push(b);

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

    let mut b = Bench::new("structure command in an outline of 10,000 items", 16.0);
    while b.samples.len() < 1_000 {
        let item = items[rng.random_range(0..items.len())];
        let pos = match rng.random_range(0..3) {
            0 => Position::LastIn(items[rng.random_range(0..items.len())]),
            1 => Position::After(items[rng.random_range(0..items.len())]),
            _ => Position::LastIn(outline),
        };
        let t = now();
        match s.move_to(item, pos) {
            Ok(()) => b.samples.push(now() - t),
            Err(Error::Cycle(_)) => {}
            Err(e) => return Err(err(e)),
        }
    }
    benches.push(b);

    let mut b = Bench::new("save a change of a random item", 10.0);
    let mut sample_ids = vec![];
    for _ in 0..2_000 {
        let word = format!("{} ", w.v[rng.random_range(100..20_000)]);
        if let Some(h) = s.search(&word, SearchOptions { limit: 1, ..Default::default() }).map_err(err)?.first() {
            sample_ids.push(h.item);
        }
        if sample_ids.len() >= 1_000 {
            break;
        }
    }
    for (k, id) in sample_ids.iter().enumerate() {
        if k % 20 == 19 {
            s.maintain().map_err(err)?;
        }
        b.time(|| s.save_text(*id, TextChange::Splice { at: 0, delete: 0, insert: "new " }).unwrap());
    }
    benches.push(b);

    let mut b = Bench::new("save a change in a note of 100,000 words", 10.0);
    let len = s.get(big).map_err(err)?.text.encode_utf16().count();
    for k in 0..200 {
        if k % 20 == 19 {
            s.maintain().map_err(err)?;
        }
        b.time(|| s.save_text(big, TextChange::Splice { at: len / 2 + k, delete: 0, insert: "x" }).unwrap());
    }
    benches.push(b);
    drop(s);

    Ok(benches
        .iter()
        .map(|b| {
            format!(
                "{{\"name\":\"{}\",\"median\":{:.3},\"p99\":{:.3},\"max\":{:.3},\"budget\":{},\"n\":{}}}",
                b.name,
                b.pct(0.5),
                b.pct(0.99),
                b.pct(1.0),
                b.budget_ms,
                b.samples.len()
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}
