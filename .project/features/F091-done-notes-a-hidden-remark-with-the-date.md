---
id: F091
title: Done notes: a hidden remark with the date on a done task
status: done
phase: P02
tags: [outline, editor, app, web]
decisions: []
files: [web/app/src/lib/donenote.js, web/app/src/lib/commands.js, web/app/src/lib/editor.js, web/app/src/lib/rowtext.js, web/app/src/lib/outlinekeys.js, web/app/src/OutlineView.svelte, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/src/editor.css, web/app/src/host/mac.js, web/app/test/donenote.test.mjs, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebOutlineTests.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, mcp/src/guide.md, README.md]
---

## Goal
A done task keeps a remark with the date and time, for example which appliance was checked and what came out. The remark is a line 'done: DATE TIME — text' of the item text in an outline, or under the task line in a text note, so it syncs, has versions, and an agent reads it. The view hides it behind a mark until Show Done Notes is on. Done with Note (Cmd+Shift+Return, Shift+Space in the command mode of an outline, a right click on a task) marks the task done and puts the cursor at the end of a new done note.

## Requirements

## Acceptance
test/donenote.test.mjs: the stamp, Done with Note on an open task, a plain line, and a task that has a note, the blocks under a task, and the row with the mark or the shown note. WebEditorNativeTests: Done with Note in a text note marks the task done, the typed remark goes into the note, it hides behind the mark away from the cursor and shows with showsDoneNotes. WebOutlineTests: Shift+Space marks the item done, the remark goes into the store, the row shows the mark, and Show Done Notes shows the line. The full test of pmm passes.
