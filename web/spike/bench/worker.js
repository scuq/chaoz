// Spike F046: the worker that holds the core. It loads the WebAssembly module, makes OPFS the
// file system of SQLite, imports the generated store once, and runs the benchmarks.
import init, * as core from "./pkg/chaoz_spike_core_wasm.js";

const started = performance.now();
const log = (t) => postMessage({ log: t });

onmessage = async (e) => {
  try {
    postMessage({ result: await run(e.data) });
  } catch (err) {
    postMessage({ error: String(err && err.stack ? err.stack : err) });
  }
};

async function run({ mode, name, dir }) {
  const r = { mode, worker_start_ms: started };
  let t = performance.now();
  await init();
  r.wasm_ms = performance.now() - t;
  t = performance.now();
  await core.init(dir);
  r.vfs_ms = performance.now() - t;

  if (mode === "reset") {
    core.remove_store(name);
    return r;
  }
  if (!core.has_store(name)) {
    if (mode === "start") throw new Error("no store: run the benchmark mode first");
    t = performance.now();
    const res = await fetch("/base.db");
    if (!res.ok) throw new Error("GET /base.db: " + res.status);
    const size = Number(res.headers.get("content-length"));
    log(`import of ${(size / 1e6).toFixed(0)} MB`);
    core.import_begin(name, size);
    const reader = res.body.getReader();
    let done = 0;
    let next = 0;
    for (;;) {
      const { value, done: end } = await reader.read();
      if (end) break;
      core.import_chunk(value);
      done += value.length;
      if (done >= next) {
        log(`  ${(done / 1e6).toFixed(0)} MB`);
        next += 250e6;
      }
    }
    core.import_finish();
    r.import_ms = performance.now() - t;
    r.import_mb = size / 1e6;
  }

  // The core part of the cold start: the first open in this worker.
  r.first_open = core.open(name);
  r.ready_at = performance.timeOrigin + performance.now();
  if (mode === "start") return r;

  const meta = await (await fetch("/base.meta")).text();
  t = performance.now();
  r.benches = core.bench(name, meta).split("\n").map((l) => JSON.parse(l));
  r.bench_total_ms = performance.now() - t;
  const est = await navigator.storage.estimate();
  r.storage_usage_mb = est.usage / 1e6;
  r.storage_quota_mb = est.quota / 1e6;
  r.persisted = await navigator.storage.persisted();
  return r;
}
