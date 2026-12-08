---
id: F068
title: Spike: the outline of the web client in the Mac app
status: done
phase: P02
tags: [outline, app, spike]
decisions: [ADR-041, ADR-019, ADR-020, ADR-038]
files: [ffi/src/lib.rs, web/app/src/host/mac.js, web/app/scripts/build-mac-editor.mjs, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Sources/ChaozEditor/WebEditor/index.html, app/ChaozEditor/Tests/ChaozEditorTests/WebOutlineTests.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, .project/config, .github/workflows/app.yml, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
Find out if the outline of the web client (OutlineView.svelte, ADR-038) can replace the native outliner of the Mac app (ADR-019), so that the Mac app has one editor and TextKit 2, the Swift outliner, and the Swift styler can go.

## Requirements
- The FFI gives the outline in one call (outline_json, the JSON of outline in web/app/core) and runs the steps of one command in one batch (outline_edit).
- The page of the WebEditor shows the outline in place of the editor; the app is its WebOutlineDelegate. CHAOZ_OUTLINE_ENGINE=web turns it on in the app.
- Tests on the store of the core with real key events (WebOutlineTests), and the benchmarks of principle 1.
- A list of the features of the native outliner that the web outline does not have.

Results on 2026-12-08:
- WebOutlineTests pass: j, t t, Tab, u, Return with typing, and Escape through AppKit change the store, and undo goes back in the store.
- bench-outline.mjs in WebKit (real rendering): open an outline of 10,000 items 33 ms median, 36 ms at most (budget 50 ms), 36 rows in the page; indent, outdent, move, add, split, merge, collapse, expand all, select all 1 to 10 ms at p99 (budget 16 ms).
- The rows of 10,000 items from the store (outline_json) take 13.7 ms; most of it is the subtree query, which the native outline runs too.
- The benchmarks through the Mac bridge need a window that shows: with the screen off the page gets no rendering, the outline draws all 10,001 rows, and opening took 300 ms. WebOutlineTests skips the budgets then. To run with the screen on.
- Features of the native outliner that the web outline lacks: Outline › Add Group, the right-click menu of an item, and the Outline menu of the app (its items call the native outliner; the keys in the page work). Neither has drag and drop of items.
- The commands of the Format menu (task, done, bold, undo) go to the outline while it shows.

## Acceptance
Met on 2026-12-08: WebOutlineTests pass on a real store (keys, undo, add with typing), the outline of 10,000 items opens in 33 ms median and takes keys in 1 to 10 ms at p99, and the list of missing features is in ADR-042. The owner accepted the web outline; F069 makes it the only outline (ADR-042).
