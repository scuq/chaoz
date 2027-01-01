---
id: F125
title: Endpoint preset for nyx24 and the setup in the guide
status: done
phase: P06
tags: [server, mcp, app, web]
decisions: [ADR-050]
files: [server/src/mcp.rs, mcp/src/lib.rs, mcp/src/guide.md, ffi/src/lib.rs, web/app/src/SettingsDialog.svelte, app/Chaoz/Sources/ChaozApp/Endpoints.swift, docs/server.md, README.md, server/tests/mcp.rs]
---

## Goal
The user connects nyx24 and the agents in a few steps, with the least rights.

## Requirements
- In Settings › AI Endpoints, a preset nyx24: scope the tag nyx24, the rights change and create, the mark tag nyx24, no end date. It makes one endpoint for the nyx24 service (long token chaoz_mcp_) and shows the address for Claude and ChatGPT.
- The service token can only call add_captures, index and read_note on the inbox; the agents get the full tools in the scope.
- docs/server.md and the README describe the preset and the flow of nyx24.

## Acceptance
Settings on the web and Endpoints in the Mac app make the nyx24 endpoint preset: scope #nyx24, write and create, mark nyx24. The long service token can call only add_captures, index, and read_note, and only on #nyx24/inbox. OAuth agents get all tools in the scope. Server test the_nyx24_preset_gives_the_service_the_inbox_and_the_agents_the_scope passes. docs/server.md and README describe it.
