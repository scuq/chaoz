---
id: F029
title: Relay server: accounts, devices, encrypted batches, live push
status: planned
phase: P03
tags: [server, sync]
decisions: [ADR-009, ADR-024]
files: []
---

## Goal
A relay server that keeps and passes the encrypted batches of the devices of one account, with no plain data (ADR-009, ADR-024).

## Requirements
- Crate server/: one binary, axum and rustls, SQLite file, config by environment; a container image and a short deploy guide.
- POST /v1/batches, GET /v1/batches?after=N, snapshots, WebSocket /v1/live; requests signed by a device key; limits of size and rate.
- Accounts and devices: create an account, add a device with a pairing code, remove a device.
- No body in logs; a test reads a dump of the database and finds no title, tag or text of the test notes.
- Backup: one command writes a consistent copy of the SQLite file.

## Acceptance
