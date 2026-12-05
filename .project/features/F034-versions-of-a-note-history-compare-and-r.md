---
id: F034
title: Versions of a note: history, compare, and restore
status: planned
phase: P03
tags: [app, server, core]
decisions: [ADR-029]
files: []
---

## Goal
The user sees who changed a note and when, and brings an old version back, also after a change of an agent or of a member (ADR-029).

## Requirements
- The server makes a version after a pause in the edits of one author, before and after each change set of an agent, and on Note > Save Version.
- Note > History lists the versions with the author, the time, and a summary. The user reads a version and compares it with the current note.
- Restore makes a new change that makes the note equal to the version: text, items, states, and attachments. Undo takes it back.
- The server keeps all versions for 30 days and then one for each day. The operator sets the limits.
- A member with the role read sees the history. Only a member with the role write restores.
- Tests: restore after text edits, after moves of items, and after an agent change set. A restore on one device while a second device edits offline merges with no lost edit.
- The versions of a note are in the store of its owner (ADR-031).

## Acceptance
