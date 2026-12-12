---
id: F087
title: An agent finds the note that exists before it makes a new one
status: done
phase: P03
tags: [mcp, server]
decisions: []
files: [mcp/src/lib.rs, mcp/src/guide.md, mcp/tests/tools.rs, server/tests/mcp.rs, docs/server.md, README.md]
---

## Goal
An agent changes the note that exists and does not make a second note with the same title. search gives the title of each note that it finds. create_note refuses a title that a note in the connection has, and gives the id of that note. With new: true, create_note makes the note all the same. The guide and the instructions tell the agent to search before it makes a note.

## Requirements

## Acceptance
mcp/tests/tools.rs: search gives the title of each hit; create_note with the title of a note that exists (other tags, other case) is an error with the id of that note and makes nothing; a different title and new: true make a note. server/tests/mcp.rs: the same refusal over an endpoint with a tag scope. The guide and the instructions tell the agent to search before it makes a note.
