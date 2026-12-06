---
id: ADR-037
title: Search chunks with order keys and an incremental split, and a small merge step in each save
status: accepted
date: 2026-12-06
tags: [store, search, core, web]
superseded_by:
files: [core/src/chunks.rs, core/src/store.rs, core/src/search.rs]
---

## Context
ADR-013 made the save budget of principle 1 (10 ms) for a note of 100,000 words: the text is in chunks of the full-text index, a save writes only the changed chunks, and it moves the start offset of each later chunk. The full-text index merges its segments only in maintain, or in a save once 16 segments collect on one level.
In the web client (ADR-034) the same save took 13 ms to 26 ms at p99 (F046, F048). F052 measured it on 2026-12-06 on the store of 1,000,000 items in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright, step by step with the clock of the browser:
- The split of the whole 700 kB text into chunks at each save: 0.9 ms to 1.0 ms, and 1.0 ms natively.
- The move of the start offset of each later chunk: about 100 rows for an edit in the middle. Without it Firefox went from 12.4 ms to 8.6 ms median.
- The changed chunk of the benchmark has the paragraph of 2,000 words, more than 13 kB, which the index tokenizes twice.
- A save that must merge 16 segments: the saves of 13 ms to 14 ms in Firefox. With the index merged before each save, the p99 went from 13.7 ms to 8.6 ms.
- The commit on OPFS: 2.5 ms to 3 ms in Firefox, also with synchronous=OFF, and 2.6 ms in Chrome, 0.8 ms there with synchronous=OFF. The journal mode TRUNCATE saved about 1 ms in Chrome.

## Decision
- This decision replaces ADR-013 and keeps its decision, with these changes.
- A chunk has an order key (ord) and its length in UTF-16 units (len16), not its start offset. A save writes no row of a later chunk. The start of a chunk is the sum of the lengths of the chunks before it, which the search adds when it makes a hit.
- In a line longer than 1 kB, a chunk can also end after a space, if the hash of the next word is 0 modulo 64: about 64 words per chunk.
- The cache of an open document keeps the text and the chunks of its last save. A save finds where the text changed, splits again from the chunk before the change until a new end meets an old end after the change, and writes only the chunks between. With no cache it reads the chunks from the store.
- A save that changed the index does a merge step of 8 pages (FTS5 merge with a positive number). automerge stays 0 and crisismerge 16.
- In a browser the journal mode is TRUNCATE: SQLite on OPFS has no write-ahead log.
- Schema 3: a store of schema 2 gets the start of each chunk as its order key and no length, at its open, with no rewrite of the rows. maintain gives up to 2,000 chunks their length at each call (Store::fill_lengths). Until then the search reads the text of a chunk with no length.

## Consequences
Measured on 2026-12-06 on the store of 1,000,000 items, p99 of the save in a note of 100,000 words: the app 2.6 ms (was 7.6 ms), Chrome 5.5 ms, the WebKit of Playwright 3.9 ms, Firefox 10.6 ms (was 20 ms to 26 ms). Search after a key press stays at 32 ms to 41 ms.
Firefox stays near the budget because its writes to OPFS are slow, and no setting of SQLite changed that except fewer pages.
A phrase search does not find a phrase across the end of a chunk in a long line, as before across the end of a line at a chunk end. In a line of more than 1 kB that is about one pair of words in 64.
The first save of an item after the update can split more than the edit, once: the stored chunks have the old ends. In the benchmark that save took 17 ms to 27 ms.
A store of schema 3 does not open with a core of schema 2. The client core gets a new minor version.
