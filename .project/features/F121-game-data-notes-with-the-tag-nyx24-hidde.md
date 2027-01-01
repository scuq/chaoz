---
id: F121
title: Game data notes with the tag nyx24, hidden from the lists, in the view Game Builds
status: done
phase: P06
tags: [core, web, app, mcp]
decisions: [ADR-050]
files: [core/src/notes.rs, core/src/search.rs, core/src/backup.rs, core/src/lib.rs, mcp/src/lib.rs, mcp/src/local.rs, server/src/mcp.rs, ffi/src/lib.rs, web/app/core/src/lib.rs, web/app/src/worker.js, web/app/src/Sidebar.svelte, web/app/src/App.svelte, app/ChaozShared/Sources/ChaozShared/Sidebar.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, core/tests/notes.rs, core/tests/search.rs, mcp/tests/tools.rs, web/app/test/e2e.mjs, README.md]
---

## Goal
Notes of nyx24 stay out of the normal notes of the user and have their own view.

## Requirements
- A note with #nyx24 or a tag below it is a game data note (ADR-050). NoteFilter::GameData lists it.
- All, Todo, Today, the tag list and search leave it out; Game Builds, Archived and Trash show it. A search inside Game Builds finds it.
- Agents get it from list_notes, index, search and read_note with game: true, in the scope of the endpoint.
- The backup and the export keep it. The check uses the tag index, as ai-memory does.

## Acceptance
Notes with the tag #nyx24 or #nyx24/… are not in All, Todo, Today, the tag list, or search, and show in Game Builds, Archived, and Trash (core test a_game_data_note_is_only_in_game_builds, search test, e2e step). A search inside Game Builds finds them. Agents get them with game: true (mcp test an_agent_finds_the_game_data_notes). The backup keeps them. The core bench passes: list 4.65 ms p99 of 300 ms, search 46.7 ms p99 of 50 ms; the web list of 3,002 notes and search are in budget.
