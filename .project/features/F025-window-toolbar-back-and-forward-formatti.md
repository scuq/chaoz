---
id: F025
title: Window toolbar: back and forward, formatting bar, outline commands out of the content
status: done
phase: P01
tags: [app, design, outliner]
decisions: []
files: [app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/Outliner/RowList.swift, app/Chaoz/Sources/ChaozApp/Outliner/Outliner.swift, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Sources/ChaozEditor/MarkdownCommands.swift, app/ChaozEditor/Tests/ChaozEditorTests/StylerTests.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, README.md]
---

## Goal
Commands sit in the window chrome and the menus, not in the content.

## Requirements
- A toolbar with back and forward through the visited notes and a formatting menu (heading, task, list, bold, italic, link, table).
- The outline buttons Add Group and Focus Outline move to the Outline menu and the palette (F008); the content shows only the label of the outline.
- An info button shows the counts and dates of the note.

## Acceptance
The owner checked it in the app on 2026-12-05. A toolbar over the editor column has Back and Forward through the visited notes (Control-Command-Left and Right, deleted notes skipped), a Format menu (headings, task, bulleted list, table, bold, italic, code, link), and Note Info (Shift-Command-I) with words, characters, lines, and dates. The outline header shows only its label; Add Group is in the Outline menu and the palette, Focus Outline in the View menu. Tests: NoteHistory, NoteInfo counts, and the table command. The test suite passes.
