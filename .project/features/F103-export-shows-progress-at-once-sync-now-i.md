---
id: F103
title: Export shows progress at once, Sync Now in Note Info, and the live channel shows when an agent edits the open note
status: done
phase: P03
tags: [app, sync, pdf, server]
decisions: []
files: [app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/Sync.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, ffi/src/lib.rs, pdf/src/lib.rs, sync/src/lib.rs, sync/tests/client.rs, sync/tests/live.rs, cli/src/main.rs, server/src/sync.rs, server/src/share.rs, server/src/mcp.rs, server/src/attach.rs, server/tests/mcp.rs]
---

## Goal
Export gives feedback at once, a stale open note can be synced by hand, and the open note says when an AI agent edits it. Before: the save panel was a sheet on the main window and showed late when the window was hidden or had a sheet; the PDF layout held the store lock; the live channel had no read timeout, so a connection that a sleep or a network change broke waited for ever and the open note showed agent changes only after a restart.

## Requirements
- Export (Markdown, OPML, PDF): the save panel shows at once, as a sheet only on a visible window with no sheet, else as its own panel. PDF: a progress panel while it is made, 'Exported NAME' in the status line, an alert on an error.
- chaoz-pdf: prepare (reads the store) and render (Typst, no store lock); the fonts are read once for each process.
- Live channel: a read timeout of 45 s (3 heartbeats); Event::Alive for each line; after an error the app connects again after 3 s and syncs. The app syncs after a wake from sleep.
- Server: a change of an MCP agent carries 'by': the name of the endpoint. FFI wait_live gives the changes and the agents that edit. The status line shows 'NAME is editing…' on the open note for 10 s after the last change.
- Sync Now: File menu (Control-Command-R) and a button with the time of the last sync in Note Info (i).

## Acceptance
Export as Markdown, OPML and PDF opens the save panel at once (a sheet only on a visible window with no sheet); PDF shows a progress panel and 'Exported NAME'; chaoz-pdf typesets with no store lock (pdf tests pass). The live channel ends a silent connection after 45 s and the app reconnects and syncs, also after a wake. A change of an MCP agent carries by = the endpoint name (server/tests/mcp.rs); wait_live gives it to the app, which shows 'NAME is editing…' on the open note. Sync Now is in the File menu and in Note Info with the time of the last sync. Swift tests, server, sync, ffi, pdf and cli tests pass.
