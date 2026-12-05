---
id: F028
title: Notes as units of sync in the core
status: planned
phase: P03
tags: [core, sync]
decisions: [ADR-004, ADR-029]
files: []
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
