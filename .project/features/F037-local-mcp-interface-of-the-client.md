---
id: F037
title: Local MCP interface of the client
status: done
phase: P03
tags: [ai, cli]
decisions: [ADR-030, ADR-016]
files: [core/src/store.rs, core/src/version.rs, core/src/help.rs, core/tests/two_handles.rs, mcp/src/lib.rs, mcp/src/local.rs, cli/Cargo.toml, cli/src/main.rs, cli/src/mcp.rs, cli/tests/mcp.rs, ffi/src/lib.rs, server/src/mcp.rs, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/Help.swift, app/ChaozShared/Tests/ChaozSharedTests/HelpTests.swift, Cargo.lock, README.md]
---

## Goal
An agent that supports only local connections uses the same tools on the store of the device, with no server and no account (ADR-030).

## Requirements
- `chaoz mcp` gives the tools of the core over stdio, as the agent tool starts it (ADR-016).
- `chaoz mcp --http PORT` gives them over HTTP on a loopback address only, with a token that the command prints.
- A change by a local agent is one change set that Edit > Undo AI Change takes back, also after a restart.
- The README has the configuration for Claude Desktop and Claude Code.
- Tests: each tool over stdio with JSON-RPC, then the undo.

## Acceptance
cli/tests/mcp.rs starts chaoz mcp on a scratch store and calls each of the 14 tools over stdio with JSON-RPC: initialize, tools/list, ping, search, list_notes, read_note, get_image, open_requests, take_request, change_text, add_item, move_item, check_item, delete_item, create_note, finish_request, and list_versions. The versions name the client from initialize. After the process ends, a new Store takes back the 5 changes of the agent one by one, until the note, its items, and its task states are as before. An edit of the app after the agent turns the undo off, and the agent reads that edit. --read-only lists no tool that writes. With --http 0, only a request with the printed token and a loopback Host and Origin works. core/tests/two_handles.rs: two handles of one store file with one device id lose no text change, move, or task state. The store catches up on each batch, and with no catch-up the test fails with a duplicate move stamp. HelpTests checks the title of Edit › Undo AI Change. Not tested: Claude Desktop and Claude Code as clients, and the menu item in the running app.
