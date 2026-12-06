---
id: ADR-013
title: Text in search chunks, and index work when the app is idle
status: superseded
date: 2026-12-04
tags: [store, search, core]
superseded_by: ADR-037
files: [core/]
---

## Context
F001 measured the save budget of principle 1 (10 ms) on a store of 1,000,000 items on the reference Mac on 2026-12-04.
With the plain text in a column of the items table and one full-text row for each item, a save in a note of 102,000 words wrote the full 612 kB text again and reindexed it: about 35 ms by ADR-001 numbers.
With the default settings of FTS5, the full-text index merged its segments during some saves: 13 ms to 25 ms, and after a bulk import 126 ms to 332 ms.
A second connection that merged the index in small steps made saves slower (median 1.7 ms instead of 0.2 ms), because a save waited for the lock in steps of milliseconds.
The automatic checkpoint of the write-ahead log also ran inside a commit.

## Decision
The plain text of an item is in the chunks table, which is the only copy of the text in SQLite and the content table of the FTS5 index.
A text of up to 8 kB is one chunk. A longer text is split at line ends: a chunk ends after a line whose hash is 0 modulo 16, or after 32 kB. Thus an edit changes only the chunks near it.
A save writes and reindexes only the chunks that changed, and moves the start offset (in UTF-16 units) of the later chunks.
FTS5 automerge is 0 and crisismerge is 16, so a save merges the index only when 16 segments collect on one level.
Store::maintain merges the index for up to 50 ms and writes snapshots of Loro documents with 32 or more updates. The app calls it when the user is idle, for example after 2 seconds with no typing.
Store::optimize merges the whole index, compacts each document, and truncates the write-ahead log. A bulk import calls it at its end.
A background thread with its own connection does only passive checkpoints of the write-ahead log every 500 ms. It does no other writes.
Each write transaction starts with BEGIN IMMEDIATE, and the connection waits up to 5 s for a lock, because the command-line tool and the app can write to the same store.

## Consequences
Measured with 1,000,000 items after optimize: move median 0.08 ms and max 0.48 ms; save of a random item median 0.18 ms and max 4.7 ms; save in a note of 102,000 words median 2.3 ms and max 7.9 ms. The file was 1,833 MB.
A search hit is a chunk: the search (F002) maps it to the item and adds the chunk start to the position of the match.
A phrase that crosses the end of a chunk is not found.
If the app does not call maintain for a long time while the user saves, a save can merge a larger level of the index and take more than 10 ms.
The text of an item is read by joining its chunks in order of their start.
