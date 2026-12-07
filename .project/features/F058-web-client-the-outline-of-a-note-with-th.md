---
id: F058
title: Web client: the outline of a note, with the command mode and the edit mode
status: done
phase: P04
tags: [web, outliner]
decisions: [ADR-020, ADR-023]
files: [web/app/src/OutlineView.svelte, web/app/src/lib/outline.js, web/app/src/lib/rowtext.js, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/src/worker.js, web/app/src/lib/store.js, web/app/core/src/lib.rs, core/src/store.rs, web/app/test/, web/app/test.sh, web/app/README.md, README.md]
---

## Goal
A note with items opens as an outline in the web client, with the keys of the app (ADR-020, ADR-023), so the user works on the outlines of the app in a browser.

## Requirements
- A note with items opens in the outline; a note without items opens in the editor (ADR-023). The title row shows the first line of the note; an edit of it keeps the rest of the text.
- The rows follow ADR-038. Each row shows the text of its item with the Markdown styles of the editor, the depth, and a triangle for a branch; a click on the triangle collapses or expands it.
- Command mode, where the outline opens with the first item selected: Return, Alt+Return and Shift+Return add an item below, above, and as a child, and edit it. Return on the title row adds its first child. F2 and a double-click edit; a click selects; Up and Down select; Left and Right collapse and expand; Tab and Shift+Tab indent and outdent; Cmd+Shift+Up and Down (Ctrl+Shift else) move one step; Delete moves the item to the trash; Escape ends nothing.
- Edit mode: Return ends the edit, and in an item that Return added adds the next one; Return or Escape in an empty added item removes it. Escape ends the edit. Shift+Return is a new line, Alt+Return splits. Up and Down at the edge of the text go to the next row, Backspace at the start merges the item into the row above, Tab and Shift+Tab indent and outdent.
- Alt+O and the palette convert: a text note becomes an outline (the lines after the title become items), an outline becomes a text note (the items become Markdown list lines and go to the trash).
- A change of a different tab or device shows in the outline; the expanded state and the selection stay.
- The read-only note of a share (F057) shows its outline and allows no change.
- Benchmark in Chrome, Firefox, and WebKit on an outline of 10,000 items: open, indent, outdent, add, move, split, merge, each with its frame, under 16 ms at p99 (principle 1). The open is under 50 ms.
- README and test/e2e.mjs.

## Acceptance
On 2026-12-07 test.sh passed in Chrome 151, Firefox 159, and WebKit 27.2. test/e2e.mjs: Alt+O makes a text note an outline and back, Return adds items and the next one, Tab and Shift+Tab, Cmd+Shift+Up, Space for done, Alt+Return split and Backspace merge, Up across rows in the edit, Delete, collapse and expand, a double-click edits at its place, the title row keeps the rest of the text, the store has each change, and a second tab shows the changes while the edit of the first tab stays. test/sync.mjs: an outline that the owner shares read-only shows for the member, no key changes it, and a new item of the owner comes to the member. test/outline.test.mjs: the model and the store give the same tree. test/bench-outline.mjs on an outline of 10,000 items: open 34 ms in Chrome, 42 ms in Firefox, 35 ms in WebKit (budget 50 ms); indent, outdent, move, add, remove, split, merge, and an arrow to the next row each at most 7 ms at p99 with the layout (budget 16 ms). Store::subtree is one recursive query; the core tests pass.
