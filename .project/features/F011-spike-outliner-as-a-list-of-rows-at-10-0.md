---
id: F011
title: Spike: outliner as a list of rows at 10,000 items
status: done
phase: P02
tags: [app, outliner, spike]
decisions: [ADR-008, ADR-019]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/OutlinerSpikeTests.swift, app/ChaozEditor/Sources/ChaozEditor/TextKit2Editor.swift, README.md]
---

## Goal
Show that a list of rows with one editor in each row feels like a text editor and meets the budgets (ADR-008), before the outliner is built.

## Requirements
- A list of rows (RowList, ADR-019; NSOutlineView missed the budget) with 10,000 items on the core of phase 1, and the editor of F006 in each visible row.
- Arrows across items, Return to split, Backspace to merge, Tab and Shift-Tab while typing, click to type, and a selection across items that becomes a selection of items.
- Escape to the navigation mode and Return back to typing.
- Collapse to a depth, expand all, and a move of a large branch.
- Rows with more than one line.

## Acceptance
On 2026-12-05 the owner tried the spike in the signed bundle (Window > Outliner Spike, 10,000 items): typing, arrows across items, split, merge, Tab and Shift-Tab, the navigation mode, collapse and expand, and moves with Command-Shift-Up and Down, and accepted the feel. NSOutlineView missed the budget; the rows are our own list (ADR-019). OutlinerSpikeTests, release, with layout and display: indent 2.5 ms, outdent 1.7 ms, split 5.6 ms, merge 3.0 ms, move of a branch of 100 items 4.6 to 10.7 ms, collapse to depth 1 11 ms, expand all 7.3 ms, arrow to the next item 3.7 ms; all below 16 ms, also in debug. ADR-008 is accepted.
