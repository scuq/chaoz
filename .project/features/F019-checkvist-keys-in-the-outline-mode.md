---
id: F019
title: Checkvist keys in the outline mode
status: done
phase: P02
tags: [app, outliner]
decisions: [ADR-020]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/OutlinerTests.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
The outline works like Checkvist, which the owner uses: a command mode first, Return adds the next item, and the edit of an item is a separate step (ADR-020; owner request of 2026-12-05).

## Requirements
- The outline opens in the command mode with the first item selected, or the note row if there are no items.
- Command mode: Return, Option-Return and Shift-Return add an item below, above and as a child, and edit it; Return on the note row adds its first child. F2, e e, and a double-click edit the item. A click selects. Delete moves the selected items to the trash.
- Edit mode: Return ends the edit, and in an added item adds the next one; Return or Escape on an empty added item removes it. Escape ends the edit. Shift-Return is a new line, Option-Return splits.
- The note row: Return ends the edit, Shift-Return is a new line.
- The README describes the keys; the tests of F012 and F018 follow the new keys.

## Acceptance
The owner checked in the app on 2026-12-05: the outline starts in command mode, Return adds the next item, F2, e e, and a double-click edit an item, Delete moves it to the trash. The test suite passes.
