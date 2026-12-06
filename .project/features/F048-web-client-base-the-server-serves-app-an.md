---
id: F048
title: Web client base: the server serves /app, and the core runs in a worker
status: done
phase: P04
tags: [web, server, core]
decisions: [ADR-034, ADR-027]
files: [web/app/, server/src/client.rs, server/build.rs, server/src/app.rs, server/tests/client.rs, server/Containerfile, web/spike/bench/]
---

## Goal
The first part of the web client that the other features build on: the server serves the files of the client under /app from its binary, and the page starts the core as WebAssembly in a dedicated worker with the store on OPFS (F046).

## Requirements
- A directory web/app/ holds the client. One command builds it, and the build of the server puts the files into the binary.
- The server serves /app with a content security policy that allows WebAssembly and a worker and nothing from other origins. The files have names with a hash and a long cache time.
- A service worker keeps the files of the client, so that the client starts with no network. A manifest lets the user install it.
- The page shows the list of notes of an empty or existing store and the text of one note. The interface thread never touches the store.
- The benchmarks of F046 run against this client in Chrome, Firefox, and Safari in the build. The first run in Safari on iOS is part of this feature (ADR-034).

## Acceptance
Met on 2026-12-06, with the open points at the end.
- web/app/ holds the client: Svelte 5 with Vite, and web/app/core (chaoz-web-core) with the core as WebAssembly. web/app/build.sh builds web/app/dist: 16 files, 6.59 MB, 1.75 MB with Brotli. server/build.rs puts each file of dist into the binary of chaoz-server. With no dist the server builds with no client and answers 503 under /app, and CHAOZ_WEB_CLIENT=required makes that a build error. server/Containerfile has a stage that builds the client and sets the variable: the image built on this Mac, 51 MB, and served /app.
- The server serves /app, /app/, and /app/FILE with no sign-in (server/src/client.rs). Each answer has a content security policy with scripts, WebAssembly, workers, styles, and fonts of this server only. Files in assets/ have a hash in the name and a cache time of one year, and the page, sw.js, the manifest, and the icons have no-cache. A browser that accepts Brotli gets the smaller copy. server/tests/client.rs tests this.
- The page starts one dedicated worker, which loads the core, keeps the store with SQLite on OPFS, and answers calls: the page thread never touches the store. The page shows the sidebar with the views and the tags, the list of notes with title, preview, and date, and the text of one note, with the fonts and the colors of the app in the light and the dark theme. A narrow screen shows one part at a time. The worker closes the store when the page hides (the Safari finding of F046).
- A service worker keeps the files of the client, and a manifest with icons lets the user install it.
- web/app/test.sh builds the client and runs web/app/test/e2e.mjs in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright. All pass: an empty store opens, notes show with title and preview, click and Up and Down select, the views and tags filter, a second tab says that the notes are open in a different tab, the notes are there after a reload, the client starts with no server from the service worker, and the policy refuses no file. The page was ready after 117 ms to 231 ms at the first load and 44 ms to 97 ms later. The test command of the project now starts with web/app/test.sh.
- Benchmarks of principle 1 on the core of the client (web/app/test.sh --bench, 1,000,000 items), p99 in ms for Chrome, Firefox, WebKit: open the store 1.33, 3.74, 3.86. Read the note of 100,000 words 2.63, 3.46, 6.64. Search 31.42, 31.96, 33.24. Structure command 9.96, 3.92, 4.06. Save a random item 4.58, 5.38, 6.96. A new page until the store is open 79, 129, 177. The save in the note of 100,000 words breaks its budget of 10 ms: 15.30, 26.08, 13.00. F052 has that work, and until then the benchmarks are not in the test command.
- Safari on iOS: the benchmarks of the core and the editor spike ran in Safari of the iOS Simulator (iPhone 17) on the store of 100,000 items with the same result, and the client opened an empty store there (web/spike/bench/run-safari.mjs --ios).
- Open: a test on an iOS device. Safari on macOS is not in the automatic tests, because it allows no remote automation without a setting of the user: run-safari.mjs measures it by hand. The client has no editor, no capture, no search, no sync, and no sign-in, so a user sees an empty list until the sync feature. The list shows at most 500 notes. The server has the version 0.2.1.
