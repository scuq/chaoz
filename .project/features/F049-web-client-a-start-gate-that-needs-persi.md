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
Not met yet: the gate works as ADR-035 says, and the measurement shows that ADR-035 must change. State on 2026-12-06:
- Done: at each start the client asks with navigator.storage.persist() before it opens the store (web/app/src/lib/gate.js, App.svelte). With the answer no it shows one page with the reason, the steps for this browser, and Try again, and a second refusal says so. It then starts no worker, loads no core, registers no service worker, and makes no file and no cache: web/app/test/e2e.mjs checks this in Chrome, Firefox, and the WebKit of Playwright, and that Try again starts the client after the browser gives the storage. The service worker now registers only after the gate.
- Done: the steps for Safari on iPhone and iPad, Safari on macOS, Chrome, Chrome on Android, Edge, Firefox, Firefox on Android, and other browsers, with a test of each user agent text (web/app/test/gate.test.mjs).
- Done: the pages for sign-in and account security use no storage of this kind and did not change.
- Measured for a page in a tab: Safari 27.2 on macOS answers false with no question (F046). Chrome 151 and the WebKit 27.2 of Playwright answer false under the test tool. Firefox 159 asks the user and gives no answer until then.
- Measured for an installed app, later on 2026-12-06: Safari 27.2 on macOS, the client installed with File, Add to Dock, from http://127.0.0.1. The installed app shows the page of the gate, and Try again with a click changes nothing. A page that measures (web/spike/bench, mode=persist, with a manifest) gave in the installed app: display-mode standalone true, navigator.standalone true, persisted false, persist() false. So Safari gives persistent storage to no page and to no installed app, and the gate of ADR-035 keeps each user of Safari out. The installed app knows that it is installed.
- Measured: Chrome 151 with a window and a new profile answers false to a page in a tab, with no question.
- Open: a decision of the owner on ADR-035, because of the result in Safari.
- Open: the installed app in Chrome and Edge (the command of the debugging protocol that installs an app was not there), Chrome on Android, and Safari on iOS (the simulator did not open the page).
