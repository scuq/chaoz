---
id: F038
title: Server: one store for each user and the sync of note batches
status: planned
phase: P03
tags: [server, sync, core]
decisions: [ADR-026, ADR-027, ADR-029, ADR-031]
files: []
---

## Goal
The server keeps the notes of each user in a store of that user (ADR-031). It takes and gives the batches of F028 for each note. It tells the devices of a user when a note changed. F038 is the server side of sync. F031 is the side of the app and the command-line tool.

## Requirements
- The core has a build option for SQLCipher and takes a key at open. It can run with no checkpoint thread of its own. The clients build as before.
- The server opens the store of a user on the first request, with a key from the master key and the user id. It keeps a limited number of stores open. The commands key rotate and backup cover each store.
- The central database has the directory of the notes: the owner of each note. Until F033 only the owner reads and writes a note.
- A batch and a personal batch have a compact form on the wire with a version number. The core writes and reads it, with tests for a damaged and a too large batch.
- Routes with an access token (F030), to download: the list of the notes that changed after a version, the batch of a note after a version, and the snapshot of a note.
- Routes to upload: the batch of a note. The personal batch goes in both directions. A locked account and a revoked connection get nothing.
- The server checks each uploaded batch before the merge: the size, the clock, and that each item is in the note of the batch. The sender must have the right to write each note that a move names.
- The server refuses a batch as a whole, with a reason that the client can show.
- After a merge, the live channel tells each other connection of the same user which note changed.
- Limits for each account: the size of one batch, the number of notes, and the size of the store.
- The deletion of an account removes its store. The audit log gets an entry for each refused batch, with no note content.
- Test: two connections of one user get the same state through the server, with the network off and on.
- Test: a user gets nothing of a different user, also with a note id of that user. A refused batch changes nothing.
- Test: a copy of the data directory shows no text. A late move in the store of one user does not lock the store of a different user.

## Acceptance
