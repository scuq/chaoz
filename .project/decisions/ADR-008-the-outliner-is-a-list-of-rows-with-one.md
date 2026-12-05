---
id: ADR-008
title: The outliner is a list of rows with one editor in each row, and two modes
status: superseded
date: 2026-12-04
tags: [app, outliner, editor]
superseded_by: ADR-020
files: [docs/principles.md]
---

## Context
Phase 2 needs an outliner like Checkvist on the same items as the notepad: Tab and Shift-Tab indent and outdent, a navigation mode with commands of one or two letters, collapse and focus, and a selection of many items.
Two ways were compared on 2026-12-04: one TextKit 2 text with one paragraph for each item, or a list of rows (NSOutlineView) with an editor in each row.
One text gives a selection of text across items, but a navigation mode, a selection of items, and a stable item identity are hard: a cut and paste across items becomes a delete and a create, which breaks links and reminders.
Rows match the model of ADR-002 and ADR-004: one row is one item, and an indent is one move operation.
The owner wants the outliner to feel like a text editor, and decided on the modes: Escape leaves the text and selects the item (navigation mode, where letters are commands), and Return or a click goes back to typing.

## Decision
The outliner is a list of rows, one item in each row, with an editor instance of ADR-006 in each visible row.
Each visible row can take the cursor at once on a click, with no visible change of mode.
Arrow up and down at the edge of a row move the cursor to the next row at the same horizontal position.
Return in an item splits it at the cursor. Backspace at the start merges the item into the item above, with its children.
Tab and Shift-Tab indent and outdent the item, also while the user types, and the cursor stays in place.
A paste of many lines makes items, with the indentation as the hierarchy.
Typing and tree changes are in one undo history in the core.
A selection that crosses an item becomes a selection of whole items. Copy gives Markdown with indentation.
Escape selects the item and starts the navigation mode, where letters are commands. Return or a click starts the typing again.
This decision stays proposed until the spike at the start of phase 2 shows that the list meets the budgets and the feel.

## Consequences
The editor of phase 1 must support many small instances and report the edge and key events (F006).
A user cannot select part of one item and part of the next. This is the only place where the outliner does not act like a text editor.
The spike at the start of phase 2 tests the feel and the speed with 10,000 items: arrows across items, split and merge, Tab while typing, click to type, the change to a selection of items, collapse to a depth, expand all, and a move of a large branch, each inside 16 ms.
If the list fails, one TextKit 2 text with one paragraph for each item is the alternative, and that is a new decision.
