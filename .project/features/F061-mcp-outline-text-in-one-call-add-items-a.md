---
id: F061
title: MCP: outline text in one call, add_items, and a guide for agents
status: done
phase: P03
tags: [mcp, core, server]
decisions: [ADR-023]
files: [core/src/outline_text.rs, core/src/lib.rs, core/src/notes.rs, core/tests/notes.rs, mcp/src/lib.rs, mcp/src/local.rs, mcp/src/guide.md, mcp/tests/tools.rs, server/src/mcp.rs, server/tests/mcp.rs, cli/tests/mcp.rs, docs/server.md, README.md]
---

## Goal
An agent makes a whole outline in one call and reads one guide of the format of chaoz, with layouts for repo notes and reference code.

## Requirements

## Acceptance
The core parses a Markdown list into outline items with levels and task states (parse_outline, Store::add_outline), with the rules of a paste in the apps. create_note takes an outline, and add_items adds many items in one change, below a parent or after an item, at most 5000. The read-only tool guide gives the format of chaoz and the layouts of repo and reference-code notes, and the instructions of initialize tell the agent to read it. Notes with the same changed time list the newest id first. Tests in core, mcp, cli and server pass, and chaoz mcp makes a nested outline in one call.
