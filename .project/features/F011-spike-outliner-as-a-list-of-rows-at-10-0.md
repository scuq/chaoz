---
id: F011
title: Spike: outliner as a list of rows at 10,000 items
status: planned
phase: P02
tags: [app, outliner, spike]
decisions: [ADR-008, ADR-004]
files: []
---

## Goal
Show that a list of rows with one editor in each row feels like a text editor and meets the budgets (ADR-008), before the outliner is built.

## Requirements
- NSOutlineView with 10,000 items on the core of phase 1, and the editor of F006 in each visible row.
- Arrows across items, Return to split, Backspace to merge, Tab and Shift-Tab while typing, click to type, and a selection across items that becomes a selection of items.
- Escape to the navigation mode and Return back to typing.
- Collapse to a depth, expand all, and a move of a large branch.
- Rows with more than one line.

## Acceptance
- Each structure command takes less than 16 ms with 10,000 items.
- The owner tries it and accepts the feel.
- ADR-008 is accepted, or a new decision replaces it.
