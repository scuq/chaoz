---
id: P03
title: Phase 3: server for sync and AI connectors
status: planned
---

## Goal
One server in Rust, built from the core (principles), that relays the encrypted changes between the devices of the owner (ADR-009, ADR-004) and gives the AI agents of the owner (Claude, ChatGPT) the tools of chaoz (ADR-011): local MCP over stdio for Claude Desktop and Claude Code, and a remote MCP endpoint for ChatGPT connectors. A note can ask the AI for help, and the agent answers through the same tools, with undo.

## Exit criteria
Two Macs of the owner edit the same notes offline and online and get the same state with no question; a dump of the server shows no title, tag or text.
Claude Code with `chaoz mcp` finds a note, reads it, adds items to its outline and answers its AI request; the owner undoes the change in the app.
ChatGPT with the chaoz connector does the same, only while the owner allows AI access and one device of the owner is online.
The server runs as one container on a small VPS with HTTPS, and a restore of its backup works.
