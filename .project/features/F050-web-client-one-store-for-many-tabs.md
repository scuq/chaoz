---
id: F050
title: Web client: one store for many tabs
status: done
phase: P04
tags: [web, store, core]
decisions: [ADR-034]
files: [web/app/src/lib/store.js, web/app/src/worker.js, web/app/src/App.svelte, web/app/test/e2e.mjs]
---

## Goal
Several tabs and the installed app of one browser use the same store with no error. The file pool on OPFS has one connection (F046), so one worker owns the store and the other tabs use it.

## Requirements
- The first tab takes a Web Lock and starts the worker with the store. Each other tab gets a message port to that worker and sends its calls there.
- When the tab with the store closes or hides, the worker closes the store and the lock passes to the next tab, which opens the store. No call is lost: a call that waits runs after the change. This also solves the page that Safari keeps alive (F046).
- A change in one tab shows in each other tab.
- Tests in Chrome, Firefox, and Safari: open three tabs, close the tab with the store while another tab types, and compare the store.
- Measure the time of a call through the port and the time of the change of the owner, and hold them against the budgets of principle 1.

## Acceptance
Met on 2026-12-06, with the open points at the end.
- The tab that holds the Web Lock chaoz-store owns the store and runs the worker (web/app/src/lib/store.js). Each other tab sends its calls to the owner on a broadcast channel, and the owner passes them to its worker and sends the answers back. This is not a message port to the worker, as the requirement says: a port needs a service worker or a shared worker to pass it between tabs, and the channel is fast enough.
- The owner gives the store up when its page closes, and when its page hides while a visible tab waits. It takes no new calls, waits for the answers of the last calls, the worker closes the store and says so, and then the lock passes on. A tab that gets the lock tries for 3 s if a worker of an old page still holds the files, which also covers the page that Safari keeps alive (F046). A call with no answer goes to the new owner. A call that changes the store and was sent before fails with an error and is not sent twice.
- After each change of the store each tab loads its list again.
- web/app/test/e2e.mjs in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright, three runs with no failure: three tabs show the same notes, a note that the second tab makes shows in each tab, the store goes to a visible tab when the tab of the owner hides (75 ms to 178 ms), and the owner closes during 400 reads of the other two tabs: each read gets its answer (after 79 ms to 154 ms), a write after it works, and both tabs show the same 5 notes.
- Times: a call that reads 50 rows takes 0.10 ms (p99 0.40) in the tab of the owner and 0.20 ms (p99 0.90) in an other tab, in Chrome. Firefox and WebKit give 1 ms or less in both, at the 1 ms step of their clock. The text of a note of 100,000 words comes in 0.6 ms, 1.0 ms, 1.0 ms in the tab of the owner and in 1.1 ms, 4.0 ms, 1.0 ms in an other tab (Chrome, Firefox, WebKit, median). The change of the owner takes about as long as a start of the client. All are inside the budgets of principle 1.
- Open: Safari itself, on macOS and iOS, is not in these tests, because it allows no remote automation without a setting of the user. A test where a tab types during the change waits for the editor. The tests cannot hide a tab for real: they set document.hidden and send the event.
