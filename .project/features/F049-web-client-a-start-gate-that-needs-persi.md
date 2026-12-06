---
id: F049
title: Web client: a start gate that needs persistent storage or an installed app
status: done
phase: P04
tags: [web, store]
decisions: [ADR-036, ADR-034]
files: [web/app/src/lib/gate.js, web/app/src/App.svelte, web/app/src/main.js, web/app/test/]
---

## Goal
The web client runs only when the browser gives persistent storage, so that it never downloads a store that the browser can delete (ADR-035).

## Requirements
- At each start, before the store opens, the client asks with navigator.storage.persist().
- In a tab with the answer no, the client opens no store and downloads nothing. It shows one page: the reason, how to install the client in this browser, and a button to try again.
- An installed app runs also with the answer no (ADR-036, which replaced ADR-035 on 2026-12-06 after the measurement in Safari).
- The text of the page fits the browser: Safari on macOS and iOS, Chrome on the desktop and on Android, Firefox, and Edge.
- Measure and record the answer of each of these browsers for a page in a tab and for the installed app.
- The pages for sign-in and account security work with no persistent storage.

## Acceptance
Met on 2026-12-06, except the measurements that need devices and browsers that this Mac does not have.
- At each start the client asks with navigator.storage.persist() before it opens the store, and it runs with the answer yes or as an installed app (web/app/src/lib/gate.js, App.svelte, ADR-036).
- In a tab with the answer no it shows one page with the reason, the steps for this browser, and Try again, and a second refusal says so. It then starts no worker, loads no core, registers no service worker, and makes no file and no cache. The service worker registers only after the gate. Try again runs one start at a time.
- web/app/test/e2e.mjs in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright: the gate with no persistent storage, the start after the browser gives it, the start of an installed app with no persistent storage, and the gate for the same page in a tab. The tests give the answers of the browser themselves, because a browser under a test tool is no installed app.
- The steps for Safari on iPhone and iPad, Safari on macOS, Chrome, Chrome on Android, Edge, Firefox, Firefox on Android, and other browsers, with a test of each user agent text (web/app/test/gate.test.mjs).
- The pages for sign-in and account security use no storage of this kind and did not change.
- Measured, a page in a tab: Safari 27.2 on macOS false with no question. Chrome 151 false with no question, with a window and a new profile. Firefox 159 asks the user. The WebKit of Playwright false.
- Measured, the installed app in Safari 27.2 on macOS (File, Add to Dock, from http://127.0.0.1): persisted false and persist() false, also after a click, with display-mode standalone and navigator.standalone true. With the gate of ADR-035 the installed app showed only the page of the gate. With the gate of ADR-036 the installed app starts the client and loads the core, and the same page in a tab of Safari does not.
- Not measured: the installed app in Chrome (the command of the debugging protocol that installs an app was not there) and in Edge, Chrome on Android, and Safari on iOS (the simulator did not open the page). ADR-036 names them as open. That Safari keeps the data of an installed app is from its documentation, not measured.
