---
id: F004
title: Command-line tool: add, list, show, search, export
status: planned
phase: P01
tags: [cli]
decisions: [ADR-007]
files: [cli/]
---

## Goal
A script can do each data operation of phase 1 that the app can do (principle 7).

## Requirements
- A Rust binary named chaoz in cli/ on the same core.
- Commands: add, list, show, search, and export to Markdown.
- Each command has output for people and output for programs (JSON).
- The tool uses the same store file as the app, in the App Group container (ADR-007).
- The binary is in the app bundle, signed with the same team and App Group, and the user links it into the PATH.

## Acceptance
- Each command works on the store of the app, and the app shows a change from the tool.
- The output for programs parses as JSON in a test.
