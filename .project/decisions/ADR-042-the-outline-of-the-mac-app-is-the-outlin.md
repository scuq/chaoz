---
id: ADR-042
title: The outline of the Mac app is the outline of the web client; TextKit 2 and the Swift outliner go
status: accepted
date: 2026-12-08
tags: [editor, app, outliner]
superseded_by:
files: []
---

## Context
ADR-041 moved text notes of the Mac app to the editor of the web client and kept TextKit 2 for the rows of the outliner (ADR-019), so the app still had two editors, two stylers (MarkdownStyler.swift and styler.js) and two outliners (Outliner.swift and OutlineView.svelte), and each feature of an outline was built twice.
The spike F068 ran OutlineView.svelte of the web client in the page of WebEditor, on the store of the core: outline_json gives the rows in one call, and outline_edit runs the steps of one command in one batch. On the reference Mac on 2026-12-08: an outline of 10,000 items opens in 33 ms median, 36 ms at most (budget 50 ms); indent, outdent, move, add, collapse and expand take 1 to 10 ms at p99 (budget 16 ms); the rows of 10,000 items come from the store in 13.7 ms. Keys through AppKit change the store, and undo goes back in the store. The owner tried it in the app and accepted it.

## Decision
This decision replaces ADR-019 and ADR-014, and the part of ADR-041 that keeps TextKit 2 for the rows of the outliner.
The Mac app has one editor: WebEditor, the page of the web client in a WKWebView. It shows a text note with the editor of the web client and an outline with OutlineView.svelte, in the same web view. The rows come from outline_json, and each command goes to the store as the steps of outline_edit through WebOutlineDelegate.
TextKit2Editor, MarkdownStyler.swift, MarkdownCommands.swift and the Swift outliner (Outliner, RowList, OutlineModel, OutlineExport, LetterCommands) are removed, with their tests. They stay in the git history before F069.
Convert to Outline and back and Export as Markdown or OPML run in the page with outline.js and export.js. The Outline menu runs a command of outlinekeys.js by its name; the outline takes its own keys, so the menu items have no key equivalents and their titles name the keys.
ADR-020 (the command mode of Checkvist) stays: OutlineView.svelte has it.

## Consequences
A feature of a text note or an outline is built once, in web/app/src, and tested in web/app and through WebEditor (WebOutlineTests).
The app has no native editor to fall back to: without the built page the editor area is empty. The build of the app and CI build the page.
The status line gets the mode of the outline from the page (the message outlineMode).
Lost with the Swift outliner, to build in the web outline if they are needed: Outline › Add Group, Outline › Lines to Items for one item, and the right-click menu of a row. Drag and drop of rows was in neither outliner.
markdown_spans of the FFI has no caller in the app any more; the agreement test of the two stylers is gone.
