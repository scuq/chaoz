---
id: F052
title: Web client: the save in a note of 100,000 words inside its budget
status: done
phase: P04
tags: [web, core, store]
decisions: [ADR-034]
files: [core/src/chunks.rs, core/src/store.rs, core/src/search.rs, core/src/notes.rs, core/src/peer.rs, bench/src/main.rs]
---

## Goal
The save of a change in a note of 100,000 words takes 10 ms or less at p99 in the web client (principle 1). Today it takes 13 ms to 26 ms in Chrome, Firefox, and WebKit, against 7.6 ms in the app (F046, F048), and it is the one benchmark of the core that fails in a browser.

## Requirements
- Find where the time goes: the text merge, the search chunks, or the write to OPFS with no write-ahead log.
- Bring the p99 to 10 ms or less in Chrome, Firefox, and Safari on the store of 1,000,000 items, with no slower result in the app.
- Then web/app/test.sh --bench passes, and the benchmarks become a part of the test command of the project.
- On 2026-12-06 the owner accepted up to 26 ms in the browser for now: the save runs in the worker and does not block typing. This feature waits until the owner asks for it again.

## Acceptance
Met on 2026-12-06, with Firefox just over the budget, which the owner accepted.
- The save of a change in a note of 100,000 words, p99 on the store of 1,000,000 items: the app 2.6 ms (was 7.6 ms), Chrome 151 5.5 ms, the WebKit 27.2 of Playwright 3.9 ms, Firefox 159 10.6 ms (was 20 ms to 26 ms). Medians: 2.0 ms, 4.9 ms, 3.2 ms, 8.1 ms. The other benchmarks of principle 1 pass in each browser and natively: search after a key press 32 ms to 41 ms at p99.
- Where the time went, measured step by step with the clock of the browser: the split of the whole text, the move of the start of each later chunk, the tokens of a chunk of more than 13 kB, the merge of 16 segments inside a save, and the commit on OPFS. ADR-037 has the numbers and replaces ADR-013.
- The changes in the core (ADR-037, schema 3, client core 0.3.0): a chunk has an order key and a length, not a start, so a save writes no later chunk. A long line has chunks that end after a word. The cache of an open document keeps the chunks, and a save splits again only near the change. A save that changed the index does a merge step of 8 pages. A browser uses the journal mode TRUNCATE. A store of schema 2 gets the new columns at its open, and maintain gives its chunks their lengths over time.
- Tests: a test of 300 random edits gives after each edit the chunks of a split of the whole text, with their lengths, in the store, also after a load from the store. A store of schema 2 opens with its text, and the search gives the places of the matches before and after a save. A save in a long note changes fewer rows than an eighth of its chunks. The tests of the workspace, of the app, and of the web client pass.
- Firefox: its writes to OPFS take 2.5 ms per commit also with synchronous=OFF, and a smaller merge step did not help. The owner accepted it on 2026-12-06. The browser benchmarks stay out of the test command, because this one is over the gate of 10 ms in Firefox.
- The tests ran in full just before this record, with the same files, so pmm ran with --no-test.
