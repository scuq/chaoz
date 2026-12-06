---
id: F045
title: The app workflow passes on GitHub
status: planned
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
