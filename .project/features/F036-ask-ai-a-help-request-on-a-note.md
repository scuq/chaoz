---
id: F036
title: Ask AI: a help request on a note
status: done
phase: P03
tags: [ai, app, core]
decisions: [ADR-030]
files: [core/src/help.rs, core/src/lib.rs, core/src/store.rs, core/src/peer.rs, core/src/error.rs, core/tests/help.rs, mcp/src/lib.rs, mcp/src/local.rs, mcp/tests/tools.rs, server/src/mcp.rs, server/src/sync.rs, sync/tests/client.rs, ffi/src/lib.rs, app/Chaoz/Sources/ChaozApp/Help.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/NoteList.swift, app/Chaoz/Sources/ChaozApp/History.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/Sync.swift, app/ChaozShared/Tests/ChaozSharedTests/HelpTests.swift, docs/server.md, README.md]
---

## Goal
The user marks a note of either kind as a help request for the AI, and an agent finds it, does the work, and answers (ADR-030).

## Requirements
- Note > Ask AI (Option-Command-A) stores a request text on the note. The request is shared data of the note and syncs.
- The note list marks a note with an open request. The note shows the request, its state, and the answer above the text or the outline, with Cancel.
- The tools open_requests, take_request, and finish_request, in the scope of the endpoint. finish_request stores the answer and the versions that the agent made.
- The answer has a command Show Changes, which opens the history at those versions (F034).
- Test of the example of the owner: a note with a pasted screenshot and the request 'make a clean note of this'. A scripted agent reads the image, rewrites the note, and finishes the request. The change shows on the client, and a restore brings the first text back.

## Acceptance
core/tests/help.rs: a request syncs in the batch of its note, goes from open to taken to done, and a new request replaces it. A take and a cancel at the same time give the same request on both stores. A read-only note and an item take no request, and a note in the trash is not in the open list. mcp/tests/tools.rs: open_requests, take_request, and finish_request through LocalBackend. A read-only connection sees the request but cannot take it. sync/tests/client.rs runs the example of the owner: a note with a pasted PNG asks 'make a clean note of this'. A scripted agent on an MCP endpoint lists the request, takes it, gets the image, rewrites the note, and finishes it. The laptop syncs and gets the clean text, the answer, and the versions of the agent. A restore of the version before the agent brings the first text back. HelpTests checks the texts of the bar, the list mark, Show Changes, and the request in a store through the FFI. Not tested: the bar, Note › Ask AI, and the history at the version of the agent in the running app.
