---
id: F042
title: Global and per-user storage limits that the clients see
status: done
phase: P03
tags: [server, sync, app]
decisions: []
files: [server/src/sync.rs, server/src/attach.rs, server/src/accounts.rs, server/src/admin.rs, server/src/config.rs, server/src/mcp.rs, server/src/oauth.rs, server/tests/storage.rs, sync/src/lib.rs, ffi/src/lib.rs, cli/src/main.rs, app/Chaoz/Sources/ChaozApp/Sync.swift, docs/server.md]
---

## Goal
The server limits the storage of all users together and of each user, and the clients know the limits before they hit them. The data directory of the server has no limit of its own on the node (ops F026), so the server itself must keep the total under a configured size.

## Requirements
- A global limit: the bytes of all stores of users and all attachments together. A batch or an attachment part that would pass it gets a refusal with a clear code, also for a user under the own limit.
- A limit for each user, as limits.store_bytes is now, with a default and a value for each account that the administrator sets on /admin.
- The server tells each client its use and its limit: an endpoint for the account and a field in the sync answers. The app and chaoz-sync show the use, warn near the limit, and show the refusal in plain words.
- /admin shows the total use against the global limit, and the use of each user against the limit of that user.
- A note that the server refused stays on the device and syncs when there is room again.
- Tests: each refusal, the numbers in the answers, and the admin pages.
- The next server version (minor step, ADR-032).

## Acceptance
Each account has a storage limit: limits.store_bytes (1 GiB), or the value that the administrator sets on /admin (users.store_bytes, POST /admin/users/limit, a size such as 2 GiB, empty for the default). limits.total_bytes (CHAOZ_SERVER_TOTAL_BYTES, 0 = no limit) limits the store files and attachments of all accounts together. A batch or an attachment that would pass the limit of the owner gets 507 limit_store, and one that would pass the total limit gets 507 limit_server, also for an account under its own limit. MCP writes get the same check. The answers of POST /v1/sync/notes/ID, GET /v1/sync/notes, and GET /v1/account have storage {used, limit, room}. chaoz-sync keeps a refused note on the device (Report.full, waiting), goes on with the fetch, and sends the note at the next sync with room. The app shows the use in Settings, a warning in the status line when the room is under a tenth of the limit, and a full storage at once. chaoz sync prints the use and the warnings. /admin shows the total use against the total limit and each user's use against that user's limit. Tests: server/tests/storage.rs (both refusals, the numbers, the attachment refusal, the audit log), server/tests/admin.rs (the limit form), sync/tests/client.rs (a note waits and syncs later), admin::parse_size. Server 0.2.0, core 0.2.0, app 0.1.1.
