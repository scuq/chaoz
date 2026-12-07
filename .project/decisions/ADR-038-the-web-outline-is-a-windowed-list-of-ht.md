---
id: ADR-038
title: The web outline is a windowed list of HTML rows with one editor in the row in the edit
status: accepted
date: 2026-12-07
tags: [web, outliner, editor]
superseded_by:
files: []
---

## Context
F058 brings the outline of ADR-019 and ADR-020 to the web client. The app has an editor in each row on the screen. In a browser, a CodeMirror editor costs about 0.5 ms to 1 ms to make, and the DOM of 10,000 rows costs tens of milliseconds to make and to lay out, so neither one editor for each row nor all rows in the DOM keeps a structure command under 16 ms (principle 1). The page thread also does not hold the store: each command goes to the worker.

## Decision
- The outline is our own windowed list in Svelte, as RowList of ADR-019: the visible items are a flat array, made again after each structure command; the top of a row is a prefix sum of the heights; a row has its measured height after it was on the screen, else an estimate from the length of its text. When a row above the screen gets its height, the first row on the screen keeps its place.
- Only the rows on the screen and 400 pixels above and below are in the DOM, and the row in the edit.
- A row that the user does not edit is HTML with the styles of styler.js and the classes of editor.css, so it looks like the editor. Only the row in the edit has a CodeMirror editor, made when the edit starts.
- The page keeps a copy of the tree. A command changes the copy at once, and sends its steps to the worker behind the steps before it. The worker runs the steps of one command in one batch of the store (outline_edit). A new item gets its id when its step runs; a later step uses the id that the item has then.
- If the store refuses a step, the page reads the outline again and says so.
- The worker gives the whole outline of a note in one call (outline) as one JSON text, and the core reads it with one recursive query (Store::subtree).

## Consequences
A structure command costs the rows on the screen, not the whole tree, and does not wait for the worker: on the reference Mac each command with its layout takes at most 7 ms at p99 in Chrome, Firefox, and WebKit for an outline of 10,000 items, and the outline opens in 34 ms to 42 ms (F058). A key right after Return goes into the new item, because the editor is there before the store has the item. The first key of an edit makes an editor, which costs about 1 ms. A row that is not in the edit shows no cursor, no selection of text, no table as a table, and no image. A click on it selects the item, as in the command mode of ADR-020. The rows have the roles of a tree for accessibility (tree, treeitem, aria-level, aria-expanded, aria-selected). The new Store::subtree with one query also makes the outline of the app open faster: 10,000 items took 120 ms in a browser with one query for each item.
