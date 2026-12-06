---
id: F054
title: Web client: sign-in and sync with the server
status: planned
phase: P04
tags: [web, sync, server]
decisions: [ADR-034, ADR-028, ADR-029]
files: [web/app/, sync/, server/src/]
---

## Goal
The web client is a device of its user: it signs in, gets the notes of the user, and syncs each change with no user action, as the app does. Today a new client has an empty store (F048).

## Requirements
- The client signs in through the pages of ADR-028, and the server knows it as a device that the user can revoke.
- The sync of the crate sync runs in the worker with fetch and the live channel of the server. The blocking HTTP client and the keychain of the crate are not in the browser build.
- Note batches, personal data, and attachments sync as in the app. Attachments go in parts, and the files are those of F051.
- With no network the client works on, and it syncs when the network is back. A change shows on a second online device inside the budget of principle 1.
- The first sync starts only after the gate of ADR-035, and the client shows its progress.
- Tests against a server of the test suite with two clients: a browser and the command-line tool.

## Acceptance
