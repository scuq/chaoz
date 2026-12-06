---
id: F057
title: Web client: shared notes and versions
status: done
phase: P04
tags: [web, sync]
decisions: [ADR-034, ADR-029]
files: [web/app/src/ShareDialog.svelte, web/app/src/HistoryDialog.svelte, web/app/src/NoteView.svelte, web/app/src/NoteList.svelte, web/app/src/App.svelte, web/app/src/lib/sync.js, web/app/src/lib/editor.js, web/app/src/worker.js, web/app/core/src/sync.rs, web/app/core/src/lib.rs, web/app/test/sync.mjs]
---

## Goal
The web client has the functions of the app for notes that users share and for the versions of a note (F033, F034), so that a shared note behaves the same on each client.

## Requirements
- A note that a different user shares read-only cannot be edited in the editor, and the list and the header of the note say who shares it and with which role.
- The user shares a note with a user as read-only or read-write, changes the role, ends the share, and leaves a note of a different user.
- The user sees the versions of a note, reads one, and restores one.
- A change that the server refused shows to the user as taken back, not as a silent loss.
- An attachment of more than 16 MB comes when the user opens its note.

## Acceptance
Met on 2026-12-06, with the open points at the end.
- A note that a different user shares shows who shares it and the role of the user, in its row of the list and over the note: "alice · read-only" and "alice shares this note with you. You can read it." The editor cannot change a note that the user can only read: keys, commands, paste, and drop change nothing. A change of the role, from the live channel of the server, shows at once.
- The Share button opens a dialog as the share window of the app: the owner adds a user by name as a reader or an editor, changes the role, and removes a member. A member leaves a note of a different user, and the note goes from the device.
- The History button opens a dialog as the history window of the app: the versions on the server with the time, the author, and what changed, a version as Markdown, the comparison with the note now with the lines of the core (diff_lines), Restore this version for a note that the user can write, and Save version. A restore is a change of the store (restore_note), which the next sync sends.
- If the server refuses a change because the role changed before the device heard of it, the store takes the change back as in the app, the note is read-only, and the client says so with the title of the note.
- An attachment of more than 16 MB does not come with a sync, and comes when its note opens.
- web/app/test/sync.mjs in Chrome 151 and Firefox 159: alice shares a note with bob read-only through the dialog, bob cannot change it, alice makes bob an editor and sees his change, the history shows a saved version and its change from now, the restore reaches bob, bob with no network types after alice made him a reader again and gets the message and the old text back, bob leaves the note, and a second browser of alice gets an attachment of 17 MB when it opens its note. The test builds the server itself, so that the server has the client of now, and each wait of it has a time limit: a run ends after 8 minutes for each browser with its last step.
- Found and fixed: the core of the web client made an empty JavaScript function from text, which the content security policy refuses. Firefox enforces that in the worker, and the download of a large attachment did not end there.
- Open: the steps with a second user are not tested in the WebKit of Playwright, where two profiles share the files of a site. The owner hears that a member left a note at its next sync. Undo after a restore is not there: the history has Save version, so the user can keep the note before a restore. One run of the whole test command hung for more than an hour in the sync test in Chrome, and a later run passed; the cause is not known. One run of the editor benchmarks at the same time as a second test run gave 27 ms at p99 for Down with hidden characters in Firefox; alone it gave 2 ms in three runs.
