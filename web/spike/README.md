# Benchmarks and spikes for the web client

## BLUF

This directory has the benchmark runners and the editor spike for the web client in `web/app/` (ADR-034).
The results are in the records F046 and F047.
Build the core with `../app/build.sh --bench`, then run the runners in `bench/`.

## Description

The directory has two parts:

- `bench/`: a static server and the runners, which start real browsers with Playwright. They run the benchmarks of `bench/` of the repository on the core of the web client: `web/app/core` with the feature `bench` (F046, F048).
- `editor/`: the spike of CodeMirror 6 with Markdown styles and hidden Markdown characters on a note of 100,000 words (F047).

## Requirements

- rustup with the target and the tools: `rustup target add wasm32-unknown-unknown` and `rustup component add llvm-tools`.
- Node.js 22 or later.
- The generated store of the benchmarks: `cargo run --release -p chaoz-bench` makes `target/bench/base-1000000.db`.
- Google Chrome. Playwright downloads its builds of Firefox and WebKit: `npx playwright install firefox webkit` in `bench/`.

## Run

```sh
../app/build.sh --bench                     # web/app/core/pkg-bench
(cd editor && npm install && npm run build) # editor/dist
cd bench && npm install
node run.mjs                                # the core, on 1,000,000 items
node run-editor.mjs                         # the editor
node run-safari.mjs                         # the core and the editor in Safari
node run-safari.mjs --ios "iPhone 17"     # the same in Safari of the iOS Simulator
```

`run-safari.mjs` opens one tab in Safari. Safari allows remote automation only with a setting of the user, so the pages measure by themselves and send the results to the server. At the end the tab deletes the store in Safari.

`node run.mjs --items 100000 --browsers chrome` runs one browser on the small store.
`--reset` deletes the store in the browser, and the next run imports it again.
Each runner prints one table for each browser and writes `results-*.json`.

`node serve.mjs` only starts the server, to open the pages by hand: `http://127.0.0.1:8765/` and `http://127.0.0.1:8765/editor/`.

## Limits of the measurements

- The WebKit of Playwright is not Safari. `run-safari.mjs` measures Safari on macOS, with typed text from the command `insertText` and no real key events.
  `run-safari.mjs --ios "iPhone 17"` opens the pages in Safari of the iOS Simulator, which runs on the processor of the Mac, so its times are not those of a device.
  A test on an iOS device is open.
- "Page load until the store is open" is a new page in a browser that runs, with the module in the cache. It is not the cold start of an installed web app.
- The store in the browser has no write-ahead log and one connection: a second tab cannot open it.
- The runners with Playwright keep one browser profile with the imported store for each browser in `target/spike-profiles/`, about 2 GB each for 1,000,000 items.
