---
id: ADR-034
title: The server serves a local-first web client for notes under /app, an installable web app on the same core
status: accepted
date: 2026-12-06
tags: [server, web, app, editor]
superseded_by:
files: [docs/principles.md, web/]
---

## Context
ADR-027 says: the server has web pages only for sign-in, consent, registration, and account security, and notes have no web app. The non-goals of docs/principles.md give the reason: a thin client contradicts principle 8. ADR-010 gives each platform a native app, and only macOS has one.
On 2026-12-06 the owner asked for a web client with the look and the functions of the app, which the server serves under /app and which a user installs as a web app on the other platforms.
Two spikes measured if such a client can keep the budgets of principle 1 with all notes on the device.
F046: the core runs in a browser as WebAssembly, with SQLite on the origin private file system (OPFS) in a worker. On a store of 1,000,000 items in Chrome, Firefox, and the WebKit of Playwright, each core benchmark is inside its budget, except the save in a note of 100,000 words (10 ms to 23 ms at p99, budget 10 ms), which runs in the worker.
F047: CodeMirror 6 shows the first frame of a note of 100,000 words after 10 ms to 22 ms at each position, and a key in a paragraph of 2,000 words takes 4 ms to 5 ms at p99. The app with TextKit 2 takes 15.2 ms there.
Safari 27.2 on macOS gave the same picture as the WebKit of Playwright in both spikes, with a key in the paragraph of 2,000 words at 11.8 ms.
Three ways were compared. A: no web client, as before. B: a thin client that reads and writes the notes on the server. C: a local-first client on the core.
On 2026-12-06 the owner decided for C.

## Decision
- This decision replaces the last line of ADR-027 (web pages only for the account, no web app for notes). Each other line of ADR-027 holds.
- The server serves a web client for notes under /app. Its files are in the binary of the server, so the server stays one binary.
- The web client is local-first, not a thin client. The core runs as WebAssembly in a dedicated worker and keeps the store with SQLite on OPFS. Capture, edit, and search work on the device, also offline. The interface thread never touches the store.
- The web client is an installable web app: a service worker keeps the files of the client for a start with no network, and a manifest lets the user install it. The client asks the browser for storage that stays.
- The web client is a device of its user. It signs in through the pages of ADR-028 and syncs with the endpoints that the app uses (ADR-029).
- The editor is CodeMirror 6, with Markdown styled while the user types and with the hidden Markdown characters of ADR-014. Proposed for the interface: Svelte 5 with Vite, and no component library.
- The goal is the same look and the same functions as the app. Two things a browser cannot do, and they stay with the native app: the global capture key, and sync while the client is closed.
- The budgets of principle 1 apply to the web client. Its benchmarks run in real browsers with each build, as those of the app do.
- The web client is the interface for each platform that has no native app. The macOS app stays native with TextKit 2 (ADR-006, ADR-010). A web editor in the app is not part of this decision: it is a different engine behind the boundary of ADR-006 and must pass that test suite first.

## Consequences
The non-goal 'a web app for notes' changes to 'a thin web client for notes'. Principle 8 holds, because each client keeps its notes.
Windows, Linux, Android, and iOS get a client with no native app for each. chaoz has a second interface, and each function of the app needs its part in the web client. The build of the server needs Node.js for the client, and the binary grows by about 2 MB.
Open work from the spikes, each for a feature: the file pool on OPFS has one connection and no write-ahead log, so a second tab needs a lock or one shared worker. Attachments use the file system and the crate sync uses a blocking HTTP client and the keychain: both need a port to the browser. The save in a note of 100,000 words is above its budget. The styles of CodeMirror come 110 ms to 550 ms after the text unless the note is parsed first, so the client needs a styler for each paragraph, as the app has. The cursor correction for hidden characters was off in WebKit on one line.
Safari keeps a page that the user left alive with its worker, and the worker keeps the files of the store: the client must close the store when the page hides.
Not measured: Safari on iOS, the cold start of an installed web app, touch keyboards, input methods, and screen readers. The first feature of the web client measures Safari on iOS, because iOS is the platform that needs the client most.
A browser can delete the store of a site that the user did not install. The copy on the server is then the source, and the client must show notes that were not yet synced as at risk.
The pages under /app need a content security policy that allows WebAssembly and a worker, and nothing from other origins.
