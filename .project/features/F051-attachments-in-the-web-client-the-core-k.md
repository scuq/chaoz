---
id: F051
title: Attachments in the web client: the core keeps them behind an interface
status: done
phase: P04
tags: [web, core, store]
decisions: [ADR-034]
files: [core/src/attach.rs, core/src/store.rs, web/app/core/src/lib.rs, web/app/src/lib/files.js, web/app/src/worker.js, web/app/src/NoteView.svelte, web/app/src/NoteList.svelte, web/app/test/e2e.mjs]
---

## Goal
A note in the web client shows its images and files, also offline, and a pasted image syncs. The core writes attachments with std::fs (core/src/attach.rs), which a browser does not have.

## Requirements
- The core does the file work of attachments (exists, write, read) through one small interface. The native build keeps the files next to the store as before: the hash, the table, and the att: addresses do not change, and the tests of F032 pass with no change.
- In the browser, the interface keeps each attachment as a file on OPFS, outside the file pool of SQLite, so that each tab can read it.
- A note in the client shows its images from their att: addresses, with no network.
- The time of put_attachment in the browser, from Date.now, replaces SystemTime there.
- Moved on 2026-12-06, because the client has no editor and no sync yet: the image in the text of the editor, and paste and drop, are in F053. The sync of attachments in parts is in F054. Delete is not in the interface, because nothing deletes an attachment today.

## Acceptance
Met on 2026-12-06.
- The core does the file work of attachments through the interface AttachmentFiles: has, write, read, and the path of a file (core/src/attach.rs). The default DirectoryFiles keeps the files in the directory next to the store as before. Options.attachment_files gives a store a different place. Store.attachment_bytes is new. The hash, the table, and the att: addresses did not change, and the tests of the workspace pass with no change, with the sync of a large attachment and the export. Two new tests: a store keeps its attachments where the caller says, and the default keeps them in the directory.
- put_attachment takes the time from the clock of the store, which is Date.now in a browser and the system clock in the app.
- In the browser, each attachment is one file on OPFS in the directory .chaoz-files, with its hash as the name, outside the file pool of SQLite. A browser opens such a file only in steps that wait, which the core cannot do. So the core gives new bytes to the worker, and the worker writes the file before it answers the call: first under the name HASH.part, then with a move to its name, so that a stop of the browser leaves no attachment with a part of its bytes. At its start the worker tells the core which files are there. web/app/src/lib/files.js and web/app/core/src/lib.rs have this.
- The page reads the file and shows the images of a note: up to three in a row of the list, as in the app, and all above the text of the note. The tests in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright, three runs with no failure: an attachment from a tab that does not own the store, the same bytes give the same attachment, one file with the hash as its name, both tabs show the image in the list and in the note, and the image shows after a start with no server.
- Found: Safari takes the move of a file only with the directory as the first argument.
- The versions: client core 0.2.1, with web/app/core.
- Not in this feature, see the requirements: the image in the text of the editor and paste and drop (F053), and the sync of attachments (F054). The worker reads the list of the files at each start, which is not measured with many thousand attachments.
