---
id: F092
title: AI memory: notes with the tag ai-memory for agents, hidden from the user, in their own view
status: done
phase: P03
tags: [core, mcp, web, app]
decisions: [ADR-044]
files: [core/src/notes.rs, core/src/search.rs, core/src/backup.rs, core/src/lib.rs, mcp/src/lib.rs, mcp/src/local.rs, mcp/src/guide.md, server/src/mcp.rs, ffi/src/lib.rs, web/app/core/src/lib.rs, web/app/src/Sidebar.svelte, web/app/src/App.svelte, app/Chaoz/Sources/ChaozApp/Sidebar.swift, core/tests/notes.rs, core/tests/search.rs, mcp/tests/tools.rs, server/tests/mcp.rs, web/app/test/e2e.mjs, README.md, docs/server.md]
---

## Goal
Agents leave memory for each other in notes tagged #ai-memory. The user does not see these notes in the lists, the tag list or search, only in the view AI Memory.

## Requirements
- A note with #ai-memory or a tag below it, in its text or an item, is AI memory.
- The lists, the tag list and the search of the web client and the Mac app leave it out; the view AI Memory shows it; Archived and Trash still show it.
- list_notes, search and read_note give it to agents with memory: true, within the scope of the connection.
- The backup keeps it.
- The guide and the instructions tell agents how to use it.

## Acceptance
A note with #ai-memory (or a tag below it, in its text or an item) is only in the view AI Memory, and in Archived or Trash when it is there; All, Todo, Today, the tag views, the tag list and search leave it out (core/tests/notes.rs, core/tests/search.rs, e2e.mjs). list_notes, search and read_note give it to agents with memory: true, within the scope of the endpoint (mcp/tests/tools.rs, server/tests/mcp.rs). The backup keeps it. The guide and the instructions tell agents to read the memory first and keep one short note per subject. The memory check uses the tag index; the list and search benchmarks stay in their budgets.
