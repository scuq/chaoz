---
id: ADR-019
title: The outliner rows are our own list view, not NSOutlineView
status: superseded
date: 2026-12-05
tags: [app, outliner, editor]
superseded_by: ADR-042
files: []
---

## Context
ADR-008 (proposed) makes the outliner a list of rows with one editor in each visible row; its context named NSOutlineView. The spike F011 measured NSOutlineView on 2026-12-05 with 10,000 open items, rows of different heights, and the editor of F006 in each row. The store calls took 0.2 ms, but NSOutlineView took about 25 µs for each row that a change moved: indent 86 ms, a move of a branch of 100 items 80 ms, expand all about 230 ms. With one fixed row height, indent took 17 ms and the move 5 ms to 17 ms, but expand all stayed at about 230 ms, and rows of more than one line are a requirement. Automatic row heights were slow too (indent 36 ms, expand all 245 ms).
On 2026-12-05 the owner chose our own list view from four options. The other options were a flat NSTableView, a larger budget for the rare bulk commands, and one TextKit 2 text.

## Decision
The rows of the outliner are RowList, our own view in an NSScrollView:
- The visible items are a flat array, made again from the tree and the expanded state after each structure command (about 10,000 items in less than 1 ms).
- The top of each row is a prefix sum of the heights. A row at a position is a binary search.
- A row has its measured height after it was on the screen, else an estimate from the length of its text.
- Only the rows on the screen, and 100 points above and below, have a view with an editor. The views are used again; the views for one screen are made when the window opens.
- When rows above the screen get their measured height, the first row on the screen keeps its place.
- The row with the cursor keeps its view also when it scrolls off the screen.
- A row editor (TextKit2Editor with scrolls: false) never scrolls: its owner scrolls.
- The list draws the selection of items and takes the keys of the navigation mode.

## Consequences
Each structure command costs time for the rows that change on the screen, not for all rows. Measured on 2026-12-05 in the spike, with layout and display, 10,000 items: indent 2.5 ms, outdent 1.7 ms, split 5.6 ms, merge 3.0 ms, a move of a branch of 100 items 4.6 ms to 10.7 ms, collapse to depth 1 11 ms, collapse to depth 2 8.8 ms, expand all 7.3 ms, an arrow to the next item 3.7 ms.
The app must make what NSOutlineView gave: accessibility of the rows as an outline, drag and drop, and type selection. The spike has none of them; F012 to F017 must add accessibility before phase 2 ends.
A new editor costs about 0.5 ms, so the list keeps a pool of views. The longest commands are those that show many new items, such as collapse to a depth: each item on the screen needs a bind of its editor (about 0.1 ms) and a measure.
