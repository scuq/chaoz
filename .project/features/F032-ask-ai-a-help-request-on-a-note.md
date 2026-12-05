---
id: F032
title: Images and attachments in notes
status: planned
phase: P03
tags: [app, core, store, sync]
decisions: [ADR-026, ADR-029]
files: []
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
