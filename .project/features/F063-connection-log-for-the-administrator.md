---
id: F063
title: Connection log for the administrator
status: done
phase: P03
tags: [server, admin, audit]
decisions: [ADR-040]
files: [server/src/connections.rs, server/src/admin.rs, server/src/app.rs, server/src/config.rs, server/src/lib.rs, server/src/mcp.rs, server/src/oauth.rs, server/src/serve.rs, server/src/store.rs, server/src/web.rs, server/src/main.rs, server/tests/admin.rs, docs/server.md]
---

## Goal
The administrator sees from where and how often each user, device and AI agent connects, with no content.

## Requirements

## Acceptance
/admin/connections shows a web sign-in, a device (sync requests and live channel), and an AI agent (initialize with its client name, and a call) with the address 127.0.0.1 and the right counts; it shows no tool and no note; a forwarded address from a peer that is not a trusted proxy does not show; a user who is not the admin gets no page; rows older than connection_log_days go; chaoz-server connections prints the log. Test: server/tests/admin.rs the_administrator_sees_from_where_and_how_often_users_connect.
