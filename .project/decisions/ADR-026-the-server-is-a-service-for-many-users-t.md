---
id: ADR-026
title: The server is a service for many users that reads the notes, with encryption in transit and at rest
status: accepted
date: 2026-12-05
tags: [server, sync, store]
superseded_by:
files: []
---

## Context
ADR-009 made the server a blind relay: it kept encrypted changes and held no key. On 2026-12-05 the owner changed the direction. The server is a public internet service for many users. Users share notes with each other, read-only or read-write. AI agents such as Claude and ChatGPT work on the notes over the internet, also when no device of the user is online. The example of the owner: write a note on the client, paste screenshots, mark it as an AI help request. An agent picks the request up later, reads the images, and writes a clean note, which syncs back. With many users and many agents the server is a shared memory. A server that cannot read the notes cannot check rights on content, search, make versions, or serve an agent. The owner accepts that the server reads the content, if the content is encrypted on the disk of the server.

## Decision
- Each client still holds all its notes and does capture, edit, search, and export on the device, also offline. chaoz still works with no server.
- The server holds a readable copy of each synced note. It merges changes, checks rights, searches, makes versions, and serves agents.
- Many users have accounts on one server. One person can run a server for one user.
- All traffic uses TLS. All note data, the search index, and the attachments are encrypted on the disk of the server. The server process holds the key in memory. The key does not come from the data disk (ADR-027).
- The server runs no AI model and has no AI subscription (ADR-030).

## Consequences
The operator of the server, and an attacker who controls the running server, can read all notes on it. A stolen disk or backup shows no content without the key. The user must trust the operator, so self-hosting is a first-class case. Encryption on the client before upload, the account key, and the recovery code of the rejected ADR-024 go away. Server-side checks of rights, search, versions, and agents become possible. Principle 8 and the fixed decision on local-first data change. The non-goal 'work in a team' changes to: sharing of notes is in scope, a team workspace product is not. An option to keep one note on the device only is an open question. ADR-009 is superseded.
