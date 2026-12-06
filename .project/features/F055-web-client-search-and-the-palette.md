---
id: F055
title: Web client: search and the palette
status: done
phase: P04
tags: [web, search]
decisions: [ADR-034]
files: [web/app/src/NoteList.svelte, web/app/src/Palette.svelte, web/app/src/App.svelte, web/app/src/worker.js, web/app/core/src/lib.rs, web/app/test/]
---

## Goal
The user finds each note and each command with the keyboard in the web client, as in the app (principle 3).

## Requirements
- The search field over the list finds notes with the search of the core in the worker, with a snippet of the match, after each key inside the budget of principle 1.
- The palette on Ctrl+K, and Cmd+K on a Mac, finds each note and each command and shows the key of each command.
- A note opens at the match.
- The list shows more than 500 notes: it draws only the rows near the screen.

## Acceptance
Met on 2026-12-06.
- The field over the list searches with the search of the core in the worker, after each key, and an answer that comes after a newer search does not show. A row shows the text around the match. The note of a row opens at the match with the match selected. Return and Down go from the field to the list, and Escape ends the search.
- The palette on Ctrl+K, and Cmd+K on a Mac, is one field that finds each command of the client and each note: the newest notes with no text, else the notes of the search. It shows the key of each command. Up, Down, and Return use it with the keyboard, and Escape closes it. The 13 commands: New note (Alt+N), Search notes (Alt+F), Hide or Show the Markdown characters (Alt+H), the palette itself, the 8 views, and Sign in, or Sync now and Sign out.
- The keys of the client now reach the page before the editor: Ctrl+K deletes to the end of the line in the editor, and the first tests lost text that way. On a Mac, Ctrl+K stays a key of the text.
- The list gets the ids of all notes of the view, and the rows only near the screen. Each row has the height of 92 px, with up to two images of a note at its side.
- web/app/test/e2e.mjs in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright: a word and the start of a word find notes, the row shows the text around the match, the note opens with the match selected, and no match says so. The test finds each command of the client in the palette with its key (the test of principle 5), runs a command from the palette, and opens a note at its match.
- web/app/test/bench-editor.mjs, on a store of 3,002 notes: the list draws 15 rows at the start and at the end, and the last note shows after a scroll to the end. To load the list again takes 3.7 ms, 6.0 ms, and 4.0 ms at the worst of 30. The search after a key takes 2.3 ms, 8.0 ms, and 3.0 ms at p99 (budget 50 ms), in Chrome, Firefox, and WebKit. The search on 1,000,000 items is in the benchmarks of the core: 30 ms to 33 ms at p99 (F048).
- Found and fixed in the palette: with Down before the notes of a new text came, no entry was selected.
