---
id: F080
title: An archive that search does not find, and a menu on a right click on a note
status: done
phase: P02
tags: [app, web, core]
decisions: []
files: [core/src/search.rs, core/tests/search.rs, web/app/core/src/lib.rs, web/app/src/worker.js, web/app/src/App.svelte, web/app/src/NoteList.svelte, web/app/src/ContextMenu.svelte, web/app/test/e2e.mjs, app/Chaoz/Sources/ChaozApp/NoteList.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, mcp/src/guide.md, README.md]
---

## Goal
The user moves old notes to the Archive: they stay out of each search and show only when the user opens the Archive. A right click on a note gives its commands.

## Requirements
- Search of the core leaves out the items of archived notes (SearchOptions.include_archived, false by default): the app, the web client, the command-line tool, and the agents.
- The web client can pin, archive, trash, and put back a note (palette commands); the rows carry pinned and archived.
- A right click on a note in the list of the Mac app or the web client opens the note and shows a menu: Pin or Unpin, Archive or Move Out of the Archive, Share (Mac), Export as Markdown and OPML, Move Note to Trash; in the Trash, Put Back.

## Acceptance
Met on 2026-12-09: core/tests/search.rs finds no item of an archived note by default, all with include_archived, and all again after the note leaves the archive; the e2e step in Chrome, Firefox and WebKit right-clicks a note, pins it, archives it (search finds nothing, the Archive shows it), takes it out, moves it to the trash and puts it back; NoteListTests check the menu of the Mac note list; web/app/test.sh, cargo test and the Swift tests pass.
