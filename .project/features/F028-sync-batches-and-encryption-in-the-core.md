---
id: F028
title: Notes as units of sync in the core
status: done
phase: P03
tags: [core, sync]
decisions: [ADR-004, ADR-029]
files: [core/src/batch.rs, core/src/store.rs, core/src/notes.rs, core/src/search.rs, core/src/lib.rs, core/tests/batches.rs, core/tests/common/]
---

## Goal
The core tags each change with its note, keeps personal data apart from shared data, and exports and imports batches of changes for one note, so that a server can check rights and merge (ADR-029).

## Requirements
- Each operation (move, field write, text update) carries the id of its note. A move between two notes names both.
- Pin, archive, and the place in the list are personal data with a batch of their own. A migration moves the fields of ADR-021.
- Export: the changes of one note since a version, and a snapshot of one note. Import: batches in one transaction with the merge of ADR-004. A batch that came before changes nothing.
- A refused batch goes back: the core takes the local changes of that note back and reports it.
- A search can take a filter of note ids, for the rights check of the server.
- Tests: the ADR-004 cases between two stores through batches only: interleaved moves, cycle pairs, a late move, concurrent text edits, the same final state. A refused batch leaves the note as the server has it.

## Acceptance
Met on 2026-12-06. Each change of the store gets a version of the store. A move carries the note that its item leaves and the note that it goes into, and a move between two notes is in the batches of both. A state and a text change belong to the note of their item at the export. Store::export_note gives the changes of one note after a version, for all devices or for this device only. An item that comes into a note brings its items, states, and full text. Store::snapshot_note gives a note as one batch. Store::import_batch merges a batch in one transaction with the merge of ADR-004, and a batch that came before changes nothing, also not the version. Store::take_back removes the moves, states, and text changes of this device from a refused note and merges the snapshot of the server. Pin, archive, and the new place field go in a personal batch (export_personal, import_personal), never in a note batch. Pin and archive were in a table of their own already, so the migration to schema 2 adds the versions and gives each old move its notes from a replay of the log. Store::search_in takes a set of notes. Tests in core/tests/batches.rs use batches only: 1,600 interleaved moves with 40 cycle pairs and a late move give the same tree on two devices and a reference, 600 concurrent text edits lose no word, a refused batch leaves the note as the server has it, a store of schema 1 migrates. The benchmark on 1,000,000 items passes each budget. Limits: a batch is a Rust value, and its form on the wire comes with F031. The text of an item in the trash goes to other devices only after a restore. A device with only one of two notes can decide a cycle between them differently than the server, so the server state is the truth for it.
