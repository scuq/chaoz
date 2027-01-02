---
id: F128
title: The nyx24 service token reads profile notes
status: done
phase: P06
tags: []
decisions: [ADR-050]
files: [server/src/mcp.rs, server/tests/mcp.rs, docs/server.md, mcp/src/guide.md, README.md, CHANGELOG.md]
---

## Goal
The nyx24 app shows the character sheet in chaoz mode. For that, the service token of the nyx24 preset reads the profile notes (#nyx24/profile) as well as the inbox: index and read_note see them. It still cannot change a profile note: its only write tools, add_captures and delete_captures, work only on an inbox note.

## Requirements
- The access check of the service allows a note with #nyx24/inbox or #nyx24/profile (or a tag below them).
- list (index) of the service gives the inbox notes without a tag, and the profile notes with the tag nyx24/profile; other tags give nothing, AI memory stays hidden.
- add_captures and delete_captures on a profile note are refused, as before.
- Tests in server/tests/mcp.rs; the docs say that the service reads profile notes.

## Acceptance
The long token of the nyx24 preset now reads the profile notes: index with the tag nyx24/profile lists them, read_note gives them (game: true). index with another tag (also nyx24) gives nothing, read_note of another note is refused, add_captures and delete_captures on a profile note are refused, and change_text, check_item and search stay unavailable. server/tests/mcp.rs checks each of these; the MCP tests pass.
