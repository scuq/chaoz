---
id: F046
title: Spike: the core as WebAssembly with SQLite on OPFS in a browser
status: done
phase: P03
tags: [web, core, spike]
decisions: [ADR-010, ADR-027]
files: [web/spike/core-wasm/, web/spike/bench/, web/spike/build.sh, web/spike/README.md, core/src/store.rs]
---

## Goal
Find out if the core runs in a browser as WebAssembly with SQLite on the origin private file system (OPFS), and if it keeps the budgets of principle 1 there. The result is the base for a decision on a web client under /app, which the non-goals and ADR-027 exclude today.

## Requirements
- Build chaoz-core for wasm32-unknown-unknown with rusqlite and loro, with as few changes in the core as possible.
- Run the store in a dedicated worker, so that the interface thread never touches the disk.
- Run the benchmarks of bench/ on the generated store of 1,000,000 items in Chrome, Firefox, and WebKit, and compare them with the native run on the same Mac.
- Record each limit that a web client must solve.

## Acceptance
Met on 2026-12-06. The result: the core runs in a browser and keeps the budgets, with one exception.
- Build: chaoz-core builds for wasm32-unknown-unknown with rusqlite 0.43 (through sqlite-wasm-rs 0.6.3) and loro 1.20. One change in the core: `maintain` measures its time with the clock of the store there, because WebAssembly in a browser has no `Instant`. The store opens with `Options.clock` from `Date.now` and with `no_checkpoint_thread`. The module is 6.1 MB, 1.4 MB with Brotli. web/spike/build.sh builds it; the ar of Xcode cannot make the archive of SQLite, the llvm-ar of rustup can.
- The store runs in a dedicated worker on the file pool of sqlite-wasm-vfs (OPFS with synchronous access handles). The import of the generated store of 2,056 MB took 1.2 s to 2.3 s.
- Benchmarks on 1,000,000 items, median and p99 in ms, on the reference Mac (native, Chrome 151, Firefox 159, WebKit 27.2 of Playwright): open the store and list recent items 1.15/4.10, 0.89/1.34, 2.16/2.58, 2.02/2.38 (budget 300). Read the note of 100,000 words 0.37/4.54, 0.34/1.80, 0.38/3.12, 0.32/1.38 (50). Search after a key press 0.94/39.60, 1.05/30.09, 1.42/30.80, 1.02/21.86 (50). Structure command 0.10/0.84, 1.92/2.82, 2.12/3.16, 0.48/0.80 (16). Save a random item 0.60/4.16, 2.44/4.11, 3.48/5.16, 0.76/1.42 (10). Save in the note of 100,000 words 3.82/7.59, 8.30/13.93, 12.58/22.50, 5.18/10.18 (10): this one fails in each browser. The save runs in the worker and does not block the interface.
- A new page until the store is open, with no interface, median: Chrome 61 ms, Firefox 112 ms, WebKit 156 ms. This is a page in a browser that runs, with the module in the cache, not the cold start of an installed web app.
- Limits that a web client must solve: the file pool has no write-ahead log and one connection, so a second tab cannot open the store and needs a lock or one shared worker. Attachments use std::fs and are not ported. The crate sync uses ureq and the keychain and needs a transport with fetch and WebSocket. `navigator.storage.persisted()` was false: the browser can delete the store until the user installs the app or grants persistence. A store of 1,000,000 items uses 2.1 GB of the origin.
- Safari 27.2 on macOS, later on 2026-12-06 (web/spike/bench/run-safari.mjs, results-safari-1000000.json), median and p99 in ms: open the store 2.86/3.34, read the note 0.38/1.52, search 1.08/24.40, structure command 0.58/0.94, save a random item 1.06/1.82, save in the note of 100,000 words 6.38/12.00 (fails, as in the other browsers). A new page until the store is open: 87 ms. Safari allows remote automation only with a setting of the user, so the pages measure by themselves and send the results to the server.
- Found in Safari: a page that the user left stays alive with its worker, and the worker keeps the files of the store. The next page then cannot open the store (InvalidStateError). The client must stop the worker or close the store when the page hides.
- Not tested: Safari on iOS, the loss of power during a save, the feature sqlcipher, and the cold start of an installed web app.
- Results: web/spike/bench/results-core-1000000.json. Run: web/spike/README.md.
- Persistent storage, Safari 27.2 on macOS, page in a tab (mode=persist of web/spike/bench/index.html): navigator.storage.persist() answered false, with no question to the user. A client that refuses to run with no persistent storage does not run in a Safari tab.
