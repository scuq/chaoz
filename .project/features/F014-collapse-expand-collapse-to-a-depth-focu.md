---
id: F014
title: Collapse, expand, collapse to a depth, focus on a branch
status: done
phase: P02
tags: [outliner]
decisions: [ADR-004, ADR-019, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
The user sees only the part of the outline that is necessary.

## Requirements
- Collapse and expand an item; collapse the outline to depth 1 to 9; focus on a branch and go back to the parent.

## Acceptance
Collapse, expand and the depths 1-9 and 0 work (F019, F013); Shift-Right or f f focuses the outline view on the selected branch with its path over the items, Shift-Left or f u goes back one level, depth keys count from the branch, and an item added next to the branch becomes its child. focusOnABranch passes; the full tests pass.
