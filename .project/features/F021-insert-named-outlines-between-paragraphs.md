---
id: F021
title: Insert named outlines between paragraphs
status: done
phase: P02
tags: [app, outliner]
decisions: [ADR-022]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/NotePreview.swift, app/Chaoz/Tests/ChaozAppTests/NotePartsTests.swift, README.md]
---

## Goal
Insert more than one named outline at explicit positions between paragraphs in a note.

## Requirements
- Insert Outline creates an explicit reference to a named outline at the caret.
- Editing nearby prose preserves the outline and its tasks.
- Keep plain notes and existing note-level outlines readable.

## Acceptance
Format › Insert Outline (⌥⌘O) puts a named outline after the line of the cursor as a marker line <!-- outline:ID --> (ADR-022); the note view shows the text in editable parts before, between and after the outlines. In a note with items and no marker, the items move into the new outline. Edits of the text keep the markers; trash, merge or indent of an outline removes its marker. NotePartsTests passes; the full tests pass.
