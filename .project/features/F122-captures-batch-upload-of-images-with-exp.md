---
id: F122
title: Captures: batch upload of images with expiry and a hard delete
status: planned
phase: P06
tags: [core, mcp, server, security]
decisions: [ADR-050]
files: [core/src/attach.rs, core/src/notes.rs, core/src/lib.rs, mcp/src/lib.rs, mcp/src/guide.md, server/src/attach.rs, server/src/mcp.rs, server/src/sync.rs, server/src/config.rs, core/tests/notes.rs, server/tests/mcp.rs, docs/server.md]
---

## Goal
nyx24 uploads a session of captures in a few calls, and a capture leaves no bytes after it is parsed or expires.

## Requirements
- A tool add_captures for the inbox note (#nyx24/inbox): up to 20 captures per call; each has a text (the JSON meta of nyx24: source replay, time, kind, pHash) and one image in Base64. PNG, JPEG or WebP, at most 2 MB each and 24 MB per call.
- Bytes that the store has already (same SHA-256) are not stored twice; a capture with a pHash that is in the inbox already gives its id back and stores nothing.
- Each capture item gets the line (expires YYYY-MM-DD HH:MM UTC), 14 days by default, 1 to 30 with days. The server removes expired captures each hour, as F101 does for files.
- A tool delete_captures (ids, or all with state parsed) removes the items with no trash. The bytes go when no other text refers to them; old versions keep the text but the image is gone (404). The history of the note records the delete with the count.
- The agent marks a capture parsed with check_item; nyx24 sees the state and does not upload it again.
- Limits: a capture counts against the storage of the owner; the endpoint token of nyx24 has create and change rights only in the scope #nyx24.

## Acceptance
50 captures of 200 KB upload in 3 calls. A second upload of the same frame stores nothing. delete_captures leaves no sealed attachment and a download gives 404; a version before the delete has no image. An expired capture goes without a call. A capture outside #nyx24/inbox is refused.
