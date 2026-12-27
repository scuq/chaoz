---
id: F032
title: Images and attachments in notes
status: done
phase: P03
tags: [app, core, store, sync]
decisions: [ADR-026, ADR-029]
files: [core/src/attach.rs, core/src/peer.rs, core/src/store.rs, core/src/lib.rs, core/Cargo.toml, server/src/attach.rs, server/src/sync.rs, server/src/app.rs, server/src/config.rs, server/src/store.rs, server/src/lib.rs, sync/src/lib.rs, sync/tests/client.rs, cli/src/export.rs, cli/src/main.rs, cli/tests/cli.rs, ffi/src/lib.rs, app/ChaozEditor/Sources/ChaozEditor/TextKit2Editor.swift, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Tests/ChaozEditorTests/AttachmentTests.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/Sync.swift, app/Chaoz/Sources/ChaozApp/NoteList.swift, app/ChaozShared/Sources/ChaozShared/NotePreview.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, docs/server.md, README.md]
---

## Goal
A note holds images and files that the user pastes or drops. They sync with the note, so that a second device and an agent can read them (idea I001, ADR-030).

## Requirements
- Paste or drop of an image or a file into a note makes an attachment in the core and a Markdown image or link in the text.
- The editor shows images in the text. The note list shows up to three thumbnails (I001).
- The core stores attachments as files next to the store, by content hash. Export writes them next to the Markdown file.
- Attachments sync as parts with a size limit. A device can get a large original on first open.
- The server keeps each attachment sealed (ADR-027) and gives it only to users and agents that can read its note.
- Tests: paste, restart, and export of an image. Sync of a 20 MB file to a second store. No access for a user who cannot read the note.
- On the server, an attachment belongs to the note of its owner: the limit of the account of the owner counts it (ADR-031).

## Acceptance
The core keeps each attachment once, as a file named by its SHA-256 in <store>.files next to the store, with its media type from the first bytes; a text refers to it as att:HASH, and attachments_of gives the attachments of a note. A paste or drop of an image or a file in the editor makes an attachment and inserts ![name](att:HASH) or [name](att:HASH); the editor draws each image under its line, and the note list shows up to three. chaoz export --dir copies the attachments to attachments/ and rewrites the addresses. The server keeps each attachment as a sealed blob of the owner of the note; uploads come in parts that stay in memory until the hash is checked; downloads come in parts; a user gets an attachment only through a readable note that refers to it; the account limit counts attachments; account deletion removes them. The client sends the attachments of each sent note, gets attachments up to 16 MB at sync, and a larger one when the note opens. Tests: cli export test (paste through the core, restart, export with the image file); sync/tests/client.rs sends a 20 MB file and a PNG, the second device gets the PNG at once and the 20 MB file on open, both whole; a second user with the note id and hash gets nothing; no blob shows the bytes; editor tests for the pasteboard and the space of an image; list test for three images. The key-press benchmark of the editor stays at its p99 of about 15.4 ms. Not tested: paste and drop with a real pasteboard in the GUI.
