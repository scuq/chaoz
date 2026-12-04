---
id: F005
title: Benchmarks of phase 1 on a store of 1,000,000 items
status: planned
phase: P01
tags: [bench]
decisions: [ADR-001, ADR-006]
files: [bench/]
---

## Goal
The budgets of principle 1 are measured with each build, and a build that breaks one fails.

## Requirements
- The reference Mac is a MacBook Pro with Apple M4 Pro (Mac16,8) on macOS 27.
- A generator for a store of 1,000,000 items with the size distribution of ADR-001.
- Benchmarks: cold start until the user can type, key press until the character shows, open a note of 100,000 words at its start and at a location in the middle, search after each key press, and save.
- The typing benchmark types in the middle of a paragraph of 2,000 words (ADR-006).
- One command runs all benchmarks and exits with an error if a budget is broken.

## Acceptance
- The command runs on the reference Mac and reports each budget.
- A change that makes a benchmark slower than its budget makes the command fail.
