---
id: F035
title: MCP endpoints of the server for AI agents
status: planned
phase: P03
tags: [ai, server]
decisions: [ADR-030, ADR-028]
files: []
---

## Goal
A user makes an MCP endpoint on the server, and an agent of Claude or ChatGPT works on the notes in its scope over the internet (ADR-030).

## Requirements
- Settings > AI Endpoints: make an endpoint with a name, a scope (all notes, one tag, or selected notes, with or without shared notes), rights (read, write, create), and an end date. The app shows the address to copy. A switch turns the endpoint off.
- The server gives MCP over HTTP at the path of the endpoint, with OAuth (F030), and with one long token for agents that cannot do OAuth.
- The tools of the core: search, list and read notes with outline and attachments, get an image, create a note, change text, add, move, check, and delete items, list versions.
- Each call that changes a note is one change set with a version before and after it, with the endpoint as the author (F034).
- The audit log shows each call: the time, the endpoint, the tool, and the note. The app shows the log.
- Tests: an MCP client over each HTTP version. A call out of scope fails. A read-only endpoint cannot write. Then a test with a Claude connector and a ChatGPT connector against a test server.
- An endpoint with shared notes in its scope works on the store of each owner (ADR-031). The server limits the stores and the time of one search.

## Acceptance
