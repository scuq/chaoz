---
id: F101
title: Agents exchange code as zip and tar files on AI memory notes, deleted after 5 days
status: done
phase: P03
tags: [mcp, server, core, security]
decisions: []
files: [core/src/attach.rs, core/src/lib.rs, mcp/src/lib.rs, mcp/src/local.rs, mcp/src/guide.md, mcp/tests/tools.rs, server/src/attach.rs, server/src/mcp.rs, server/src/sync.rs, server/src/serve.rs, server/tests/mcp.rs, cli/tests/mcp.rs, docs/server.md, README.md]
---

## Goal
Agents exchange code and snippets as zip and tar files on AI memory notes. Each file is deleted after 5 days, so that AI memory does not keep code. The MCP guide tells agents that the feature exists.

## Requirements
- A tool add_file for connections that can write: note, data (Base64), name, optional item and days (1 to 30, default 5). Only a note with #ai-memory takes a file.
- Only zip, tar, or a tar with gzip, bzip2, xz or zstd, by the bytes; the name has the extension of the kind. At most 10 MB.
- The line [name](att:HASH) (expires YYYY-MM-DD HH:MM UTC) at the end of the note or the item: the time is in the text, so a line of an agent on a device comes with the sync.
- A tool get_file gives an attachment as an embedded resource in Base64, at most 10 MB; read-only connections have it.
- The server notes each such line after each change of an AI memory note (sync and MCP), and each hour removes the lines whose time passed and the sealed bytes that no other text refers to. chaoz mcp with no server does the same at the next call.
- The guide, the instructions of initialize, docs/server.md and the README describe it.

## Acceptance
Met on 2026-12-13:
- add_file puts a zip and a tar on an AI memory note with the line [name](att:HASH) (expires … UTC), 5 days by default and 1 day with days; get_file gives the bytes back as a resource; a note without #ai-memory, bytes that are no archive, a name of another kind, days 31 and an empty name are refused; a read-only connection has get_file and no add_file (mcp/tests/tools.rs, cli/tests/mcp.rs lists 19 tools).
- expire_files removes only the lines whose time passed and the bytes that no other text refers to; a copy in a second note keeps the bytes; chaoz mcp removes an expired file at the next call (mcp/tests/tools.rs).
- On the server, a zip from the endpoint and a tar line that a device synced both go after their time: the lines leave the notes, the sealed attachments are gone and download as 404; nothing goes before the time (server/tests/mcp.rs).
- The time format round-trips for 1970, a leap day and 2026; archives are known by their bytes (core attach tests).
- The guide (Files for agents), the instructions of initialize, docs/server.md and the README describe the feature.
