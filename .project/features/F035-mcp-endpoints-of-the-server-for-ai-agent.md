---
id: F035
title: MCP endpoints of the server for AI agents
status: done
phase: P03
tags: [ai, server]
decisions: [ADR-030, ADR-028]
files: [mcp/, Cargo.toml, Cargo.lock, core/src/notes.rs, server/src/mcp.rs, server/src/oauth.rs, server/src/sync.rs, server/src/store.rs, server/src/app.rs, server/src/lib.rs, server/Cargo.toml, server/tests/mcp.rs, server/tests/sync.rs, sync/src/lib.rs, sync/tests/client.rs, ffi/src/lib.rs, ffi/Cargo.toml, app/Chaoz/Sources/ChaozApp/Endpoints.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/Sync.swift, app/ChaozShared/Tests/ChaozSharedTests/EndpointTests.swift, docs/server.md, README.md]
---

## Goal
A user makes an MCP endpoint on the server, and an agent of Claude or ChatGPT works on the notes in its scope over the internet (ADR-030).

## Requirements
- Settings > AI Endpoints: make an endpoint with a name, a scope (all notes, one tag, or selected notes, with or without shared notes), rights (read, write, create), and an end date. The app shows the address to copy. A switch turns the endpoint off.
- The server gives MCP over HTTP at the path of the endpoint, with OAuth (F030), and with one long token for agents that cannot do OAuth.
- The tools of the core: search, list and read notes with outline and attachments, get an image, create a note, change text, add, move, check, and delete items, list versions.
- Each call that changes a note is one change set with a version before and after it, with the endpoint as the author (F034).
- The audit log shows each call: the time, the endpoint, the tool, and the note. The app shows the log.
- Tests: an MCP client over each HTTP version. A call out of scope fails. A read-only endpoint cannot write. Then a test with a Claude connector and a ChatGPT connector against a test server.
- An endpoint with shared notes in its scope works on the store of each owner (ADR-031). The server limits the stores and the time of one search.

## Acceptance
An MCP client in server/tests/mcp.rs talks to an endpoint over HTTP/1.1, HTTP/2, and HTTP/3. With an OAuth token of the scope mcp:ID and with a long token it searches, lists, reads, gets an image, and lists versions. It checks a task, changes text, and creates a note that gets the tag of the scope. A note out of the scope and a write through a read-only endpoint fail. A token of an endpoint gets 403 at the sync routes. Each change has a version before and after it with the endpoint as the author, and the audit log has an mcp_call entry for each call. The note of a different user in the scope changes in the store of its owner. sync/tests/client.rs makes, changes, lists, and deletes an endpoint through the client of the app. The app test checks the form of Settings › AI Endpoints. Not tested: real Claude and ChatGPT connectors against a test server, and the AI Endpoints window against a real server.
