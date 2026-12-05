---
id: F020
title: Edit an outline in the note view
status: done
phase: P02
tags: [app, outliner]
decisions: [ADR-019, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/Outliner/Outliner.swift, app/Chaoz/Sources/ChaozApp/Outliner/RowList.swift, app/Chaoz/Sources/ChaozApp/NoteList.swift, app/Chaoz/Sources/ChaozApp/Palette.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Tests/ChaozAppTests/OutlinerTests.swift, app/ChaozEditor/Sources/ChaozEditor/TextKit2Editor.swift, README.md]
---

## Goal
A note with children shows its prose and editable outline in one compact scroll view.

## Requirements
- Edit prose in place. Return inserts a line break in prose.
- Show the outline directly below the prose. Check tasks, open row menus, and use disclosure controls in either view.
- Add Group appends a named top-level branch. Existing items keep their positions.
- Focus Outline uses the same tree and preserves branch state.
- Keep branch disclosures in a fixed gutter, and use a faint guide for nested rows.

## Acceptance
Release app tests check prose editing, task commands, group creation, and collapse state across the two views. The thousand-item switch and the ten-thousand-item structure tests pass.
