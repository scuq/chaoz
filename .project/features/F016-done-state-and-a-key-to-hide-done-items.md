---
id: F016
title: Done state and a key to hide done items
status: done
phase: P02
tags: [outliner]
decisions: [ADR-004, ADR-019, ADR-020]
files: [core/src/store.rs, core/tests/store.rs, ffi/src/lib.rs, app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
Each item can be a task with an open or done state, and done items can hide.

## Requirements
- A done state field for each item (ADR-004 fields): the store has it (none, open, done), and the outline loads it with the items.
- Command-Shift-T makes the item a task with an open box, or a plain item again. Space, Command-Return, or a click on the box marks it done or open again (Checkvist, ADR-020); a plain item becomes a done task.
- A done item shows a filled box in Blood Red and dim text.
- Outline > Hide Done Items hides the done items and their branches in each outline; the setting stays.
- The title row (the note) is not a task.

## Acceptance
The owner checked in the app on 2026-12-05: Shift-Command-T makes an item a task and a plain item again; Space and a click on the box toggle done; a done item shows a filled Blood Red box and dim text; Outline > Hide Done Items hides done branches and stays after a restart. The test suite passes.
