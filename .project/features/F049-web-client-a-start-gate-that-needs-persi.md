---
id: F049
title: Web client: a start gate that needs persistent storage
status: in_progress
phase: P04
tags: [web, store]
decisions: [ADR-035, ADR-034]
files: [web/app/src/lib/gate.js, web/app/src/App.svelte, web/app/src/main.js, web/app/test/]
---

## Goal
The web client runs only when the browser gives persistent storage, so that it never downloads a store that the browser can delete (ADR-035).

## Requirements
- At each start, before the store opens, the client asks with navigator.storage.persist().
- With the answer no, the client opens no store and downloads nothing. It shows one page: the reason, how to install the client in this browser, and a button to try again.
- The text of the page fits the browser: Safari on macOS and iOS, Chrome on the desktop and on Android, Firefox, and Edge.
- Measure and record the answer of each of these browsers for a page in a tab and for the installed app.
- The pages for sign-in and account security work with no persistent storage.

## Acceptance
Not met yet: the answers of the installed apps are open. State on 2026-12-06:
- Done: at each start the client asks with navigator.storage.persist() before it opens the store (web/app/src/lib/gate.js, App.svelte). With the answer no it shows one page with the reason, the steps for this browser, and Try again, and a second refusal says so. It then starts no worker, loads no core, registers no service worker, and makes no file and no cache: web/app/test/e2e.mjs checks this in Chrome, Firefox, and the WebKit of Playwright, and that Try again starts the client after the browser gives the storage. The service worker now registers only after the gate.
- Done: the steps for Safari on iPhone and iPad, Safari on macOS, Chrome, Chrome on Android, Edge, Firefox, Firefox on Android, and other browsers, with a test of each user agent text (web/app/test/gate.test.mjs).
- Done: the pages for sign-in and account security use no storage of this kind and did not change.
- Measured for a page in a tab: Safari 27.2 on macOS answers false with no question (F046). Chrome 151 and the WebKit 27.2 of Playwright answer false under the test tool. Firefox 159 asks the user and gives no answer until then.
- Open: the answer of the installed app in Safari on macOS and iOS, Chrome, and Edge, and of Chrome on Android. An installation needs the hands of a user. To measure: node web/app/test/serve.mjs, open http://127.0.0.1:8770/app/, install the page, and open the installed app: it shows the notes or the page of the gate.
- Open: Safari in the iOS Simulator gave no answer in two tries, because the simulator did not open the page.
