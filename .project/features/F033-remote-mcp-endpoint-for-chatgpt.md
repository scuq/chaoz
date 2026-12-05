---
id: F033
title: Share a note read-only or read-write
status: planned
phase: P03
tags: [app, server, sync]
decisions: [ADR-029, ADR-031]
files: []
---

## Goal
The owner of a note shares it with other users of the server, read-only or read-write, and the server holds each user to the role (ADR-029).

## Requirements
- Note > Share: add a user by name with the role read or write, change the role, remove the user. A member can leave.
- The sidebar has a filter Shared. The note list and the note show the owner and the role.
- A read-only note cannot be edited in the app or through the command-line tool.
- The server refuses a change and a read with no right, also for an attachment and a version. The end of a share stops the sync of that note for the member at once.
- Pin and archive of a shared note are personal.
- Tests with three accounts: read, write, a refused write, a role change while a member is offline, and the end of a share.
- A shared note stays in the store of its owner (ADR-031). The server gives the batches and the searches of a member to that store. A move between notes of two owners goes as two batches.

## Acceptance
