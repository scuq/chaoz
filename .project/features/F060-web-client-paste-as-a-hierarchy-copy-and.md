---
id: F060
title: Web client: paste as a hierarchy, copy, and export to Markdown and OPML
status: planned
phase: P04
tags: [web, outliner]
decisions: []
files: []
---

## Goal
Lists move between chaoz and other tools by the clipboard and by files, as in the app (F017).

## Requirements
- A paste in the command mode makes items with the hierarchy of the indentation of the text; list marks go, and [ ] and [x] make open and done tasks.
- Cmd+C or Ctrl+C in the command mode copies the selected items as a Markdown list.
- The palette exports the note with its outline as Markdown and as OPML 2.0, the same text as OutlineExport.swift, as a download.
- README and test/e2e.mjs, with the cases of the app.

## Acceptance
