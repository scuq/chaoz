---
id: F060
title: Web client: paste as a hierarchy, copy, and export to Markdown and OPML
status: done
phase: P04
tags: [web, outliner]
decisions: []
files: [web/app/src/lib/export.js, web/app/src/lib/outline.js, web/app/src/OutlineView.svelte, web/app/src/App.svelte, web/app/test/export.test.mjs, web/app/test/outline.test.mjs, web/app/test/e2e.mjs, web/app/test.sh, web/app/README.md]
---

## Goal
Lists move between chaoz and other tools by the clipboard and by files, as in the app (F017).

## Requirements
- A paste in the command mode makes items with the hierarchy of the indentation of the text; list marks go, and [ ] and [x] make open and done tasks.
- Cmd+C or Ctrl+C in the command mode copies the selected items as a Markdown list.
- The palette exports the note with its outline as Markdown and as OPML 2.0, the same text as OutlineExport.swift, as a download.
- README and test/e2e.mjs, with the cases of the app.

## Acceptance
In the outline, Cmd+C copies the selected items as a Markdown list with their levels and tasks. Cmd+V and p paste lines as items with their levels and tasks, and undo takes back a paste. The palette exports the note with its items as Markdown and as OPML, with the same text as the Mac app. The unit tests in export.test.mjs and outline.test.mjs pass, and e2e.mjs passes in Chrome, Firefox and WebKit with real keys.
