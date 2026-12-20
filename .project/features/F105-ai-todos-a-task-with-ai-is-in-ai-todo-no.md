---
id: F105
title: AI todos: a task with @ai is in AI Todo, not in Todo
status: planned
phase: P03
tags: [core, web, app, mcp]
decisions: [ADR-047, ADR-021]
files: [core/src/markdown.rs, core/src/notes.rs, mcp/src/lib.rs, mcp/src/guide.md, server/src/mcp.rs, web/app/src/lib/styler.js, web/app/src/Sidebar.svelte]
---

## Goal
The user sees their own tasks in Todo, and the tasks of agents apart in AI Todo.

## Requirements
- The core marks each open task human or ai (@ai as the first word after the box); filters Todo (human) and AITodo; 'derived' goes up.
- Sidebar of the web client and the Mac app: Todo and AI Todo with counts.
- MCP: a new task of an agent gets @ai; the argument for=human leaves it out. The guide and the instructions say when to use for=human.
- The editor shows @ai as a chip.

## Acceptance
