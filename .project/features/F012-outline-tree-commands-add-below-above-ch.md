---
id: F012
title: Outline tree commands: add below, above, child, indent, outdent, move
status: done
phase: P02
tags: [outliner]
decisions: [ADR-004, ADR-019, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/ChaozShared/Sources/ChaozShared/PaletteModel.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
The keys of the outliner change the tree with one move operation for each key (ADR-004, ADR-008).

## Requirements
- Add below, above, and as a child; indent and outdent; move in the level and one step; also while the user types.

## Acceptance
The owner checked in the app on 2026-12-05: add below, above, and child, indent, outdent, and the moves work from the Outline menu and their keys while an outline shows. The test suite passes.
