---
id: F031
title: MCP tool server over stdio with undoable changes
status: planned
phase: P03
tags: [ai, cli]
decisions: [ADR-016, ADR-011]
files: []
---

## Goal
`chaoz mcp` is an MCP tool server over stdio for Claude Desktop, Claude Code and other agents; its tools are the commands of the user, and the user can undo each change (ADR-016, ADR-011, principle 9).

## Requirements
- Tools: search, list notes, read a note (text or outline with item ids), create a note, change the text of a note or item, add, move, check and delete items, convert a note (ADR-023).
- The tools live in the core so that F033 uses the same set.
- Each tool call that changes data is one change set in the core; Edit › Undo AI Change in the app reverses the newest one, also after a restart.
- A JSON configuration example for Claude Desktop and Claude Code in the README.
- Tests: call each tool over stdio with JSON-RPC and check the store, then undo the change set.

## Acceptance
