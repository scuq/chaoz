---
id: F023
title: Note list cells: title, two-line preview, date, thumbnails
status: done
phase: P01
tags: [app, design]
decisions: []
files: [app/Chaoz/Sources/ChaozApp/NoteList.swift, app/ChaozShared/Sources/ChaozShared/NotePreview.swift, app/Chaoz/Sources/ChaozApp/Noir.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, README.md]
---

## Goal
The note list shows enough of each note to pick it without opening it.

## Requirements
- Each cell: title in bold, up to two lines of preview text without Markdown marks, and the changed date in secondary text (the time for today, the day for this year, else day and year).
- The selected cell has an accent bar on the left and a panel fill (ADR-018).
- A thin separator between cells; the list column is resizable and keeps its width (280 pt at the first start).
- Thumbnails of images: moved to I001, because chaoz has no images yet.

## Acceptance
The owner checked it in the app on 2026-12-05. Each cell shows the title in bold, up to two lines of the text without Markdown marks (NoteListTests), and the date: the time for today, the day for this year, else the day and year. Thin separators between cells; the selected cell has the Blood Red bar and the selected-row fill. The list column starts at 280 pt and keeps its width (split view autosave). Thumbnails moved to I001. The test suite passes.
