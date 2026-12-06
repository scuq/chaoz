# Spikes for a web client

These spikes measure if a web client can keep the budgets of principle 1.
They are not the web client. The results are in the records F046 and F047.

- `core-wasm/`: the core as WebAssembly, with SQLite on the origin private file system (OPFS) of the browser. It contains the benchmarks of `bench/` of the repository (F046).
- `editor/`: CodeMirror 6 with Markdown styles and hidden Markdown characters on a note of 100,000 words (F047).
- `bench/`: a static server and the runners, which start real browsers with Playwright.

## Requirements

- rustup with the target and the tools: `rustup target add wasm32-unknown-unknown` and `rustup component add llvm-tools`.
- Node.js 22 or later.
- The generated store of the benchmarks: `cargo run --release -p chaoz-bench` makes `target/bench/base-1000000.db`.
- Google Chrome. Playwright downloads its builds of Firefox and WebKit: `npx playwright install firefox webkit` in `bench/`.

## Run

```sh
./build.sh                                  # core-wasm/pkg
(cd editor && npm install && npm run build) # editor/dist
cd bench && npm install
node run.mjs                                # the core, on 1,000,000 items
node run-editor.mjs                         # the editor
node run-safari.mjs                         # the core and the editor in Safari
```

`run-safari.mjs` opens one tab in Safari. Safari allows remote automation only with a setting of the user, so the pages measure by themselves and send the results to the server. At the end the tab deletes the store in Safari.

`node run.mjs --items 100000 --browsers chrome` runs one browser on the small store.
`--reset` deletes the store in the browser, and the next run imports it again.
Each runner prints one table for each browser and writes `results-*.json`.

`node serve.mjs` only starts the server, to open the pages by hand: `http://127.0.0.1:8765/` and `http://127.0.0.1:8765/editor/`.

## Limits of the measurements

- The WebKit of Playwright is not Safari. `run-safari.mjs` measures Safari on macOS, with typed text from the command `insertText` and no real key events. A test in Safari on iOS is open.
- "Page load until the store is open" is a new page in a browser that runs, with the module in the cache. It is not the cold start of an installed web app.
- The store in the browser has no write-ahead log and one connection: a second tab cannot open it.
- The runners with Playwright keep one browser profile with the imported store for each browser in `target/spike-profiles/`, about 2 GB each for 1,000,000 items.
