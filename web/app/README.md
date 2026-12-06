# chaoz web client - the notes of chaoz in a browser

## BLUF

The web client shows the notes of a local store in a browser, on the same core as the app.
The server `chaoz-server` serves it under `/app`, and the user can install it as a web app.
It is a base: it has the views, the tags, the note list, and the text of one note. It has no editor, no capture, no search, no sync, and no sign-in yet.
Run `build.sh`, then `test.sh`.

## Usage

    ./build.sh [--bench]
    ./test.sh [--bench]
    npm run dev
    node test/serve.mjs [PORT]

`build.sh` builds the client into `dist/`.
`build.sh --bench` also builds `core/pkg-bench`, the core with the benchmarks of principle 1.
`test.sh` builds the client and runs `test/e2e.mjs` in Chrome, Firefox, and WebKit.
`test.sh --bench` also runs the benchmarks of principle 1 on the core of the client, with `web/spike/bench/run.mjs`.
`npm run dev` starts the Vite development server.
`node test/serve.mjs` serves `dist/` on `http://127.0.0.1:8770/app/` with the headers of the server, or on the port `PORT`.

## Description

The client is Svelte 5 with Vite.
`core/` is the Rust crate `chaoz-web-core`. It builds the core of chaoz as WebAssembly.
The core runs in a dedicated worker, with SQLite on the origin private file system (OPFS) of the browser.
The page thread never touches the store: it sends each request to the worker.

The pages in `src/` are the sidebar with the views and the tags, the note list, and the text of one note.
The list shows the title, two lines of the text, and the date of each note.
The text of a note shows as plain Markdown text.
A second tab of the same browser shows a page that says the notes are open in a different tab.

The service worker `src/sw.js` keeps the files of the client, so that the client starts with no network.
`public/manifest.webmanifest` lets the user install the client as a web app.

These functions are not in the client yet. They are features of phase 4:

- Capture of notes
- The editor
- The check for persistent storage (ADR-035, F049)
- The search
- The sign-in and the sync
- The use of a store in more than one tab (F050)

The store is empty at the first start, and the client has no function to add a note. Only the tests add notes.

## Build

You need these tools:

- Node.js with npm
- clang
- Rust through rustup, with the target `wasm32-unknown-unknown` and the component `llvm-tools`

`build.sh` installs `wasm-bindgen-cli` into `core/target/tools`, builds the core, installs the npm packages if `node_modules/` is missing, and builds the page with Vite.
The build ends with `scripts/finish.mjs`. It writes `dist/sw.js` with the list of the files, and a Brotli copy of each file that gets smaller.

`server/build.rs` puts each file of `dist/` into the binary of `chaoz-server`.
So `cargo build -p chaoz-server` has the client only if `build.sh` ran before.
With no `dist/`, the server builds with no client and answers 503 under `/app`.
The variable `CHAOZ_WEB_CLIENT=required` makes that an error. `server/Containerfile` sets it.
The client is 6.59 MB as files and 1.75 MB with Brotli.

## Test

`test.sh` needs what `build.sh` needs, Google Chrome, and the browsers of Playwright:

    npx playwright install firefox webkit

`test.sh --bench` also needs the generated store from `cargo run --release -p chaoz-bench`.
One benchmark is above its budget in each browser.
The save in a note of 100,000 words takes about 12 ms to 23 ms at p99, and the budget is 10 ms.
`server/tests/client.rs` tests the routes of the server.

## Files

| Path | Content |
|---|---|
| `build.sh` | The build of the client |
| `test.sh` | The build and the tests |
| `core/` | The crate `chaoz-web-core`: the core as WebAssembly. The feature `bench` adds the benchmarks |
| `src/` | The pages in Svelte, the worker `worker.js`, and the service worker `sw.js` |
| `src/lib/` | The code of the page thread that calls the worker, and the preview of a note |
| `public/` | The manifest and the icons |
| `scripts/` | `finish.mjs` ends the build. `icons.mjs` draws the PNG icons from `public/icon.svg` |
| `test/` | `e2e.mjs` is the test in the browsers. `serve.mjs` is the server for the tests |
| `dist/` | The output of the build, not in git |

## Caveats

- One tab or window of a browser can use the notes at a time. A second tab shows a page that says so (F050 solves this).
- The client does not check for persistent storage yet. A browser can delete the storage of the site (ADR-035, F049).
- The list shows at most 500 notes.
- The text of a note is plain text. The page does not render Markdown.

## See also

`docs/server.md`, `docs/principles.md`, `web/spike/README.md`, ADR-034, ADR-035
