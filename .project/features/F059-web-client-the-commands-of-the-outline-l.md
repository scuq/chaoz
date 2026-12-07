---
id: F059
title: Web client: the commands of the outline: letters, collapse, focus, selection, tasks, undo
status: done
phase: P04
tags: [web, outliner]
decisions: []
files: [web/app/src/OutlineView.svelte, web/app/src/lib/outline.js, web/app/src/lib/outlinekeys.js, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/test/e2e.mjs, web/app/test/bench-outline.mjs, web/app/README.md]
---

## Goal
The command mode of the web outline has the commands of the app (F013 to F016), so the keyboard does each action.

## Requirements
- The letters of F013: j k h l, g g, G, i, a, o, O, d d, y y, m j/k/t/b, z c/o/M/R/d, t t, > >, < <, g o, e e, f f, f u, u, y p, p. The foot of the outline shows the first letter while the mode waits; Escape drops it; a wait of 1.5 s starts again.
- Collapse and expand, 1 to 9 collapse to a depth, 0 expands all; focus on a branch (Shift+Right, f f) and back (Shift+Left, f u) with the path over the rows.
- Shift+Up and Down, Shift+click, and a drag across rows select adjacent items; Cmd+A (Ctrl+A else) selects all rows. The commands work on the selection.
- Tasks: Alt+T or t t makes a task or a plain item, Space, Cmd+Return (Ctrl+Enter else), or a click on the box marks done or open; Alt+D or z d hides done items, and the setting stays in the browser. A browser keeps Cmd+Shift+T, the key of the app.
- Duplicate (Cmd+D or Ctrl+D, y p) and undo (Cmd+Z or Ctrl+Z, u) of the structure commands, 100 steps.
- g o opens the item as a note.
- Each command is in the palette with its key.
- README and test/e2e.mjs.

## Acceptance
On 2026-12-07 test.sh passed in Chrome 151, Firefox 159, and WebKit 27.2. test/e2e.mjs: j k G g g select, the foot shows a waiting first letter, > > and m j move and u and Cmd+Z undo them, Shift+Down selects two items and Shift+Tab outdents both, d d trashes the selection and u restores it, y p duplicates a branch and u removes the copy, t t makes a task, Space marks it done, z d and Alt+D hide and show done items, 1 collapses to depth 1 and 0 expands all, f f focuses on a branch with the path Week › Tuesday over it, Shift+Left and f u go back one level, a click on the path goes there, Cmd+A selects all rows, a drag and Shift+click select adjacent rows, the palette lists the commands with their keys, g o opens an item as a note, and the store has the outline of the page. test/bench-outline.mjs on 10,000 items: collapse to depth 1, expand all, and select all at most 13 ms at p99 with the layout (budget 16 ms); the other commands and the open stay in their budgets. A browser keeps Cmd+Shift+T, so Alt+T and t t make a task.
