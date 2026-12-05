---
id: F028
title: Sync batches and encryption in the core
status: planned
phase: P03
tags: [core, sync]
decisions: [ADR-004, ADR-024]
files: []
---

## Goal
The core exports the operations since the last upload as one sealed batch and imports sealed batches from other devices, so that sync needs only a relay (ADR-024).

## Requirements
- Export: moves with their clock and device, field writes, and Loro updates since a version, as one batch; a snapshot of the whole store.
- Import: batches in one transaction with the merge of ADR-004; a batch that came before is a no-op.
- Seal and open with XChaCha20-Poly1305 and the account key; a wrong key or a changed byte fails with an error and changes nothing.
- Account key, recovery code, device keys (Ed25519, X25519) in the core; the key stays in the Keychain on macOS.
- Tests: the ADR-004 cases between two stores through sealed batches only: interleaved moves, cycle pairs, a late move, concurrent text edits, same final state.

## Acceptance
