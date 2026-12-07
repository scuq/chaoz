---
id: F059
title: Web client: the commands of the outline: letters, collapse, focus, selection, tasks, undo
status: planned
phase: P04
tags: [web, outliner]
decisions: []
files: []
---

## Goal
The command mode of the web outline has the commands of the app (F013 to F016), so the keyboard does each action.

## Requirements
- The letters of F013: j k h l, g g, G, i, a, o, O, d d, y y, m j/k/t/b, z c/o/M/R/d, t t, > >, < <, g o, e e, f f, f u, u, y p, p. The foot of the outline shows the first letter while the mode waits; Escape drops it; a wait of 1.5 s starts again.
- Collapse and expand, 1 to 9 collapse to a depth, 0 expands all; focus on a branch (Shift+Right, f f) and back (Shift+Left, f u) with the path over the rows.
- Shift+Up and Down and a drag across rows select adjacent items; Ctrl+A or Cmd+A selects all items. Commands work on the selection.
- Tasks: Cmd+Shift+T or t t makes a task or a plain item, Space or a click on the box marks done or open, Alt+D hides done items and the setting stays in the browser.
- Duplicate (Cmd+D or y p) and undo (Cmd+Z or u) of the structure commands, 100 steps.
- Each command is in the palette with its key.
- README and test/e2e.mjs.

## Acceptance
