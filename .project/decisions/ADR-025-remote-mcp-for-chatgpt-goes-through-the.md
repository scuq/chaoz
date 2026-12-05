---
id: ADR-025
title: Remote MCP for ChatGPT goes through the server to an online device of the owner
status: rejected
date: 2026-12-05
tags: [ai, server, sync]
superseded_by:
files: []
---

## Context
The owner wants the agents of ChatGPT and Claude to work on the notes (2026-12-05). Claude Desktop and Claude Code start a local tool server over stdio, which ADR-007 already plans: the command-line tool as the MCP server. As far as known on 2026-12-05, ChatGPT connects only to a remote MCP server over HTTPS with OAuth. OpenAI then reads the notes that the agent asks for; that is the choice of the owner. But ADR-009 and principle 8 say that the server never sees plain text, and the only copy in plain form is on the devices.

## Decision
Proposed, not accepted: the owner decides between these.
- A (proposed): the server has a remote MCP endpoint with OAuth 2.1 for the one owner of the account. It keeps no data: it passes each tool call over the WebSocket of ADR-024 to an online device of the owner, which runs the tool on its store and gives the answer back. The call and the answer are in plain form in the memory of the server for the time of the call, and never on its disk or in its logs. AI access is off by default; the owner turns it on in the app for a time or until turned off, and the app shows each call in an AI log.
- B: no endpoint on the server. The Mac runs `chaoz mcp --http` on localhost, and the owner makes it public with a tunnel of their own (for example cloudflared). The server stays blind, but the Mac must be on and the tunnel is the job of the owner.
- C: only Claude over stdio now; ChatGPT waits.

## Consequences
With A, ADR-009 gets one exception: plain text in the memory of the server during an AI call that the owner allowed, and principle 8 must say so. A device of the owner must be online for each call in all options. All options use the same tool set as the stdio server, so the tools are written once in the core.
