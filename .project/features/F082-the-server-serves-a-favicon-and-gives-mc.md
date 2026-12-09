---
id: F082
title: The server serves a favicon and gives MCP clients the chaoz icon
status: done
phase: P03
tags: [server, mcp]
decisions: []
files: [server/src/web.rs, server/src/mcp.rs, mcp/src/lib.rs]
---

## Goal
An MCP client such as ChatGPT shows the chaoz icon next to the connector, not a broken image.

## Requirements

## Acceptance
GET /favicon.ico, /favicon.svg, /icon-192.png, /icon-512.png and /apple-touch-icon.png answer 200 with the chaoz icon; each server page links the icon; initialize of an MCP endpoint gives serverInfo.icons with full addresses; server/tests/mcp.rs checks both.
