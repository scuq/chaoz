---
id: F002
title: Core search: FTS5 behind a search interface
status: planned
phase: P01
tags: [core, search]
decisions: [ADR-001, ADR-002, ADR-013]
files: [core/]
---

## Goal
One global search over each item, with no registration and no index command (principle 3).

## Requirements
- FTS5 with a word tokenizer and prefix indexes, in the store file (ADR-001), on the chunks of ADR-013.
- One Rust trait for the search, so that a different engine can replace FTS5.
- A hit is a chunk: give the item id once, a snippet, and the position of the match in UTF-16 units (chunk start plus the offset in the chunk) for the editor (ADR-006).
- Items in the trash are not in the default results.
- Newest first by default. Order by relevance only when the number of matches is small enough for the budget.
- No index for named subitems in this phase (ADR-002).

## Acceptance
- In a store of 1,000,000 items, results for each key press of a query come in less than 50 ms, also for a very common word and a prefix of two letters.
- A new or changed item is in the search immediately after the save.
