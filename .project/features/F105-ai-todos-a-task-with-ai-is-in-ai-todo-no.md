---
id: F105
title: AI todos: a task with @ai is in AI Todo, not in Todo
status: done
phase: P03
tags: [core, web, app, mcp]
decisions: [ADR-047, ADR-021]
files: [core/src/markdown.rs, core/src/notes.rs, core/src/chunks.rs, core/tests/notes.rs, ffi/src/lib.rs, web/app/core/src/lib.rs, mcp/src/lib.rs, mcp/src/guide.md, mcp/tests/tools.rs, web/app/src/lib/styler.js, web/app/src/editor.css, web/app/src/Sidebar.svelte, web/app/src/App.svelte, web/app/test/styler.test.mjs, web/app/test/e2e.mjs, app/Chaoz/Sources/ChaozApp/Sidebar.swift]
---

## Goal
The user sees their own tasks in Todo, and the tasks of agents apart in AI Todo.

## Requirements
- The core marks each open task human or ai (@ai as the first word after the box, or at the start of an outline item); filters Todo (human) and AiTodo; 'derived' goes to 3 and open_tasks gets a column kind.
- Sidebar of the web client and the Mac app: Todo and AI Todo.
- MCP: a new open task of an agent (create_note, change_text, add_item, add_items) gets @ai; the argument for=human leaves it out. The guide and the instructions say when to use for=human.
- The editor shows @ai as a chip.

## Acceptance
A task line or outline item that starts with @ai is in AI Todo and not in Todo; without @ai it is in Todo (core/tests/notes.rs ai_todos_are_apart_from_the_todos_of_the_user). An older store gets the column kind and its AI todos at open (derived 3). The MCP tools put @ai on each new open task of an agent and leave it off with for: human; tasks that were there stay (mcp/tests/tools.rs the_new_tasks_of_an_agent_are_ai_todos). The web client and the Mac app show AI Todo in the sidebar (e2e); the editor shows @ai as a chip (styler test). The guide and the instructions say when to use for: human.
