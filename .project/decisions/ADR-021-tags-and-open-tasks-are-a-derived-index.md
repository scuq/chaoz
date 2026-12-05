---
id: ADR-021
title: Tags and open tasks are a derived index; pin and archive are note fields with stamps
status: accepted
date: 2026-12-05
tags: [core, store, item, sync]
superseded_by:
files: []
---

## Context
F024 adds a sidebar with fixed filters (All Notes, Untagged, Todo, Today, Pinned, Archive, Trash) and a tree of #tags, as Bear has. The filters need the tags and the open tasks of each note, and two new fields of a note: pinned and archived. ADR-002 keeps derived data out of sync; ADR-004 says a field merges by the newest write. A tag scan of a note of 100,000 words on each save cost about 2 ms (save p99 8.3 ms of a budget of 10 ms).

## Decision
- Tags and open tasks are a cache derived from the text, in the tables tags(tag, item) and open_tasks(item). The core writes them in the same transaction as the search chunks, only when a changed chunk has one of the characters # [ ` ~. Sync never sends them. A store from before F024 builds them once at open (meta key 'derived').
- A tag is '#' at the start of a line or after a space, then a letter or digit, up to the next space, without trailing punctuation; '/' nests tags. Tags in code spans and fenced code blocks do not count. Case is ignored for equality; the first spelling shows.
- A tag or an open task in an item of an outline counts for its note.
- Pinned and archived are fields in the table flags(item, flag, value, ts, dev). The newest stamp wins (merge_flag), as for the task state.
- Archived notes show only in the Archive. Pinned notes come first in each list.

## Consequences
- A filter query walks up from the tagged items to their notes with a recursive query; fine for the stores of phase 1, to check again with many tagged items.
- A change of the tag rules needs a new meta value so that each store derives its tags again.
- The editor styler and the core scan must find the same tags; the core scan is the truth (ADR-012).
- Sync must send the flags table with its stamps.
