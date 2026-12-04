---
id: F005
title: Benchmarks of phase 1 on a store of 1,000,000 items
status: done
phase: P01
tags: [bench]
decisions: [ADR-001, ADR-006]
files: [bench/, core/src/store.rs, Cargo.toml, README.md]
---

## Goal
The budgets of principle 1 are measured with each build, and a build that breaks one fails.

## Requirements
- The reference Mac is a MacBook Pro with Apple M4 Pro (Mac16,8) on macOS 27.
- A generator for a store of 1,000,000 items with the size distribution of ADR-001, made once in target/bench/.
- Benchmarks of the core, each against the store of 1,000,000 items: open the store and list the recent items (core part of the cold start), read the text of a note of 100,000 words, search after each key press, a structure command in an outline of 10,000 items, save of a random item, and save in a note of 100,000 words.
- Each run uses a new copy of the store, so the first reads are cold.
- The gate is the p99 of each benchmark.
- One command, cargo run --release -p chaoz-bench, runs all benchmarks and exits with an error if a budget is broken.
- The editor benchmarks (typing, open of a note at its start and in the middle) are in F006. The cold start of the app is in F009.

## Acceptance
- On the reference Mac on 2026-12-04, cargo run --release -p chaoz-bench at 1,000,000 items passed each budget two times (p99): open and recent 9.1 and 11.7 ms of 300, read a note of 100,000 words 4.9 ms of 50, search 40.0 ms of 50, structure command 0.7 ms of 16, save of a random item 3.4 and 4.3 ms of 10, save in the big note 9.1 and 8.9 ms of 10. Exit code 0.
- With --scale 0.01 each benchmark broke its budget and the exit code was 1.
- Two fixes were necessary: a partial index on items(state_ts), because open read the clock with a scan of each item (1,860 ms with a cold cache), and no memory map, which made the cold first search faster (71 ms to 41 ms).
- Small margins: the cold first search (p99 40 ms of 50) and the save in the big note (p99 9 ms of 10). A 4-letter prefix index did not help and made the store 9% larger.
