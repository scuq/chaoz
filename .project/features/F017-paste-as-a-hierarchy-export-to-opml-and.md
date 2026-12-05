---
id: F017
title: Paste as a hierarchy, export to OPML and Markdown
status: done
phase: P02
tags: [outliner]
decisions: [ADR-004, ADR-019, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, cli/src/export.rs, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
Bulk entry from other tools and a way out with open formats (principle 8).

## Requirements
- A paste of text with indentation makes items with the same hierarchy.

## Acceptance
A paste in the command mode (Command-V, p) makes items with the hierarchy of the indentation, list marks removed and [ ] / [x] as tasks, with undo. File › Export as Markdown and Export as OPML write the note with its outline; Markdown and the chaoz export command put each outline at its marker (ADR-022). pasteAndExport and the CLI export test pass; the full tests pass.
