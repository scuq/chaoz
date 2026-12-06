---
id: F045
title: The app workflow passes on GitHub
status: done
phase: P03
tags: [ci, app]
decisions: []
files: [.github/workflows/app.yml]
---

## Goal
The app workflow on GitHub passes its tests on main, so that it signs and notarizes the app and makes the core and app tags (ADR-032).

## Requirements
- A failed test shows as an annotation of the run, which a person or a script can read without a sign-in to GitHub.
- Find and fix the cause of the failure of the step Tests.
- The fix keeps the budgets of principle 1 on the reference Mac.

## Acceptance
The app run 47646171307 for 64f443f passed each step: the tests with CHAOZ_BENCH_SCALE 5 on the hosted runner, the benchmarks with --scale 5, the signature with the Developer ID, the notarization, the artifact chaoz-app, and the tags core-v0.2.0 and app-v0.1.1. The run before failed in the editor budgets: a key press in a paragraph of 2,000 words had a p99 of 55 ms to 61 ms on the runner, budget 16 ms. A failed test now shows as an annotation.
