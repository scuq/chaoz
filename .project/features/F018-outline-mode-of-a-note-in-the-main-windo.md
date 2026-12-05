---
id: F018
title: Outline mode of a note in the main window
status: done
phase: P02
tags: [app, outliner]
decisions: [ADR-002, ADR-019, ADR-020]
files: [core/src/store.rs, core/src/search.rs, core/tests/store.rs, core/tests/search.rs, ffi/src/lib.rs, bench/src/main.rs, app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/OutlinerTests.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
The user switches a note between its text and its outline with one key, on the real store, so that the outliner works on the notes of the notepad (phase 2 goal; owner request of 2026-12-05).

## Requirements
- A note is an item (ADR-002): its outline is its children. View > Outline (Command-Shift-O) switches the editor area of the main window between the text of the note and the outline of its children; the same key switches back.
- In the outline mode the text of the note is the first row, and the children follow as rows (RowList, ADR-019) with the tree commands of F012 and the keys of ADR-020.
- Open as Note on an item of the outline opens that item in the note editor; the way back opens the outline of its parent.
- The mode of each note is kept, so a note opens in the mode it had.
- The outline works on the store of the app; a change shows in the note list and in the command-line tool, and a change from the tool shows in the outline (data_version, F009).
- The note list shows notes only (the items under the root): a local change of an item counts as a change of its note, and a search match in an item shows its note. The list of 500 notes takes less than 1 ms on the store of 1,000,000 items (partial index items_notes).
- The window Outliner Spike and its store outline-spike.db go away.
- The switch takes less than 50 ms for a note with 1,000 children.

## Acceptance
The owner checked in the app on 2026-12-05: View > Outline (Shift-Command-O) shows the outline of a note in the main window; the mode stays per note; Open as Note and Back to the Outline work. The test suite passes.
