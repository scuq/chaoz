---
id: F062
title: Welcome notes of a new account
status: done
phase: P03
tags: [server, welcome]
decisions: [ADR-039]
files: [server/welcome/, server/src/welcome.rs, server/src/lib.rs, server/src/accounts.rs, server/src/web.rs, server/tests/welcome.rs, server/tests/accounts.rs, web/app/test/sync.mjs, docs/server.md, README.md]
---

## Goal
The server makes three notes for a new account: a text note, an outline, and how to connect ChatGPT or Claude.

## Requirements

## Acceptance
A sign-up that makes an account makes three welcome notes in its store: a text note, an outline with two levels and open and done tasks, and how to connect ChatGPT or Claude. A device gets them with the first sync, the welcome note first, and a second browser of the account shows them. A new way to sign in for the same account and an account of the operator make no notes. With no room the sign-up goes on and the audit log gets welcome_failed. server/tests/welcome.rs and web/app/test/sync.mjs cover these cases.
