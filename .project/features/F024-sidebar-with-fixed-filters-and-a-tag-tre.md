---
id: F024
title: Sidebar with fixed filters and a tag tree
status: done
phase: P01
tags: [app, core, design]
decisions: [ADR-021]
files: [core/src/notes.rs, core/src/markdown.rs, core/src/store.rs, core/src/lib.rs, core/tests/notes.rs, ffi/src/lib.rs, bench/src/main.rs, app/Chaoz/Sources/ChaozApp/Sidebar.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, README.md]
---

## Goal
The owner can browse notes without a search: fixed filters and the tags of the notes in a sidebar.

## Requirements
- Fixed filters: All Notes, Untagged, Todo (notes with open tasks), Today, Pinned, Archive, Trash.
- A tag tree from the #tags in the note texts, nested at /; the core derives it on save (like the subitems of ADR-002) and the app reads it through the FFI.
- A click on a filter or tag filters the note list; the sidebar can hide (View menu).
- Pin, archive, and trash are fields of a note in the core (ADR-004 fields).

## Acceptance
The owner checked it in the app on 2026-12-05. The sidebar shows All Notes, Untagged, Todo, Today, Pinned, Archive, Trash, and the tag tree nested at '/'; a click filters the note list; Control-Command-S hides the sidebar. Pin (Control-Command-P), Archive (Control-Command-A), and Put Back work. The core derives tags and open tasks on save, also from outline items (core/tests/notes.rs), merges pin and archive by stamp, and builds the tags of an old store once at open (ADR-021). Core budgets pass on 100,000 items: save in a note of 100,000 words p99 6.7 ms of 10 ms. The test suite passes.
