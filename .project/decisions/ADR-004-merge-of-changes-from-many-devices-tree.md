---
id: ADR-004
title: Merge of changes from many devices: tree moves, fields, and text
status: accepted
date: 2026-12-04
tags: [sync, core, item, store]
superseded_by:
files: [docs/principles.md]
---

## Context
Two devices of the owner can change the same tree, the same fields, or the same text while one of them is offline (open question in docs/principles.md).
Principle 8 says that a conflict never asks the user a question. The relay server cannot read data, so all merges happen on the devices.
The item format of phase 1 depends on the merge, also when sync comes later.
A spike on 2026-12-04 tested the merge on an Apple silicon Mac in Rust, with SQLite 3.x through rusqlite 0.43 and Loro 1.20.
Tree: a store of 1,000,000 items (depth up to 31, 10,047 items under the root). Two devices each made about 5,000 moves offline with timestamps that interleave, with about 200 pairs that make a cycle (A under B and B under A) and about 200 moves of the same item.
A local move with the cycle check, the order key, and the commit took 0.05 ms median, 0.66 ms p99, and 14.5 ms maximum. The maximum came from a read of all 10,047 sibling keys under the root.
The merge (undo of about 5,000 local moves, then all about 10,000 in timestamp order) took 146 ms to 163 ms. 185 moves were skipped because they made a cycle.
Both devices got the same tree, equal to a reference that applied all moves in timestamp order, and the tree had no cycle. The longest order key had 4 characters.
One late move older than all 9,977 moves in the log took 167 ms.
Text of one note of 100,000 words (665 kB): the merge document loaded in 1.1 ms and gave its text in 1.1 ms. 500 offline edits on each device, 100 of them in the same 1,000 characters, gave updates of 9.5 kB and merged in 1.7 ms. Both devices got the same text, and no inserted word was lost.
A save of the whole text, where the core finds the change, took 1.3 ms. After 21,000 edits the snapshot was 1,448 kB and loaded in 0.9 ms.
1,000,000 notes with the size distribution of ADR-001 and 3 edit sessions each: 289 MB of text, 772 MB of full snapshots (2.67 times the text, about 480 bytes extra for each note), 558 MB with the history trimmed (1.93 times). A typical note loaded in 0.007 ms.
The spike did not test encryption, the network, or a real editor. The data was synthetic.

## Decision
Each change is an operation with a hybrid logical clock timestamp and a device id. The order of (timestamp, device) is the same total order on each device.
Tree: each create, move, and delete is a move operation (Kleppmann et al., 2021). A device applies the moves in timestamp order. For a move older than its last applied move, it undoes the newer moves, applies the old one, and applies the newer ones again. A move that makes a cycle is skipped on each device.
Delete is a move to a trash node. Restore is a move out of it.
Order of siblings: each item has a fractional order key between the keys of its neighbours, and ties sort by item id. A move writes one key.
Fields such as the state, dates, and tags: the newest write wins, for each field of each item.
Text: each item has one Loro document for its text. The two devices merge the text with no conflict.
SQLite holds the current plain text, tree, and fields as the truth for reading, search, and export (ADR-001). The move log and the Loro documents are the data for the merge.
The editor or the command gives the two neighbour keys for a move, so that a move does not read all siblings.
A merge runs in the background in one transaction.
Phase 1 has one device, but it writes the timestamps, the move log, the order keys, and the Loro documents, so that sync needs no migration.

## Consequences
The tree has no cycle and each device gets the same state, with no question to the user.
Two edits of the same text on two devices both stay. Two moves of the same item: the newest wins.
Delete, trash, and restore are one mechanism. Undo can reverse each move and each text edit.
The relay server only keeps and passes encrypted batches of operations and snapshots.
Storage: the merge documents are about 2.7 times the text, also for short items. With 1,000,000 items the store is about 1.6 GB to 1.9 GB with the FTS index of ADR-001.
To make it smaller, trim the history of a merge document to the version that each device has, or keep the plain text in one place only. Do this before the first phone platform.
The move log is kept from the oldest version that a device can still send. A device that was offline longer than a limit loads a snapshot and does not merge its moves.
A merge of a late move costs time in proportion to the moves after it: 167 ms for about 10,000 moves.
A clock that is far in the future on one device can win each field. The hybrid logical clock must limit how far a timestamp can be ahead of the local time.
The spike code is not kept. The tests of the core must test the same cases again: interleaved moves, cycle pairs, a late move, and concurrent text edits.
