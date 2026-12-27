---
id: F027
title: A note is either a text note or an outline
status: done
phase: P02
tags: [app, outliner]
decisions: [ADR-023, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/Outliner/, app/ChaozShared/Tests/ChaozSharedTests/NoteModeTests.swift, app/Chaoz/Tests/ChaozAppTests/OutlinerTests.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, cli/src/export.rs, README.md]
---

## Goal
A note is an outline or a text note, never both on one screen (ADR-023, owner request of 2026-12-05).

## Requirements
- A note with items opens in the outline view; a note without items opens in the text editor.
- The title row of an outline shows the first line of the note text only; edits keep the rest of the text.
- Shift-Command-O in a text note: the lines after the title become items, else an empty first item to type in.
- Shift-Command-O in an outline: the items become Markdown list lines after the text and go to the trash.
- No note view of text and items, no Insert Outline, no marker lines; the app removes old marker lines when a note opens.

## Acceptance
A note with items opens as an outline that shows only the title line; a note without items opens as text. Convert to Outline (Shift-Command-O) makes items of the lines after the title or an empty first item; Convert to Text writes the items as a Markdown list and moves them to the trash. The note view of text and items, Insert Outline and the markers are gone; old marker lines are removed when a note opens and skipped in exports. NoteModeTests and the full suites pass, and the app was checked on a scratch store.
