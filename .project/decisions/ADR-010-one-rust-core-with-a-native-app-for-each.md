---
id: ADR-010
title: One Rust core with a native app for each platform
status: accepted
date: 2026-12-04
tags: [core, app]
superseded_by:
files: [docs/principles.md]
---

## Context
The owner fixed this decision before docs/principles.md. That document says that each fixed decision gets a decision record when the first features are filed.

## Decision
One core in Rust holds the store, the search, the sync, and the encryption. The command-line tool and the server are built from the same core. The macOS app is native Swift on top of the core, and macOS is the first platform. Each later platform gets its own native interface on the same core.

## Consequences
The core is called through UniFFI (ADR-003). The command-line tool has the same data and the same search as the app (principle 7). Each new platform needs its own interface code.
