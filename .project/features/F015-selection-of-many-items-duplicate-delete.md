---
id: F015
title: Selection of many items, duplicate, delete, undo
status: done
phase: P02
tags: [outliner]
decisions: [ADR-004, ADR-019, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
The user changes many items with one command.

## Requirements
- A selection of adjacent items with Shift and arrows, and of all items.

## Acceptance
Shift with the arrows, J/K, a drag and Command-A select items; Command-D or y p duplicates them with their branches; Delete or d d trashes them; Command-Z or u undoes add, delete, duplicate, indent, outdent, move and task state, back to 100 steps, and selects the items again. duplicateDeleteAndUndo passes; the full tests pass.
