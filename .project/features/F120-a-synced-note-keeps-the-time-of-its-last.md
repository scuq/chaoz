---
id: F120
title: A synced note keeps the time of its last change, so Today lists only the notes changed today
status: done
phase: P03
tags: [core, sync]
decisions: []
files: [core/src/store.rs, core/tests/notes.rs]
---

## Goal
A note that a device receives by sync keeps the time of its last change. Before, the merge of its text set the changed time to the time of the merge, so on a new iPhone each note was in Today and showed 'now'. Each local text change of Loro now carries its time (set_next_commit_timestamp, with a merge interval of 60 s), and a merge sets the changed time to the newest merged change. Text from before this change has no time: a merge of it keeps the time of the moves and task states, which is the creation or the last move.

## Requirements

## Acceptance
Met on 2026-12-30: core/tests/notes.rs a_merged_note_keeps_the_time_of_its_change: a note made and changed on one device and merged on a second device a week later is not in ChangedSince of the day before the merge and has the time of its last change; a later change merged moves the time on. All core tests pass.
