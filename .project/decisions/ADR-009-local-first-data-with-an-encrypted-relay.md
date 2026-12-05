---
id: ADR-009
title: Local-first data with an encrypted relay server
status: superseded
date: 2026-12-04
tags: [sync, store]
superseded_by: ADR-026
files: [docs/principles.md]
---

## Context
The owner fixed this decision before docs/principles.md. That document says that each fixed decision gets a decision record when the first features are filed. The user has one person, many devices, and private and work material in the same store.

## Decision
Each client holds all item text and metadata and does search, load, and save on the device. A client can download large attachment originals on demand. The server keeps and passes encrypted changes between the devices and never sees plain text, also not titles or tags. The only plain data on the server are accounts, devices, sizes, and the times of reminders. Sync starts and runs with no action from the user.

## Consequences
Capture, edit, search, and export work offline (principle 8). All merges happen on the devices (ADR-004). The server cannot do a search or a backup that it can read. Key recovery is an open question before sync.
