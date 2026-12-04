---
id: F002
title: Core search: FTS5 behind a search interface
status: done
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
- Tests pass (cargo test --workspace): a new or changed item is found at once after the save; prefixes from two letters, phrases, and words without diacritics match; items in the trash are only in results with include_trash and come back after restore; a note of many chunks is one hit with the UTF-16 position and the snippet of the first match; newest order and recent items.
- Search through the trait Search, implemented for Store with FTS5 on the chunks of ADR-013. Auto order: newest first while the last word is a prefix (one query, one prefix expansion); with complete words, relevance when 2,000 matches or fewer, else newest first. A one-character last word is a whole word, not a prefix.
- 1,000,000 items with a Zipf vocabulary, release build, reference Mac, 2026-12-04 (core/tests/perf.rs): each key press of the most common word, a mid word, a rare word, two words, a word and a two-letter prefix, and a phrase: slowest 21.4 ms (a prefix of four letters of the most common word), two-letter prefixes 0.5 ms (budget 50 ms).
