---
id: F052
title: Web client: the save in a note of 100,000 words inside its budget
status: planned
phase: P04
tags: [web, core, store]
decisions: [ADR-034]
files: [web/app/core/, core/src/store.rs]
---

## Goal
The save of a change in a note of 100,000 words takes 10 ms or less at p99 in the web client (principle 1). Today it takes 13 ms to 26 ms in Chrome, Firefox, and WebKit, against 7.6 ms in the app (F046, F048), and it is the one benchmark of the core that fails in a browser.

## Requirements
- Find where the time goes: the text merge, the search chunks, or the write to OPFS with no write-ahead log.
- Bring the p99 to 10 ms or less in Chrome, Firefox, and Safari on the store of 1,000,000 items, with no slower result in the app.
- Then web/app/test.sh --bench passes, and the benchmarks become a part of the test command of the project.
- On 2026-12-06 the owner accepted up to 26 ms in the browser for now: the save runs in the worker and does not block typing. This feature waits until the owner asks for it again.

## Acceptance
