---
id: ADR-040
title: The administrator sees the connections of each user, with no content
status: accepted
date: 2026-12-07
tags: [server, admin, audit]
superseded_by:
files: []
---

## Context
ADR-033 gives the administrator the accounts, the storage, and the sessions, but no log of the use. An operator of a public server must see from where and how often each user, device, and AI agent connects, to find stolen tokens and abuse. The audit log has one row for each MCP tool call with the note id, which is content that the administrator must not see.

## Decision
The server keeps a connection log: one counter row for each day, user, kind (web, device, agent), source, address, and way of sign-in, with the numbers of connects and requests and the first and last time. It keeps no note id, no tool name, and no text. The counts stay in memory and go to the database each minute. The page /admin/connections and the command chaoz-server connections show it. connection_log_days (default 90) removes old rows; 0 keeps no log. The address is the client address of ADR-027.

## Consequences
The administrator sees the addresses of the users, which are personal data: the docs tell the operator to set the retention. A server that stops hard loses the counts of at most one minute. A new kind of connection must call connections::seen to show in the log. The admin page never reads the mcp_call rows of the audit log.
