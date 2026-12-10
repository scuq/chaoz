---
id: F085
title: Find in the note with Cmd+F or Ctrl+F, in text notes and outlines, in the Mac app and the web client
status: done
phase: P02
tags: [editor, outline, web, app]
decisions: []
files: [web/app/src/OutlineView.svelte, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/src/host/mac.js, web/app/src/lib/editor.js, web/app/test/e2e.mjs, app/ChaozEditor/Tests/ChaozEditorTests/WebOutlineTests.swift, README.md]
---

## Goal
The user finds a word in the open note with Cmd+F (Mac) or Ctrl+F, in a text note and in an outline, in the Mac app and the web client.

## Requirements
- Web client: Cmd+F or Ctrl+F opens the find of the note, in place of the find of the browser.
- Text note: the panel of @codemirror/search; Escape closes it and the cursor goes back to the text.
- Outline (OutlineView.svelte, both hosts): a find bar with the count, Previous, Next and Done. Return and Shift+Return go to a match, open a collapsed branch, and select its row. Escape closes the bar and edits the row of the match with the match selected. Done items that hide do not count.
- Mac app: Edit › Find in Note (Command-F) opens the find bar when an outline shows.

## Acceptance
web/app/test/e2e.mjs in Chromium, Firefox and WebKit: Cmd+F or Ctrl+F opens the find panel of a text note, Return selects 'bold', Escape closes it; in an outline it opens the find bar, 'SO' gives '1 of 2' with socks selected, Return goes to 'wool socks' in a collapsed branch and opens it, Shift+Return goes back, Escape edits the row with 'so' selected. WebOutlineTests: Edit › Find in Note opens the find bar of the outline in the Mac page, 'wool' gives '1 of 1', and Escape edits the row.
