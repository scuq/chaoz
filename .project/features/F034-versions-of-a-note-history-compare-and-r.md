---
id: F034
title: Versions of a note: history, compare, and restore
status: done
phase: P03
tags: [app, server, core]
decisions: [ADR-029]
files: [core/src/version.rs, core/src/wire.rs, core/src/store.rs, core/src/lib.rs, core/tests/versions.rs, server/src/versions.rs, server/src/sync.rs, server/src/config.rs, server/src/app.rs, server/src/lib.rs, server/tests/sync.rs, sync/src/lib.rs, sync/tests/client.rs, ffi/src/lib.rs, app/Chaoz/Sources/ChaozApp/History.swift, app/Chaoz/Sources/ChaozApp/Sync.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/HistoryTests.swift, docs/server.md, README.md]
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
The core keeps versions of a note in the store (table versions): the content of a version is each item with its parent, order key, text, and task state, with the author, the time, and a summary such as '+3 words, 1 item moved'. The server keeps them in the store of the owner (ADR-031): before each batch, the run of edits of a different connection or after a pause (limits.version_pause_seconds, 300) becomes a version; a batch of an agent (a connection with a scope other than account) has a version before and after it; POST /v1/sync/notes/ID/versions is Save Version; GET lists the versions and gives the content of one. The server keeps each version for limits.version_days (30) and then the last one of each day; a version equal to the one before is not kept. Only a user who can read the note sees its history; Save Version needs the right to write. Restore is a set of new local changes (moves with the old keys, texts, states, trash for new items, the note out of the trash), so it syncs and merges; Undo restores the content before. The app has Note > Save Version and Note > History, a window with the versions, the version as Markdown, Compare with the Current Note (added and removed lines), and Restore This Version, which is off for a read-only note. Tests: core/tests/versions.rs restores after text edits, after moves and a deleted branch, and after an agent change set; a restore on one device while a second device edits offline merges with no lost edit; retention and the comparison. server/tests/sync.rs: versions of two devices and around an agent, a second user gets 404, restore and Save Version. sync/tests/client.rs: the client calls. App tests: row texts, the comparison, restore and undo through the store. Not tested: the history window in the GUI against a real server.
