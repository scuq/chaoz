---
id: ADR-024
title: The relay server: one Rust binary with SQLite, HTTPS and WebSocket, keys only on the devices
status: proposed
date: 2026-12-05
tags: [sync, server, core]
superseded_by:
files: []
---

## Context
Phase 3 brings the relay server of ADR-009: the devices of one person exchange encrypted operations (ADR-004), and the server never reads them. The principles say that the command-line tool and the server are built from the same core. The owner asked on 2026-12-05 to build the server part first, also for the AI connectors (ADR-025). The load is one person with a few devices: thousands of operations a day, not millions.

## Decision
- A crate server/ in the workspace builds one static binary: Rust, tokio, axum, rustls. It runs as one container behind HTTPS.
- The server keeps one SQLite file: accounts, devices, an append-only log of encrypted batches for each account (sequence number, device, size, bytes), the newest encrypted snapshot of each device, and the plain times of reminders. It keeps no title, tag, text or item id in plain form.
- Protocol: POST /v1/batches uploads one encrypted batch and gets its sequence number; GET /v1/batches?after=N downloads the batches after N; a WebSocket /v1/live tells the online devices about a new sequence number. A device that was offline too long downloads a snapshot first (ADR-004).
- The core gets a sync module: it exports the operations since the last upload (moves with their clock, field writes, Loro updates) as a batch, and imports batches in one transaction. The app runs it in the background with no action of the user (principle 8).
- Encryption in the core: an account key of 32 random bytes exists only on the devices. Each batch and snapshot is sealed with XChaCha20-Poly1305 and a random nonce. The server sees sizes and sequence numbers only.
- Devices: each device has an Ed25519 key and signs its requests. A new device joins with a short pairing code from a device of the account, which gives it the account key, encrypted to the X25519 key of the new device. At setup the user gets a recovery code that holds the account key; it answers the open question of key recovery.

## Consequences
The server is small, has no plain data and needs no migration of item data. A lost recovery code and lost devices lose the data, by design. SQLite limits the server to one machine, which is enough for one person; a bigger server can change the storage behind the same protocol. The core must test the export and import of batches with the cases of ADR-004 before the server goes live.
