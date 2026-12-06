---
id: F056
title: Web client: the commands of the editor, and tables
status: done
phase: P04
tags: [web, editor]
decisions: [ADR-034]
files: [web/app/src/lib/commands.js, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/core/src/lib.rs, web/app/test/]
---

## Goal
The editor of the web client has the commands of the editor of the app, so that the keyboard does each action (principle 5), and a table looks like a table.

## Requirements
- The commands of MarkdownCommands.swift: bold, italic, code, heading levels, bullet list, task, toggle done, and table, each with a key that a browser does not keep for itself.
- Return continues a list, a task list, and a quote, and ends it on an empty item, as in the app.
- A table draws as a table outside the line of the cursor (F025), and a tag as a pill, as now.
- A note that the user made and left empty does not stay in the list.
- Tests of the commands with the cases of StylerTests.swift, so that the app and the web client make the same text.

## Acceptance
Met on 2026-12-06.
- web/app/src/lib/commands.js has the edits of MarkdownCommands.swift of the app: bold, italic, code, strikethrough, link, headings 1 to 6 and normal text, task, done or open, quote, bulleted list, table, and Return in a list. web/app/test/commands.test.mjs has the cases of StylerTests.swift (commandsAsEdits and returnContinuesListsAndQuotes) and passes, so the app and the web client make the same text. Each command is one change of the editor, so Undo takes it back.
- The keys: Cmd+B and Cmd+I on a Mac, Ctrl+B and Ctrl+I else, and Done or open on Cmd+Return or Ctrl+Enter. The other commands use Alt, because a browser keeps the keys of the app such as Cmd+L, Cmd+1, and Cmd+T: Alt+1 to Alt+3, Alt+0, Alt+T, Alt+8, Alt+Q, Alt+E, Alt+S, Alt+L, and Alt+G for a table. The palette lists the 14 commands of the editor with their keys while a note is open.
- Return continues a list, a numbered list with the next number, a task list with an open box, and a quote, and Return in an empty item ends the list.
- A table, a row with a rule under it, draws as an HTML table with the inline styles of its cells and the alignment of its rule, when the cursor is not in it. A click or the cursor shows its text. The editor finds the tables of the changed lines only. Tags draw as pills, as before.
- A new note that the user made and left empty is used again for the next new note, as in the app, and goes to the trash when the user leaves it.
- web/app/test/e2e.mjs in Chrome 151 (six runs), Firefox 159, and the WebKit 27.2 of Playwright: a note made with the keys has the text of the app, the table draws and opens, the store has the text, and each command is in the palette with a key.
- Found and fixed: a note that opened late took the keys from the search field, and the next text of the search went into the note.
- The editor benchmarks pass as before: a key in the paragraph of 2,000 words 2.7 ms, 3.0 ms, and 4.0 ms at p99 in Chrome, Firefox, and WebKit.
- Not as in the app: the commands have different keys, and a table has no fixed column widths.
