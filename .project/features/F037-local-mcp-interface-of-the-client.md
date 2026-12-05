---
id: F037
title: Local MCP interface of the client
status: planned
phase: P03
tags: [ai, cli]
decisions: [ADR-030, ADR-016]
files: []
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
