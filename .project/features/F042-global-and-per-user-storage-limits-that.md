---
id: F042
title: Global and per-user storage limits that the clients see
status: planned
phase: P03
tags: [server, sync, app]
decisions: []
files: []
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
